use crate::{
    RawDocumentBuf,
    convert::{
        ElementFormat,
        Format,
        FromBsonBytesOwned,
        FromElementBytesOwned,
        IntoBsonBytes,
        IntoElementBytes,
    },
    spec::ElementType,
};

fn doc() -> RawDocumentBuf {
    rawdoc! { "a": 1, "b": "two" }
}

/// Checks supported by every format: serialize `&RawDocumentBuf`, deserialize an owned
/// `RawDocumentBuf` from a slice and from a `Vec`.
fn check_owned<F: Format>()
where
    for<'a> &'a RawDocumentBuf: IntoBsonBytes<F>,
    RawDocumentBuf: FromBsonBytesOwned<F>,
{
    let doc = doc();
    let expected = doc.as_bytes();

    assert_eq!(F::into_bson_bytes(&doc).unwrap(), expected);

    // Append preserves existing buffer contents.
    let mut buf = vec![0xAA, 0xBB];
    F::append_bson_bytes(&doc, &mut buf).unwrap();
    F::append_bson_bytes(&doc, &mut buf).unwrap();
    let mut want = vec![0xAA, 0xBB];
    want.extend(expected);
    want.extend(expected);
    assert_eq!(buf, want);

    // Owned result from a borrowed slice and from an owned buffer.
    let from_slice: RawDocumentBuf = F::from_bson_bytes(expected).unwrap();
    assert_eq!(from_slice, doc);
    let from_vec: RawDocumentBuf = F::from_bson_bytes_owned(expected.to_vec()).unwrap();
    assert_eq!(from_vec, doc);

    // Invalid input is rejected.
    assert!(F::from_bson_bytes::<RawDocumentBuf>(&expected[..expected.len() - 1]).is_err());
    assert!(F::from_bson_bytes_owned::<RawDocumentBuf>(vec![1, 2, 3]).is_err());
}

fn check_owned_element<F: ElementFormat>()
where
    for<'a> &'a RawDocumentBuf: IntoElementBytes<F>,
    RawDocumentBuf: FromElementBytesOwned<F>,
{
    let doc = doc();
    let expected = doc.as_bytes();

    assert_eq!(
        F::into_element_bytes(&doc).unwrap(),
        (expected.to_owned(), ElementType::EmbeddedDocument)
    );

    // Append preserves existing buffer contents.
    let mut buf = vec![0xAA, 0xBB];
    F::append_element_bytes(&doc, &mut buf).unwrap();
    F::append_element_bytes(&doc, &mut buf).unwrap();
    let mut want = vec![0xAA, 0xBB];
    want.extend(expected);
    want.extend(expected);
    assert_eq!(buf, want);

    // Owned result from a borrowed slice and from an owned buffer.
    let from_slice: RawDocumentBuf =
        F::from_element_bytes(ElementType::EmbeddedDocument, expected).unwrap();
    assert_eq!(from_slice, doc);
    let from_vec: RawDocumentBuf =
        F::from_element_bytes_owned(ElementType::EmbeddedDocument, expected.to_vec()).unwrap();
    assert_eq!(from_vec, doc);

    // Invalid input is rejected.
    assert!(
        F::from_element_bytes::<RawDocumentBuf>(
            ElementType::EmbeddedDocument,
            &expected[..expected.len() - 1]
        )
        .is_err()
    );
    assert!(
        F::from_element_bytes_owned::<RawDocumentBuf>(ElementType::EmbeddedDocument, vec![1, 2, 3])
            .is_err()
    );
}

/// Round-trips a value through the element traits of format `F`: the reported element type must
/// be `el_type`, and both the borrowed and owned reads must give the value back.
#[cfg(any(feature = "unstable-convert-serde", feature = "unstable-convert-facet"))]
fn check_element_round_trip<F: ElementFormat, T>(val: T, el_type: ElementType)
where
    T: std::fmt::Debug + PartialEq + FromElementBytesOwned<F>,
    for<'a> &'a T: IntoElementBytes<F>,
{
    let (bytes, el) = F::into_element_bytes(&val).unwrap();
    assert_eq!(el, el_type);
    let back: T = F::from_element_bytes(el, &bytes).unwrap();
    assert_eq!(back, val);
    let back: T = F::from_element_bytes_owned(el, bytes).unwrap();
    assert_eq!(back, val);
}

#[cfg(feature = "unstable-convert-direct")]
mod direct {
    use super::*;
    use crate::{RawDocument, convert::Direct};

    #[test]
    fn round_trip() {
        check_owned::<Direct>();
        check_owned_element::<Direct>();

        let doc = doc();
        let bytes = doc.as_bytes();

        // `&RawDocument`, serialized and borrowed from the input.
        assert_eq!(Direct::into_bson_bytes(&*doc).unwrap(), bytes);
        let mut buf = vec![0xAA];
        Direct::append_bson_bytes(&*doc, &mut buf).unwrap();
        assert_eq!(&buf[1..], bytes);
        let _: &RawDocument = Direct::from_bson_bytes(bytes).unwrap();
        assert!(Direct::from_bson_bytes::<&RawDocument>(&bytes[..bytes.len() - 1]).is_err());

        // By-value `RawDocumentBuf` hands over its buffer.
        assert_eq!(Direct::into_bson_bytes(self::doc()).unwrap(), bytes);
        let mut buf = vec![0xAA];
        Direct::append_bson_bytes(self::doc(), &mut buf).unwrap();
        assert_eq!(&buf[1..], bytes);
    }

