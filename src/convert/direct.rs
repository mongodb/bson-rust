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
    Bson,
    Document,
    RawArray,
    RawArrayBuf,
    RawBson,
    RawBsonRef,
    RawDocument,
    RawDocumentBuf,
    bson::array_append_to,
    error::{Error, Result},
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
    fn element_type(&self) -> ElementType {
        ElementType::EmbeddedDocument
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }
}

impl<'a> FromBsonBytes<'a, Direct> for &'a RawDocument {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        RawDocument::from_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for &'a RawDocument {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        if el_type != ElementType::EmbeddedDocument {
            return Err(Error::unexpected_element_type(el_type));
        }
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
    fn element_type(&self) -> ElementType {
        ElementType::EmbeddedDocument
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }

    fn into_element_bytes(self) -> Result<Vec<u8>> {
        Ok(self.into_bytes())
    }
}

impl IntoBsonBytes<Direct> for &RawDocumentBuf {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
    }
}

impl IntoElementBytes<Direct> for &RawDocumentBuf {
    fn element_type(&self) -> ElementType {
        ElementType::EmbeddedDocument
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.as_bytes());
        Ok(())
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
    fn element_type(&self) -> ElementType {
        self.element_type()
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        self.append_to(bytes);
        Ok(())
    }
}

impl<'a> FromElementBytes<'a, Direct> for RawBsonRef<'a> {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        RawValue::new(el_type, bytes).parse()
    }
}

// RawBson

impl IntoElementBytes<Direct> for RawBson {
    fn element_type(&self) -> ElementType {
        self.element_type()
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        self.as_raw_bson_ref().append_element_bytes(bytes)
    }

    fn into_element_bytes(self) -> Result<Vec<u8>> {
        match self {
            Self::Array(arr) => arr.into_bson_bytes(),
            Self::Document(doc) => doc.into_bson_bytes(),
            v => {
                let mut out = vec![];
                v.append_element_bytes(&mut out)?;
                Ok(out)
            }
        }
    }
}

impl IntoElementBytes<Direct> for &RawBson {
    fn element_type(&self) -> ElementType {
        RawBson::element_type(&self)
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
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
    fn element_type(&self) -> ElementType {
        self.element_type()
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        self.append_to(bytes)
    }
}

impl IntoElementBytes<Direct> for &Bson {
    fn element_type(&self) -> ElementType {
        Bson::element_type(self)
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        self.append_to(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for Bson {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        RawBsonRef::from_element_bytes(el_type, bytes)?.try_into()
    }
}

impl FromElementBytesOwned<Direct> for Bson {}

// &str

impl IntoElementBytes<Direct> for &str {
    fn element_type(&self) -> ElementType {
        ElementType::String
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        RawBsonRef::String(self).append_element_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for &'a str {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        if el_type != ElementType::String {
            return Err(Error::unexpected_element_type(el_type));
        }
        match RawValue::new(el_type, bytes).parse()? {
            RawBsonRef::String(s) => Ok(s),
            other => Err(Error::unexpected_element_type(other.element_type())),
        }
    }
}

// i32

impl IntoElementBytes<Direct> for i32 {
    fn element_type(&self) -> ElementType {
        ElementType::Int32
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        RawBsonRef::Int32(self).append_element_bytes(bytes)
    }
}

impl IntoElementBytes<Direct> for &i32 {
    fn element_type(&self) -> ElementType {
        ElementType::Int32
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        RawBsonRef::Int32(*self).append_element_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for i32 {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        if el_type != ElementType::Int32 {
            return Err(Error::unexpected_element_type(el_type));
        }
        match RawValue::new(el_type, bytes).parse()? {
            RawBsonRef::Int32(i) => Ok(i),
            other => Err(Error::unexpected_element_type(other.element_type())),
        }
    }
}

impl FromElementBytesOwned<Direct> for i32 {}

// bool

impl IntoElementBytes<Direct> for bool {
    fn element_type(&self) -> ElementType {
        ElementType::Boolean
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        RawBsonRef::Boolean(self).append_element_bytes(bytes)
    }
}

impl IntoElementBytes<Direct> for &bool {
    fn element_type(&self) -> ElementType {
        ElementType::Boolean
    }

    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        RawBsonRef::Boolean(*self).append_element_bytes(bytes)
    }
}

impl<'a> FromElementBytes<'a, Direct> for bool {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        if el_type != ElementType::Boolean {
            return Err(Error::unexpected_element_type(el_type));
        }
        match RawValue::new(el_type, bytes).parse()? {
            RawBsonRef::Boolean(i) => Ok(i),
            other => Err(Error::unexpected_element_type(other.element_type())),
        }
    }
}

impl FromElementBytesOwned<Direct> for bool {}
