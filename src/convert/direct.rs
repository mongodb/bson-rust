//! Conversion format for types that can directly convert to BSON bytes.

use super::{
    Format,
    FromBsonBytes,
    FromBsonBytesOwned,
    IntoBsonBytes,
    element::{ElementFormat, FromElementBytes, FromElementBytesOwned, IntoElementBytes},
};
use crate::{
    Array,
    Binary,
    Bson,
    DateTime,
    DbPointer,
    Decimal128,
    Document,
    JavaScriptCodeWithScope,
    RawArray,
    RawArrayBuf,
    RawBinaryRef,
    RawBson,
    RawBsonRef,
    RawDbPointerRef,
    RawDocument,
    RawDocumentBuf,
    RawJavaScriptCodeWithScopeRef,
    RawRegexRef,
    Regex,
    Timestamp,
    bson::array_append_to,
    error::{Error, Result},
    oid::ObjectId,
    raw::value::RawValue,
    spec::ElementType,
};

/// Conversion to BSON bytes via type-specific implementation.
pub struct Direct;

impl Format for Direct {}
impl ElementFormat for Direct {}

// ** Toplevel Document Types **

// RawDocument

impl IntoBsonBytes<Direct> for &RawDocument {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }
}

impl IntoElementBytes<Direct> for &RawDocument {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        bytes.extend(self.as_bytes());
        Ok(ElementType::EmbeddedDocument)
    }
}

impl<'a> FromBsonBytes<'a, Direct> for &'a RawDocument {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        RawDocument::from_bytes(bytes)
    }
}

fn require_type(expected: ElementType, actual: ElementType) -> Result<()> {
    if expected != actual {
        return Err(Error::unexpected_element_type(actual));
    }
    Ok(())
}

impl<'a> FromElementBytes<'a, Direct> for &'a RawDocument {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        require_type(ElementType::EmbeddedDocument, el_type)?;
        RawDocument::from_bytes(bytes)
    }
}

// RawDocumentBuf

impl IntoBsonBytes<Direct> for RawDocumentBuf {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.append(&mut self.into_bytes());
        Ok(())
    }

    fn into_bson_bytes(self) -> Result<Vec<u8>> {
        Ok(self.into_bytes())
    }
}

impl IntoElementBytes<Direct> for RawDocumentBuf {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        bytes.extend(self.as_bytes());
        Ok(ElementType::EmbeddedDocument)
    }

    fn into_element_bytes(self) -> Result<(Vec<u8>, ElementType)> {
        Ok((self.into_bytes(), ElementType::EmbeddedDocument))
    }
}

impl IntoBsonBytes<Direct> for &RawDocumentBuf {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }
}

impl IntoElementBytes<Direct> for &RawDocumentBuf {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        bytes.extend(self.as_bytes());
        Ok(ElementType::EmbeddedDocument)
    }
}

impl<'a> FromBsonBytes<'a, Direct> for RawDocumentBuf {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        Self::from_bytes(bytes.to_owned())
    }
}

impl FromBsonBytesOwned<Direct> for RawDocumentBuf {
    fn from_bson_bytes_owned(bytes: Vec<u8>) -> Result<Self> {
        Self::from_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for RawDocumentBuf {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        require_type(ElementType::EmbeddedDocument, el_type)?;
        Self::from_bytes(bytes.to_owned())
    }
}

impl FromElementBytesOwned<Direct> for RawDocumentBuf {
    fn from_element_bytes_owned(el_type: ElementType, bytes: Vec<u8>) -> Result<Self> {
        require_type(ElementType::EmbeddedDocument, el_type)?;
        Self::from_bytes(bytes)
    }
}

// RawArray

impl IntoBsonBytes<Direct> for &RawArray {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }
}

impl<'a> FromBsonBytes<'a, Direct> for &'a RawArray {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        RawDocument::from_bytes(bytes).map(RawArray::from_doc)
    }
}

// RawArrayBuf

impl IntoBsonBytes<Direct> for RawArrayBuf {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        let doc: RawDocumentBuf = self.into();
        bytes.append(&mut doc.into_bytes());
        Ok(())
    }

    fn into_bson_bytes(self) -> Result<Vec<u8>> {
        let doc: RawDocumentBuf = self.into();
        Ok(doc.into_bytes())
    }
}