    /// Round-trips `val` through the element traits, and checks that a wrong type is rejected.
    fn check_value<T>(val: T, el_type: ElementType)
    where
        T: Clone
            + PartialEq
            + std::fmt::Debug
            + IntoElementBytes<Direct>
            + FromElementBytesOwned<Direct>,
        for<'a> &'a T: IntoElementBytes<Direct>,
    {
        let (bytes, t) = Direct::into_element_bytes(val.clone()).unwrap();
        assert_eq!(t, el_type);

        // Append preserves the prefix and agrees with `into_element_bytes`.
        let mut buf = vec![0xAA];
        assert_eq!(
            Direct::append_element_bytes(&val, &mut buf).unwrap(),
            el_type
        );
        assert_eq!(&buf[1..], &bytes[..]);

        let from_slice: T = Direct::from_element_bytes(el_type, &bytes).unwrap();
        assert_eq!(from_slice, val);
        let from_vec: T = Direct::from_element_bytes_owned(el_type, bytes.clone()).unwrap();
        assert_eq!(from_vec, val);

        let wrong = if el_type == ElementType::Null {
            ElementType::MinKey
        } else {
            ElementType::Null
        };
        assert!(Direct::from_element_bytes::<T>(wrong, &bytes).is_err());
    }

    #[test]
    fn values() {
        use crate::{
            Binary,
            Bson,
            DateTime,
            DbPointer,
            Decimal128,
            JavaScriptCodeWithScope,
            RawArrayBuf,
            Regex,
            Timestamp,
            oid::ObjectId,
            spec::BinarySubtype,
        };

        check_value(5i32, ElementType::Int32);
        check_value(true, ElementType::Boolean);
        check_value(1.5f64, ElementType::Double);
        check_value(-7i64, ElementType::Int64);
        check_value(String::from("hi"), ElementType::String);
        check_value(ObjectId::new(), ElementType::ObjectId);
        check_value(DateTime::from_millis(12345), ElementType::DateTime);
        check_value(Decimal128::from_bytes([3; 16]), ElementType::Decimal128);
        check_value(
            Timestamp {
                time: 1,
                increment: 2,
            },
            ElementType::Timestamp,
        );
        check_value(
            Binary {
                subtype: BinarySubtype::Generic,
                bytes: vec![1, 2, 3],
            },
            ElementType::Binary,
        );
        check_value(
            Regex::from_strings("a.*", "i").unwrap(),
            ElementType::RegularExpression,
        );
        check_value(
            JavaScriptCodeWithScope {
                code: "x".into(),
                scope: doc! { "a": 1 },
            },
            ElementType::JavaScriptCodeWithScope,
        );
        check_value(doc! { "a": 1, "b": "two" }, ElementType::EmbeddedDocument);
        check_value(
            vec![Bson::Int32(1), Bson::String("x".into())],
            ElementType::Array,
        );

        let mut arr = RawArrayBuf::new();
        arr.push(1);
        arr.push("x");
        check_value(arr, ElementType::Array);

        let db = DbPointer {
            namespace: "ns".into(),
            id: ObjectId::new(),
        };
        check_value(db, ElementType::DbPointer);
    }
}

#[cfg(feature = "unstable-convert-serde")]
mod serde {
    use super::*;
    use crate::{RawDocument, convert::Serde};

    #[test]
    fn round_trip() {
        check_owned::<Serde>();
        check_owned_element::<Serde>();

        let doc = doc();
        let bytes = doc.as_bytes();
        let _: &RawDocument = Serde::from_bson_bytes(bytes).unwrap();
        assert!(Serde::from_bson_bytes::<&RawDocument>(&bytes[..bytes.len() - 1]).is_err());
    }

    #[derive(Debug, PartialEq, ::serde::Serialize, ::serde::Deserialize)]
    struct Point {
        x: i32,
        y: String,
    }

    // Non-document elements: the payload is a bare value, not a document.

    #[test]
    fn element_i32() {
        check_element_round_trip::<Serde, i32>(42, ElementType::Int32);
    }

    #[test]
    fn element_string() {
        check_element_round_trip::<Serde, String>("hello".to_string(), ElementType::String);
    }

    #[test]
    fn element_array() {
        check_element_round_trip::<Serde, Vec<i32>>(vec![1, 2, 3], ElementType::Array);
    }

    #[test]
    fn element_struct() {
        check_element_round_trip::<Serde, Point>(
            Point {
                x: 1,
                y: "a".into(),
            },
            ElementType::EmbeddedDocument,
        );
    }

