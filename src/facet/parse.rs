use std::borrow::Cow;

use facet::Facet;
use facet_format::{
    ContainerKind,
    DeserializeErrorKind,
    FieldKey,
    FieldLocationHint,
    ParseError,
    ParseEvent,
    ParseEventKind,
    ScalarValue,
};
use facet_reflect::Span;

use crate::{
    RawBinaryRef,
    RawBsonRef,
    RawDocument,
    error::{Error, Result},
    raw::{RawElement, RawIter},
    spec::{BinarySubtype, ElementType},
};

struct Parser<'de> {
    bytes: &'de [u8],
    state: ParseState,
    saved: Option<ParseState>,
}

#[derive(Debug, Clone)]
struct ParseState {
    offset: usize,
    expects: Expect,
    outer: Vec<Frame>,
}

/// An open container.
#[derive(Debug, Copy, Clone)]
struct Frame {
    /// The state to resume once the container closes.
    resume: Expect,
    /// The offset of the container's null terminator, derived from its declared length.
    terminator: usize,
}

#[derive(Debug, Copy, Clone)]
enum Expect {
    DocStart { raw: bool },
    ElemKey,
    ElemValue { is_array: bool, raw: bool },
    RootValue { el_type: ElementType, raw: bool },
    Eof,
}

#[derive(Debug, Copy, Clone)]
struct Delta {
    offset: usize,
    expects: Expect,
    op: StackOp,
}

#[derive(Debug, Copy, Clone)]
enum StackOp {
    Keep,
    Push(Frame),
    Pop,
}

impl ParseState {
    fn apply(&mut self, delta: Delta) -> Result<()> {
        self.offset = delta.offset;
        self.expects = delta.expects;
        match delta.op {
            StackOp::Keep => (),
            StackOp::Push(frame) => self.outer.push(frame),
            StackOp::Pop => {
                if self.outer.pop().is_none() {
                    return Err(Error::deserialization("mismatched container structure"));
                }
            }
        }
        Ok(())
    }
}

impl<'de> Parser<'de> {
    fn new(bytes: &'de [u8]) -> Self {
        Self {
            bytes,
            state: ParseState {
                offset: 0,
                expects: Expect::DocStart { raw: false },
                outer: vec![],
            },
            saved: None,
        }
    }

    fn new_value(bytes: &'de [u8], el_type: ElementType) -> Self {
        let mut parser = Self::new(bytes);
        parser.state.expects = Expect::RootValue {
            el_type,
            raw: false,
        };
        parser
    }