impl IntoBsonBytes<Direct> for &RawArrayBuf {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }
}

impl<'a> FromBsonBytes<'a, Direct> for RawArrayBuf {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        Ok(Self::from_raw_document_buf(RawDocumentBuf::from_bytes(
            bytes.to_owned(),
        )?))
    }
}

impl FromBsonBytesOwned<Direct> for RawArrayBuf {
    fn from_bson_bytes_owned(bytes: Vec<u8>) -> Result<Self> {
        Ok(Self::from_raw_document_buf(RawDocumentBuf::from_bytes(
            bytes,
        )?))
    }
}

// Document

impl IntoBsonBytes<Direct> for Document {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        ok_or_truncate(bytes, |b| self.append_to(b))
    }
}

impl IntoBsonBytes<Direct> for &Document {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        ok_or_truncate(bytes, |b| self.append_to(b))
    }
}

fn ok_or_truncate(bytes: &mut Vec<u8>, f: impl FnOnce(&mut Vec<u8>) -> Result<()>) -> Result<()> {
    let start = bytes.len();
    let result = f(bytes);
    if result.is_err() {
        bytes.truncate(start);
    }
    result
}

impl<'a> FromBsonBytes<'a, Direct> for Document {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        RawDocument::from_bytes(bytes)?.try_into()
    }
}

impl FromBsonBytesOwned<Direct> for Document {}

// Array

impl IntoBsonBytes<Direct> for Array {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        ok_or_truncate(bytes, |b| array_append_to(&self, b))
    }
}

impl IntoBsonBytes<Direct> for &Array {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        ok_or_truncate(bytes, |b| array_append_to(self, b))
    }
}

impl<'a> FromBsonBytes<'a, Direct> for Array {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        RawArray::from_doc(RawDocument::from_bytes(bytes)?).try_into()
    }
}

impl FromBsonBytesOwned<Direct> for Array {}

// *** Value Types ***

// RawBsonRef

impl IntoElementBytes<Direct> for RawBsonRef<'_> {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        self.append_to(bytes);
        Ok(self.element_type())
    }
}

impl<'a> FromElementBytes<'a, Direct> for RawBsonRef<'a> {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        RawValue::new(el_type, bytes).parse()
    }
}

// RawBson

impl IntoElementBytes<Direct> for RawBson {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        self.as_raw_bson_ref().append_element_bytes(bytes)
    }

    fn into_element_bytes(self) -> Result<(Vec<u8>, ElementType)> {
        let t = self.element_type();
        Ok((
            match self {
                Self::Array(arr) => arr.into_bson_bytes()?,
                Self::Document(doc) => doc.into_bson_bytes()?,
                v => {
                    let mut out = vec![];
                    v.append_element_bytes(&mut out)?;
                    out
                }
            },
            t,
        ))
    }
}

impl IntoElementBytes<Direct> for &RawBson {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        self.as_raw_bson_ref().append_element_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for RawBson {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        Ok(RawValue::new(el_type, bytes).parse()?.into())
    }
}

impl FromElementBytesOwned<Direct> for RawBson {
    fn from_element_bytes_owned(el_type: ElementType, bytes: Vec<u8>) -> Result<Self> {
        match el_type {
            ElementType::Array => {
                Direct::from_bson_bytes_owned::<RawArrayBuf>(bytes).map(RawBson::Array)
            }
            ElementType::EmbeddedDocument => {
                Direct::from_bson_bytes_owned::<RawDocumentBuf>(bytes).map(RawBson::Document)
            }
            _ => Ok(RawValue::new(el_type, &bytes).parse()?.into()),
        }
    }
}

// Bson

impl IntoElementBytes<Direct> for Bson {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        self.append_to(bytes)?;
        Ok(self.element_type())
    }
}

impl IntoElementBytes<Direct> for &Bson {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        self.append_to(bytes)?;
        Ok(self.element_type())
    }
}

