use std::{any::TypeId, borrow::Cow};

use facet::Facet;
use facet_format::{FormatSerializer, ScalarValue, SerializeError};
use facet_reflect::ReflectError;

use crate::{
    Binary,
    Bson,
    DateTime,
    DbPointer,
    Decimal128,
    Document,
    JavaScriptCodeWithScope,
    RawArrayBuf,
    RawBinaryRef,
    RawBsonRef,
    RawDocumentBuf,
    RawJavaScriptCodeWithScope,
    Regex,
    Timestamp,
    error::{Error, Result},
    oid::ObjectId,
    raw::{CStr, CString, MIN_BSON_DOCUMENT_SIZE},
    spec::{BinarySubtype, ElementType},
};

/// Serialize a value to BSON bytes.
pub fn serialize_to_vec<'facet, T: Facet<'facet> + ?Sized>(value: &T) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(1024);
    serialize_to_buffer(value, &mut bytes)?;
    Ok(bytes)
}

/// Serialize a value to BSON bytes, appending them to the provided buffer.  If serialization
/// fails, the buffer is restored to its original length.
pub fn serialize_to_buffer<'facet, T: Facet<'facet> + ?Sized>(
    value: &T,
    bytes: &mut Vec<u8>,
) -> Result<()> {
    let start = bytes.len();
    let mut s = Serializer::new(bytes);
    let result = facet_format::serialize_root(&mut s, facet_reflect::Peek::new(value)).map_err(
        |e| match e {
            SerializeError::Backend(e) => e,
            _ => Error::serialization(e),
        },
    );
    if result.is_err() {
        bytes.truncate(start);
    }
    result
}

#[derive(Debug)]
pub(crate) struct Serializer<'a> {
    /// The output buffer.
    bytes: &'a mut Vec<u8>,
    /// A stack of document size offsets into the buffer for documents that are in the process of
    /// being written.  When one is finished, it pops the offset off the stack and updates that
    /// spot in the buffer with the now-known value.
    doc_size_pos: Vec<usize>,
    /// The offset into the buffer of the element type tag of the current field being added.  BSON
    /// bytes are in [tag, name, value] order but events happen in [name, typed value] order, so
    /// when the name is written it writes a placeholder for the value write to update.
    elem_type_pos: Option<usize>,
    /// A stack of index values for arrays in the process of being written.  The current array will
    /// increment the top value to synthesize a string key and pop it off when the array is closed.
    array_ix: Vec<usize>,
    /// The type of the toplevel value.
    pub(crate) toplevel: Option<ElementType>,
}

impl<'a> Serializer<'a> {
    pub(crate) fn new(bytes: &'a mut Vec<u8>) -> Self {
        Self {
            bytes,
            doc_size_pos: vec![],
            elem_type_pos: None,
            array_ix: vec![],
            toplevel: None,
        }
    }

    fn write_elem_type(&mut self, t: ElementType) -> Result<()> {
        // synthesize a field key if we're in an array
        if self.elem_type_pos.is_none()
            && let Some(ix) = self.array_ix.pop()
        {
            // synthesize the key: index as string
            self.field_key(&ix.to_string())?;
            self.array_ix.push(ix + 1);
        }
        // record the type
        if let Some(type_pos) = self.elem_type_pos.take() {
            // non-toplevel: write the tag byte
            self.bytes[type_pos] = t as u8;
        } else {
            // toplevel: record for possible later use
            self.toplevel = Some(t);
        }

        Ok(())
    }

    fn write_raw_bson_ref(&mut self, bv: RawBsonRef<'_>) -> Result<()> {
        self.write_elem_type(bv.element_type())?;
        bv.append_to(self.bytes);
        Ok(())
    }

    fn begin_doc(&mut self, is_array: bool) -> Result<()> {
        self.write_elem_type(
            if is_array {
                ElementType::Array
            } else {
                ElementType::EmbeddedDocument
            },
        )?;
        self.doc_size_pos.push(self.bytes.len());
        self.bytes
            .extend_from_slice(MIN_BSON_DOCUMENT_SIZE.to_le_bytes().as_slice()); // placeholder
        Ok(())
    }
}