    /// An iterator over the remaining elements of the innermost open container.
    fn iter(&self) -> RawIter<'de> {
        let terminator = match self.state.outer.last() {
            Some(frame) => frame.terminator,
            None => self.bytes.len().saturating_sub(1),
        };
        RawIter::new_unchecked(self.bytes, self.state.offset, terminator)
    }

    fn peek(&self) -> Result<Option<(ParseEvent<'de>, Delta)>> {
        let mut iter = self.iter();
        let event;
        let delta;
        match self.state.expects {
            Expect::DocStart { raw: false } => {
                let len = iter.next_document_len(self.state.offset)?;
                event = ParseEvent::new(
                    ParseEventKind::StructStart(ContainerKind::Object),
                    Span::new(self.state.offset, len),
                );
                delta = Delta {
                    offset: self.state.offset + 4, // doc length
                    expects: Expect::ElemKey,
                    op: StackOp::Push(Frame {
                        resume: Expect::Eof,
                        terminator: self.state.offset + len - 1,
                    }),
                };
            }
            Expect::DocStart { raw: true } => {
                let len = iter.next_document_len(self.state.offset)?;
                let mut bytes = self.bytes[self.state.offset..self.state.offset + len].to_vec();
                // type tag for parsing a `Bson`/`RawBson` value
                bytes.push(ElementType::EmbeddedDocument as u8);
                event = ParseEvent::new(scalar_bytes(bytes), Span::new(self.state.offset, len));
                delta = Delta {
                    offset: event.span.end(),
                    expects: Expect::Eof,
                    op: StackOp::Keep,
                };
            }
            Expect::ElemKey => {
                let Some(elt) = iter.next().transpose()? else {
                    return self.container_end(false).map(Some);
                };
                event = ParseEvent::new(
                    ParseEventKind::FieldKey(FieldKey::new(
                        elt.key().as_str(),
                        FieldLocationHint::KeyValue,
                    )),
                    Span::new(self.state.offset, elt.size()),
                );
                delta = Delta {
                    offset: self.state.offset,
                    expects: Expect::ElemValue {
                        is_array: false,
                        raw: false,
                    },
                    op: StackOp::Keep,
                };
            }
            Expect::ElemValue {
                is_array,
                raw: false,
            } => {
                let Some(elt) = iter.next().transpose()? else {
                    if is_array {
                        return self.container_end(true).map(Some);
                    } else {
                        // End of document is detected in Expect::ElemKey; finding it here indicates
                        // invalid wire bytes.
                        return Err(Error::deserialization("unexpected document end"));
                    }
                };
                let next_expect = if is_array {
                    Expect::ElemValue {
                        is_array: true,
                        raw: false,
                    }
                } else {
                    Expect::ElemKey
                };
                (event, delta) = Self::value_event(&elt, next_expect)?;
            }
            Expect::ElemValue {
                is_array,
                raw: true,
            } => {
                let Some(elt) = iter.next().transpose()? else {
                    if is_array {
                        return self.container_end(true).map(Some);
                    } else {
                        return Err(Error::deserialization("unexpected document end"));
                    }
                };
                let mut bytes = elt.value_raw().bytes().to_vec();
                // type tag for parsing a `Bson`/`RawBson` value
                bytes.push(elt.element_type() as u8);
                event = ParseEvent::new(scalar_bytes(bytes), elt.value_raw().span());
                delta = Delta {
                    offset: event.span.end(),
                    expects: if is_array {
                        Expect::ElemValue {
                            is_array: true,
                            raw: false,
                        }
                    } else {
                        Expect::ElemKey
                    },
                    op: StackOp::Keep,
                };
            }
            Expect::RootValue {
                el_type,
                raw: false,
            } => {
                let elt = RawElement::toplevel(self.bytes, el_type);
                (event, delta) = Self::value_event(&elt, Expect::Eof)?;
            }
            Expect::RootValue { el_type, raw: true } => {
                let mut bytes = self.bytes.to_vec();
                // type tag for parsing a `Bson`/`RawBson` value
                bytes.push(el_type as u8);
                event = ParseEvent::new(scalar_bytes(bytes), Span::new(0, self.bytes.len()));
                delta = Delta {
                    offset: self.bytes.len(),
                    expects: Expect::Eof,
                    op: StackOp::Keep,
                };
            }
            Expect::Eof => {
                if self.state.offset != self.bytes.len() {
                    return Err(Error::deserialization("unparsed bytes at end of buffer"));
                }
                return Ok(None);
            }
        }
        Ok(Some((event, delta)))
    }

    fn value_event(elt: &RawElement<'de>, next_expect: Expect) -> Result<(ParseEvent<'de>, Delta)> {
        let event = elt.as_event()?;
        let delta = match &event.kind {
            ParseEventKind::Scalar(_) => Delta {
                offset: event.span.end(),
                expects: next_expect,
                op: StackOp::Keep,
            },
            ParseEventKind::StructStart(_) => Delta {
                offset: elt.value_raw().source_offset() + 4,
                expects: Expect::ElemKey,
                op: StackOp::Push(Frame {
                    resume: next_expect,
                    terminator: event.span.end() - 1,
                }),
            },
            ParseEventKind::SequenceStart(_) => Delta {
                offset: elt.value_raw().source_offset() + 4,
                expects: Expect::ElemValue {
                    is_array: true,
                    raw: false,
                },
                op: StackOp::Push(Frame {
                    resume: next_expect,
                    terminator: event.span.end() - 1,
                }),
            },
            ek => {
                return Err(Error::deserialization(format!(
                    "unexpected parse event {ek:?}"
                )));
            }
        };
        Ok((event, delta))
    }

    fn parse_err(&self, source: Error) -> ParseError {
        ParseError::new(
            Span::new(self.state.offset, 0),
            DeserializeErrorKind::InvalidValue {
                message: Cow::Owned(source.to_string()),
            },
        )
    }

    fn container_end(&self, is_array: bool) -> Result<(ParseEvent<'de>, Delta)> {
        let ev_kind = if is_array {
            ParseEventKind::SequenceEnd
        } else {
            ParseEventKind::StructEnd
        };
        let event = ParseEvent::new(ev_kind, Span::new(self.state.offset, 1));
        let Some(frame) = self.state.outer.last() else {
            return Err(Error::deserialization("mismatched container structure"));
        };
        let delta = Delta {
            offset: self.state.offset + 1, // doc null terminator
            expects: frame.resume,
            op: StackOp::Pop,
        };
        Ok((event, delta))
    }
}