impl<'a> FromElementBytes<'a, Direct> for Bson {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        Direct::from_element_bytes::<RawBsonRef>(el_type, bytes)?.try_into()
    }
}

impl FromElementBytesOwned<Direct> for Bson {}

// &str

impl IntoElementBytes<Direct> for &str {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        RawBsonRef::String(self).append_element_bytes(bytes)
    }
}

macro_rules! parse_raw_value {
    ($actual_type:expr, $bytes:expr, $variant:ident) => {{
        require_type(ElementType::$variant, $actual_type)?;
        match RawValue::new(ElementType::$variant, $bytes).parse()? {
            RawBsonRef::$variant(v) => Ok(v),
            other => Err(Error::unexpected_element_type(other.element_type())),
        }
    }};
}

impl<'a> FromElementBytes<'a, Direct> for &'a str {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        parse_raw_value!(el_type, bytes, String)
    }
}

// i32

impl IntoElementBytes<Direct> for i32 {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        RawBsonRef::Int32(self).append_element_bytes(bytes)
    }
}

impl IntoElementBytes<Direct> for &i32 {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        RawBsonRef::Int32(*self).append_element_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for i32 {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        parse_raw_value!(el_type, bytes, Int32)
    }
}

impl FromElementBytesOwned<Direct> for i32 {}

// bool

impl IntoElementBytes<Direct> for bool {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        RawBsonRef::Boolean(self).append_element_bytes(bytes)
    }
}

impl IntoElementBytes<Direct> for &bool {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        RawBsonRef::Boolean(*self).append_element_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for bool {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        parse_raw_value!(el_type, bytes, Boolean)
    }
}

impl FromElementBytesOwned<Direct> for bool {}

// f64, i64, ObjectId, DateTime, Decimal128, Timestamp (all `Copy`)

macro_rules! copy_value {
    ($ty:ty, $variant:ident) => {
        impl IntoElementBytes<Direct> for $ty {
            fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
                Direct::append_element_bytes(RawBsonRef::$variant(self), bytes)
            }
        }

        impl IntoElementBytes<Direct> for &$ty {
            fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
                Direct::append_element_bytes(RawBsonRef::$variant(*self), bytes)
            }
        }

        impl<'a> FromElementBytes<'a, Direct> for $ty {
            fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
                parse_raw_value!(el_type, bytes, $variant)
            }
        }

        impl FromElementBytesOwned<Direct> for $ty {}
    };
}

copy_value!(f64, Double);
copy_value!(i64, Int64);
copy_value!(ObjectId, ObjectId);
copy_value!(DateTime, DateTime);
copy_value!(Decimal128, Decimal128);
copy_value!(Timestamp, Timestamp);

// String

impl IntoElementBytes<Direct> for String {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        Direct::append_element_bytes(self.as_str(), bytes)
    }
}

impl IntoElementBytes<Direct> for &String {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        Direct::append_element_bytes(self.as_str(), bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for String {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        <&str as FromElementBytes<Direct>>::from_element_bytes(el_type, bytes).map(str::to_owned)
    }
}

impl FromElementBytesOwned<Direct> for String {}

// Owned values that convert to and from a borrowed `Raw*Ref` form.
// Arguments: owned type, `RawBsonRef` variant, element type, ref type, to-owned conversion.

macro_rules! ref_value {
    ($ty:ty, $variant:ident, $ref_ty:ident, $to_ref:expr, $to_owned:expr) => {
        impl IntoElementBytes<Direct> for &$ty {
            fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
                let to_ref: fn(&$ty) -> $ref_ty<'_> = $to_ref;
                Direct::append_element_bytes(RawBsonRef::$variant(to_ref(self)), bytes)
            }
        }

        impl IntoElementBytes<Direct> for $ty {
            fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
                Direct::append_element_bytes(&self, bytes)
            }
        }

        impl<'a> FromElementBytes<'a, Direct> for $ty {
            fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
                let to_owned: fn($ref_ty<'_>) -> $ty = $to_owned;
                parse_raw_value!(el_type, bytes, $variant).map(to_owned)
            }
        }

        impl FromElementBytesOwned<Direct> for $ty {}
    };
}