impl facet_format::FormatSerializer for Serializer<'_> {
    type Error = Error;

    fn begin_struct(&mut self) -> Result<()> {
        self.begin_doc(false)
    }

    fn end_struct(&mut self) -> Result<()> {
        let size_pos = self
            .doc_size_pos
            .pop()
            .ok_or_else(|| Error::serialization("mismatched begin_struct / end_struct"))?;
        self.bytes.push(0); // terminal null
        let size = i32::try_from(self.bytes.len() - size_pos)
            .map_err(|_| Error::serialization("value exceeds maximum BSON length"))?;
        self.bytes[size_pos..size_pos + 4].copy_from_slice(&size.to_le_bytes());
        Ok(())
    }

    fn field_key(&mut self, key: &str) -> Result<()> {
        if self.elem_type_pos.is_some() {
            return Err(Error::serialization("unexpected field_key"));
        }
        self.elem_type_pos = Some(self.bytes.len());
        self.bytes.push(0); // placeholder
        let key: &CStr = key.try_into()?;
        key.append_to(self.bytes);
        Ok(())
    }

    fn scalar(&mut self, scalar: ScalarValue<'_>) -> Result<()> {
        let tmp_s;
        let tmp_b;
        let bv = match scalar {
            ScalarValue::Unit => RawBsonRef::Null,
            ScalarValue::Null => RawBsonRef::Null,
            ScalarValue::Bool(b) => RawBsonRef::Boolean(b),
            ScalarValue::Char(c) => {
                tmp_s = c.to_string();
                RawBsonRef::String(&tmp_s)
            }
            ScalarValue::I64(i) => RawBsonRef::Int64(i),
            ScalarValue::U64(u) => RawBsonRef::Int64(u.try_into().map_err(|e| {
                Error::serialization(format!("cannot store {u} as a BSON int64: {e}"))
            })?),
            ScalarValue::I128(i) => RawBsonRef::Int64(i.try_into().map_err(|e| {
                Error::serialization(format!("cannot store {i} as a BSON int64: {e}"))
            })?),
            ScalarValue::U128(u) => RawBsonRef::Int64(u.try_into().map_err(|e| {
                Error::serialization(format!("cannot store {u} as a BSON int64: {e}"))
            })?),
            ScalarValue::F64(f) => RawBsonRef::Double(f),
            ScalarValue::Str(c) => match c {
                Cow::Borrowed(s) => RawBsonRef::String(s),
                Cow::Owned(s) => {
                    tmp_s = s;
                    RawBsonRef::String(&tmp_s)
                }
            },
            ScalarValue::Bytes(c) => {
                let bytes = match c {
                    Cow::Borrowed(b) => b,
                    Cow::Owned(b) => {
                        tmp_b = b;
                        &tmp_b
                    }
                };
                RawBsonRef::Binary(RawBinaryRef {
                    subtype: BinarySubtype::Generic,
                    bytes,
                })
            }
        };
        self.write_raw_bson_ref(bv)
    }

    fn serialize_opaque_scalar(
        &mut self,
        shape: &'static facet::Shape,
        value: facet_reflect::Peek<'_, '_>,
    ) -> Result<bool> {
        let id = shape.id.get();
        // Types that can be directly represented as a RawBsonRef
        let rbr = if id == TypeId::of::<i32>() {
            Some(RawBsonRef::Int32(*value.get()?))
        } else if id == TypeId::of::<Regex>() {
            Some(value.get::<Regex>()?.into())
        } else if id == TypeId::of::<Binary>() {
            Some(value.get::<Binary>()?.into())
        } else if id == TypeId::of::<Timestamp>() {
            Some((*value.get::<Timestamp>()?).into())
        } else if id == TypeId::of::<ObjectId>() {
            Some((*value.get::<ObjectId>()?).into())
        } else if id == TypeId::of::<DateTime>() {
            Some((*value.get::<DateTime>()?).into())
        } else if id == TypeId::of::<Decimal128>() {
            Some((*value.get::<Decimal128>()?).into())
        } else if id == TypeId::of::<DbPointer>() {
            Some(value.get::<DbPointer>()?.into())
        } else if id == TypeId::of::<RawDocumentBuf>() {
            Some(RawBsonRef::Document(value.get::<RawDocumentBuf>()?))
        } else if id == TypeId::of::<RawArrayBuf>() {
            Some(RawBsonRef::Array(value.get::<RawArrayBuf>()?))
        } else if id == TypeId::of::<RawJavaScriptCodeWithScope>() {
            Some(RawBsonRef::JavaScriptCodeWithScope(
                value.get::<RawJavaScriptCodeWithScope>()?.into(),
            ))
        } else if id == TypeId::of::<CString>() {
            Some(RawBsonRef::String(value.get::<CString>()?.as_str()))
        } else if id == TypeId::of::<crate::RawBson>() {
            Some(value.get::<crate::RawBson>()?.as_raw_bson_ref())
        } else {
            None
        };
        if let Some(rbr) = rbr {
            self.write_raw_bson_ref(rbr)?;
            return Ok(true);
        }

        // Types that need special handling
        if id == TypeId::of::<JavaScriptCodeWithScope>() {
            let jscws = value.get::<JavaScriptCodeWithScope>()?;
            self.write_elem_type(ElementType::JavaScriptCodeWithScope)?;
            jscws.append_to(self.bytes)?;

            return Ok(true);
        } else if id == TypeId::of::<Document>() {
            let doc = value.get::<Document>()?;
            self.write_elem_type(ElementType::EmbeddedDocument)?;
            doc.append_to(self.bytes)?;

            return Ok(true);
        } else if id == TypeId::of::<Bson>() {
            let b = value.get::<Bson>()?;
            self.write_elem_type(b.element_type())?;
            b.append_to(self.bytes)?;

            return Ok(true);
        }

        Ok(false)
    }

    fn begin_seq(&mut self) -> Result<()> {
        // Record the array's own type (and synthesize its key if it is an element of an enclosing
        // array) before pushing its index counter.
        self.begin_doc(true)?;
        self.array_ix.push(0);
        Ok(())
    }

    fn end_seq(&mut self) -> Result<()> {
        self.array_ix
            .pop()
            .ok_or_else(|| Error::serialization("mismatched begin_seq / end_seq"))?;
        self.end_struct()
    }
}

impl From<ReflectError> for Error {
    fn from(value: ReflectError) -> Self {
        Error::serialization(format!("{value}"))
    }
}