impl<'a> RawElement<'a> {
    fn as_event(&self) -> Result<ParseEvent<'a>> {
        let value = self.value()?;
        let span = self.value_raw().span();
        let ek = match value {
            RawBsonRef::Double(f) => ParseEventKind::Scalar(ScalarValue::F64(f)),
            RawBsonRef::String(s) => ParseEventKind::Scalar(ScalarValue::Str(Cow::Borrowed(s))),
            RawBsonRef::Boolean(b) => ParseEventKind::Scalar(ScalarValue::Bool(b)),
            RawBsonRef::Null => ParseEventKind::Scalar(ScalarValue::Null),
            RawBsonRef::Int32(i) => ParseEventKind::Scalar(ScalarValue::I64(i as i64)),
            RawBsonRef::Int64(i) => ParseEventKind::Scalar(ScalarValue::I64(i)),
            RawBsonRef::Binary(RawBinaryRef {
                subtype: BinarySubtype::Generic,
                bytes,
            }) => ParseEventKind::Scalar(ScalarValue::Bytes(Cow::Borrowed(bytes))),

            RawBsonRef::Array(_) => ParseEventKind::SequenceStart(ContainerKind::Array),
            RawBsonRef::Document(_) => ParseEventKind::StructStart(ContainerKind::Object),

            RawBsonRef::RegularExpression(_)
            | RawBsonRef::JavaScriptCode(_)
            | RawBsonRef::JavaScriptCodeWithScope(_)
            | RawBsonRef::Timestamp(_)
            | RawBsonRef::Binary(_)
            | RawBsonRef::ObjectId(_)
            | RawBsonRef::DateTime(_)
            | RawBsonRef::Symbol(_)
            | RawBsonRef::Decimal128(_)
            | RawBsonRef::Undefined
            | RawBsonRef::MaxKey
            | RawBsonRef::MinKey
            | RawBsonRef::DbPointer(_) => {
                return Err(Error::deserialization(format!(
                    "composite BSON type {:?} must be parsed into its corresponding Rust type",
                    value.element_type()
                )));
            }
        };
        Ok(ParseEvent::new(ek, span))
    }
}

fn scalar_bytes(bytes: Vec<u8>) -> ParseEventKind<'static> {
    ParseEventKind::Scalar(ScalarValue::Bytes(Cow::Owned(bytes)))
}

impl<'de> facet_format::FormatParser<'de> for Parser<'de> {
    fn is_self_describing(&self) -> bool {
        false
    }

    fn input(&self) -> Option<&'de [u8]> {
        Some(self.bytes)
    }

    fn hint_byte_sequence(&mut self) -> bool {
        if let Some(new) = self.state.expects.raw() {
            self.state.expects = new;
            true
        } else {
            false
        }
    }

    fn next_event(&mut self) -> std::result::Result<Option<ParseEvent<'de>>, ParseError> {
        let Some((ev, delta)) = self.peek().map_err(|e| self.parse_err(e))? else {
            return Ok(None);
        };
        self.state.apply(delta).map_err(|e| self.parse_err(e))?;
        Ok(Some(ev))
    }

    fn peek_event(&mut self) -> std::result::Result<Option<ParseEvent<'de>>, ParseError> {
        self.peek()
            .map(|opt| opt.map(|(e, _)| e))
            .map_err(|e| self.parse_err(e))
    }

    fn skip_value(&mut self) -> std::result::Result<(), ParseError> {
        match &self.state.expects {
            Expect::ElemValue { is_array, raw: _ } => {
                let mut iter = self.iter();
                let Some(elt) = iter.next().transpose().map_err(|e| self.parse_err(e))? else {
                    return Ok(());
                };
                self.state = ParseState {
                    offset: elt.value_raw().span().end(),
                    expects: if *is_array {
                        Expect::ElemValue {
                            is_array: true,
                            raw: false,
                        }
                    } else {
                        Expect::ElemKey
                    },
                    outer: self.state.outer.clone(),
                };

                Ok(())
            }
            Expect::RootValue { .. } => {
                self.state = ParseState {
                    offset: self.bytes.len(),
                    expects: Expect::Eof,
                    outer: vec![],
                };
                Ok(())
            }
            ex => Err(self.parse_err(Error::deserialization(format!(
                "unexpected skip_value for {ex:?}"
            )))),
        }
    }

    fn save(&mut self) -> facet_format::SavePoint {
        self.saved = Some(self.state.clone());
        facet_format::SavePoint::new(self.state.offset as u64)
    }

    fn restore(&mut self, save_point: facet_format::SavePoint) {
        debug_assert!(self.saved.is_some());
        if let Some(saved) = self.saved.take() {
            debug_assert!(save_point.0 == saved.offset as u64);
            self.state = saved;
        }
    }
}

impl Expect {
    fn raw(self) -> Option<Self> {
        Some(match self {
            Self::DocStart { raw: false } => Self::DocStart { raw: true },
            Self::ElemValue {
                is_array,
                raw: false,
            } => Self::ElemValue {
                is_array,
                raw: true,
            },
            Self::RootValue {
                el_type,
                raw: false,
            } => Self::RootValue { el_type, raw: true },
            _ => return None,
        })
    }
}

/// Deserialize a value from a binary BSON document.  The result may borrow from `bytes`.
pub fn deserialize_from_slice<'de, T: Facet<'de>>(bytes: &'de [u8]) -> Result<T> {
    RawDocument::from_bytes(bytes)?;
    facet_format::FormatDeserializer::new(&mut Parser::new(bytes))
        .deserialize()
        .map_err(Error::deserialization)
}

pub(crate) fn deserialize_element_from_slice<'de, T: Facet<'de>>(
    el_type: ElementType,
    bytes: &'de [u8],
) -> Result<T> {
    if el_type == ElementType::EmbeddedDocument {
        RawDocument::from_bytes(bytes)?;
    }
    facet_format::FormatDeserializer::new(&mut Parser::new_value(bytes, el_type))
        .deserialize()
        .map_err(Error::deserialization)
}