ref_value!(Binary, Binary, RawBinaryRef, |v| v.as_raw_binary(), |v| v
    .to_binary());
ref_value!(Regex, RegularExpression, RawRegexRef, |v| v.into(), |v| v
    .into());
ref_value!(DbPointer, DbPointer, RawDbPointerRef, |v| v.into(), |v| v
    .into());

// Borrowed `Raw*Ref` types

macro_rules! raw_ref_value {
    ($ref_ty:ident, $variant:ident) => {
        impl IntoElementBytes<Direct> for $ref_ty<'_> {
            fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
                Direct::append_element_bytes(RawBsonRef::$variant(self), bytes)
            }
        }

        impl<'a> FromElementBytes<'a, Direct> for $ref_ty<'a> {
            fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
                parse_raw_value!(el_type, bytes, $variant)
            }
        }
    };
}

raw_ref_value!(RawBinaryRef, Binary);
raw_ref_value!(RawRegexRef, RegularExpression);
raw_ref_value!(RawDbPointerRef, DbPointer);
raw_ref_value!(RawJavaScriptCodeWithScopeRef, JavaScriptCodeWithScope);

// JavaScriptCodeWithScope

impl IntoElementBytes<Direct> for &JavaScriptCodeWithScope {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        ok_or_truncate(bytes, |b| self.append_to(b))?;
        Ok(ElementType::JavaScriptCodeWithScope)
    }
}

impl IntoElementBytes<Direct> for JavaScriptCodeWithScope {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        Direct::append_element_bytes(&self, bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for JavaScriptCodeWithScope {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        <RawJavaScriptCodeWithScopeRef as FromElementBytes<Direct>>::from_element_bytes(
            el_type, bytes,
        )?
        .try_into()
    }
}

impl FromElementBytesOwned<Direct> for JavaScriptCodeWithScope {}

// &RawArray

impl IntoElementBytes<Direct> for &RawArray {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        bytes.extend(self.as_bytes());
        Ok(ElementType::Array)
    }
}

impl<'a> FromElementBytes<'a, Direct> for &'a RawArray {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        require_type(ElementType::Array, el_type)?;
        RawDocument::from_bytes(bytes).map(RawArray::from_doc)
    }
}

// RawArrayBuf

impl IntoElementBytes<Direct> for RawArrayBuf {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        bytes.extend(self.as_bytes());
        Ok(ElementType::Array)
    }

    fn into_element_bytes(self) -> Result<(Vec<u8>, ElementType)> {
        Ok((Direct::into_bson_bytes(self)?, ElementType::Array))
    }
}

impl IntoElementBytes<Direct> for &RawArrayBuf {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        bytes.extend(self.as_bytes());
        Ok(ElementType::Array)
    }
}

impl<'a> FromElementBytes<'a, Direct> for RawArrayBuf {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        require_type(ElementType::Array, el_type)?;
        Direct::from_bson_bytes(bytes)
    }
}

impl FromElementBytesOwned<Direct> for RawArrayBuf {
    fn from_element_bytes_owned(el_type: ElementType, bytes: Vec<u8>) -> Result<Self> {
        require_type(ElementType::Array, el_type)?;
        Direct::from_bson_bytes_owned(bytes)
    }
}

// Document

impl IntoElementBytes<Direct> for &Document {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        ok_or_truncate(bytes, |b| self.append_to(b))?;
        Ok(ElementType::EmbeddedDocument)
    }
}

impl IntoElementBytes<Direct> for Document {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        Direct::append_element_bytes(&self, bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for Document {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        require_type(ElementType::EmbeddedDocument, el_type)?;
        Direct::from_bson_bytes(bytes)
    }
}

impl FromElementBytesOwned<Direct> for Document {}

// Array

impl IntoElementBytes<Direct> for &Array {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        ok_or_truncate(bytes, |b| array_append_to(self, b))?;
        Ok(ElementType::Array)
    }
}

impl IntoElementBytes<Direct> for Array {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        Direct::append_element_bytes(&self, bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for Array {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        require_type(ElementType::Array, el_type)?;
        Direct::from_bson_bytes(bytes)
    }
}

impl FromElementBytesOwned<Direct> for Array {}
