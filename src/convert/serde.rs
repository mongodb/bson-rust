//! Conversion format for types that implement serde traits.
//!
//! Blanket impls are provided for:
//! * [`serde::Serialize`] => [`IntoBsonBytes<Serde>`]
//! * [`serde::Deserialize<'a>`] => [`FromBsonBytes<'a, Serde>`]
//! * [`serde::de::DeserializeOwned`] => [`FromBsonBytesOwned<Serde>`]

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
use crate::{
    error::{Error, Result},
    spec::ElementType,
};

/// Conversion to BSON bytes via [`serde`].
pub struct Serde;

impl Format for Serde {}
impl ElementFormat for Serde {}

impl<T: serde::Serialize + ?Sized> IntoBsonBytes<Serde> for &T {
    fn append_bson_bytes(self, bytes: &mut Vec<u8>) -> Result<()> {
        crate::serialize_to_buffer(self, bytes)
    }
}

impl<'a, T: serde::Deserialize<'a>> FromBsonBytes<'a, Serde> for T {
    fn from_bson_bytes(bytes: &'a [u8]) -> Result<Self> {
        crate::deserialize_from_slice(bytes)
    }
}

impl<T: serde::de::DeserializeOwned> FromBsonBytesOwned<Serde> for T {}

impl<T: serde::Serialize + ?Sized> IntoElementBytes<Serde> for &T {
    fn append_element_bytes(self, bytes: &mut Vec<u8>) -> Result<ElementType> {
        let start = bytes.len();
        let mut serializer = crate::ser::raw::RawSerializer::new_value(bytes);
        let result = {
            #[cfg(feature = "serde_path_to_error")]
            {
                serde_path_to_error::serialize(self, &mut serializer).map_err(Error::with_path)
            }
            #[cfg(not(feature = "serde_path_to_error"))]
            {
                self.serialize(&mut serializer).map_err(Error::from)
            }
        }
        .and_then(|()| {
            serializer
                .value_type()
                .ok_or_else(|| Error::serialization("no element type found in serialization"))
        });
        if result.is_err() {
            bytes.truncate(start);
        }
        result
    }
}

impl<'a, T: serde::Deserialize<'a>> FromElementBytes<'a, Serde> for T {
    fn from_element_bytes(el_type: ElementType, bytes: &'a [u8]) -> Result<Self> {
        let deser = crate::de::raw::RawDeserializer::new_typed(bytes, el_type);
        crate::de::deserialize_from_raw(deser)
    }
}

impl<T: serde::de::DeserializeOwned> FromElementBytesOwned<Serde> for T {}
