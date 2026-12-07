//! Conversion traits for types that can be represented as BSON element bytes.

use crate::{error::Result, spec::ElementType};

/// This type can be converted into BSON bytes with a specific element type.
pub trait IntoElementBytes<F: ElementFormat>: Sized {
    /// Append the BSON element bytes representing this value to the end of a buffer.  The buffer
    /// will be unchanged on failure.
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType>;

    /// Return the BSON element bytes representing this value as an owned buffer.
    fn into_element_bytes(self) -> Result<(Vec<u8>, ElementType)> {
        let mut out = vec![];
        let t = self.append_element_bytes(&mut out)?;
        Ok((out, t))
    }
}

/// This type can be constructed from BSON bytes with a specific element type.
pub trait FromElementBytes<'a, F: ElementFormat>: Sized {
    /// Construct a value from an element type and a slice of BSON bytes.
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self>;
}

/// This type can be constructed from an element type and BSON bytes of any lifetime, i.e. it does
/// not borrow its input.
pub trait FromElementBytesOwned<F: ElementFormat>: for<'a> FromElementBytes<'a, F> {
    /// Construct a value by consuming an element type and an owned buffer of BSON bytes.
    fn from_element_bytes_owned(el_type: ElementType, bytes: Vec<u8>) -> Result<Self> {
        Self::from_element_bytes(el_type, &bytes)
    }
}

/// A format used to convert values to or from BSON element bytes.
pub trait ElementFormat: Sized {
    /// Append the BSON element bytes representing this value to the end of a buffer.  The buffer
    /// will be unchanged on failure.
    fn append_element_bytes<V: IntoElementBytes<Self>>(
        v: V,
        bytes: &mut Vec<u8>,
    ) -> Result<ElementType> {
        v.append_element_bytes(bytes)
    }

    /// Return the BSON element bytes representing this value as an owned buffer.
    fn into_element_bytes<V: IntoElementBytes<Self>>(v: V) -> Result<(Vec<u8>, ElementType)> {
        v.into_element_bytes()
    }

    /// Construct a value from an element type and a slice of BSON bytes.
    fn from_element_bytes<'a, V: FromElementBytes<'a, Self>>(
        el_type: ElementType,
        bytes: &'a [u8],
    ) -> Result<V> {
        V::from_element_bytes(el_type, bytes)
    }

    /// Construct a value by consuming an element type and an owned buffer of BSON bytes.
    fn from_element_bytes_owned<V: FromElementBytesOwned<Self>>(
        el_type: ElementType,
        bytes: Vec<u8>,
    ) -> Result<V> {
        V::from_element_bytes_owned(el_type, bytes)
    }
}