    #[test]
    fn element_bson() {
        check_element_round_trip::<Serde, crate::Bson>(crate::Bson::Int64(7), ElementType::Int64);
    }

    #[cfg(feature = "unstable-convert-direct")]
    #[test]
    fn element_from_direct_bytes() {
        use crate::convert::Direct;
        let (bytes, el) = Direct::into_element_bytes(5i32).unwrap();
        assert_eq!(Serde::from_element_bytes::<i32>(el, &bytes).unwrap(), 5);
        let (bytes, el) = Direct::into_element_bytes("s").unwrap();
        assert_eq!(
            Serde::from_element_bytes::<String>(el, &bytes).unwrap(),
            "s"
        );
    }

    #[test]
    fn element_wrong_type_rejected() {
        let (bytes, el) = Serde::into_element_bytes(&"text".to_string()).unwrap();
        assert!(Serde::from_element_bytes::<i32>(el, &bytes).is_err());
    }
}

#[cfg(feature = "unstable-convert-facet")]
mod facet {
    use super::*;

    use crate::convert::{Facet as FacetFormat, Format};
    use ::facet::Facet;

    #[test]
    fn round_trip() {
        check_owned::<FacetFormat>();
        check_owned_element::<FacetFormat>();
    }

    #[derive(Debug, PartialEq, Facet)]
    struct Point {
        x: i32,
        y: String,
    }

    // Non-document elements: the payload is a bare value, not a document.

    #[test]
    fn element_i32() {
        check_element_round_trip::<FacetFormat, i32>(42, ElementType::Int32);
    }

    #[test]
    fn element_string() {
        check_element_round_trip::<FacetFormat, String>("hello".to_string(), ElementType::String);
    }

    #[test]
    fn element_array() {
        check_element_round_trip::<FacetFormat, Vec<i32>>(vec![1, 2, 3], ElementType::Array);
    }

    #[test]
    fn element_nested_array() {
        check_element_round_trip::<FacetFormat, Vec<Vec<i32>>>(
            vec![vec![1, 2], vec![], vec![3]],
            ElementType::Array,
        );
    }

    #[test]
    fn element_struct() {
        check_element_round_trip::<FacetFormat, Point>(
            Point {
                x: 1,
                y: "a".into(),
            },
            ElementType::EmbeddedDocument,
        );
    }

    #[test]
    fn element_wrong_type_rejected() {
        let (bytes, el) = FacetFormat::into_element_bytes(&"text".to_string()).unwrap();
        assert!(FacetFormat::from_element_bytes::<i32>(el, &bytes).is_err());
    }

    #[derive(Debug, PartialEq, Facet)]
    struct Borrowing<'a> {
        name: &'a str,
        count: i32,
    }

    // Serialize through a reference whose lifetime is shorter than that of the data borrowed by
    // the value.
    fn serialize_short_borrow<'long>(val: Borrowing<'long>) -> Vec<u8> {
        let local = Borrowing {
            name: val.name,
            count: val.count,
        };
        let short: &Borrowing<'_> = &local;
        FacetFormat::into_bson_bytes(short).unwrap()
    }

    #[test]
    fn short_reference_to_long_lived_borrow() {
        let name = String::from("hello");
        let bytes = serialize_short_borrow(Borrowing {
            name: &name,
            count: 3,
        });
        let back: Borrowing = FacetFormat::from_bson_bytes(&bytes).unwrap();
        assert_eq!(
            back,
            Borrowing {
                name: "hello",
                count: 3
            }
        );
    }

    // The value is borrowed for a strictly shorter time than the data it holds, and the data
    // outlives the call.
    #[test]
    fn borrow_shorter_than_contents() {
        let name = String::from("hello");
        let val = Borrowing {
            name: &name,
            count: 1,
        };
        let first = FacetFormat::into_bson_bytes(&val).unwrap();
        // `val` is still usable (and its contents still borrowed) after the short borrow ends.
        let second = FacetFormat::into_bson_bytes(&val).unwrap();
        assert_eq!(first, second);
    }

    // Owned data, 'static contents, short borrow.
    #[test]
    fn static_contents_short_borrow() {
        #[derive(Facet)]
        struct Owned {
            s: String,
        }
        let bytes = {
            let o = Owned { s: "x".into() };
            FacetFormat::into_bson_bytes(&o).unwrap()
        };
        assert!(!bytes.is_empty());
    }

    // A type invariant in its lifetime can't be shortened by subtyping, so the borrow lifetime
    // of the reference must be independent of the facet lifetime.
    #[derive(Facet)]
    struct Invariant<'a> {
        count: i32,
        #[facet(skip)]
        _marker: std::marker::PhantomData<fn(&'a ()) -> &'a ()>,
    }

    #[test]
    fn invariant_type_short_borrow() {
        fn go<'long>(val: Invariant<'long>) -> Vec<u8> {
            let r: &Invariant<'long> = &val;
            FacetFormat::into_bson_bytes(r).unwrap()
        }
        let bytes = go(Invariant {
            count: 5,
            _marker: std::marker::PhantomData,
        });
        assert!(!bytes.is_empty());
    }
}
