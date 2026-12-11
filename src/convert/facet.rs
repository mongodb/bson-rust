//! Conversion format for types that implement [`facet::Facet`].
//!
//! Blanket impls of [`IntoBsonBytes<Facet>`], [`FromBsonBytes<'a, Facet>`], and
//! [`FromBsonBytesOwned<Facet>`] are provided for any type implementing [`facet::Facet`].

use super::{
    ElementFormat,
    Format,
    FromBsonBytes,
    FromBsonBytesOwned,
    FromElementBytes,
    FromElementBytesOwned,
    IntoBsonBytes,
    IntoElementBytes,
};
use crate::error::{Error, Result};

/// Conversion to BSON bytes via [`facet`].
pub struct Facet;

impl Format for Facet {}
impl ElementFormat for Facet {}

impl<'facet, T: facet::Facet<'facet> + ?Sized> IntoBsonBytes<Facet> for &T {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        crate::facet::serialize_to_buffer(self, bytes)
    }

    fn into_bson_bytes(self) -> Result<Vec<u8>> {
        crate::facet::serialize_to_vec(self)
    }
}

impl<'a, T: facet::Facet<'a>> FromBsonBytes<'a, Facet> for T {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        crate::facet::deserialize_from_slice(bytes)
    }
}

impl<T: for<'a> facet::Facet<'a>> FromBsonBytesOwned<Facet> for T {}

impl<'facet, T: facet::Facet<'facet> + ?Sized> IntoElementBytes<Facet> for &T {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<crate::spec::ElementType> {
        let start = bytes.len();
        let mut s = crate::facet::ser::Serializer::new(bytes);
        let result = facet_format::serialize_root(&mut s, facet_reflect::Peek::new(self)).map_err(
            |e| match e {
                facet_format::SerializeError::Backend(e) => e,
                _ => Error::serialization(e),
            },
        );
        let toplevel = s.toplevel;
        if result.is_err() {
            bytes.truncate(start);
        }
        result.and_then(|()| {
            toplevel.ok_or_else(|| Error::serialization("no element type found in serialization"))
        })
    }
}

impl<'a, T: facet::Facet<'a>> FromElementBytes<'a, Facet> for T {
    fn from_element_bytes(el_type: crate::spec::ElementType, bytes: &'a [u8]) -> Result<Self> {
        facet_format::FormatDeserializer::new(&mut crate::facet::parse::Parser::new_value(
            bytes, el_type,
        ))
        .deserialize()
        .map_err(Error::deserialization)
    }
}

impl<T: for<'a> facet::Facet<'a>> FromElementBytesOwned<Facet> for T {}
