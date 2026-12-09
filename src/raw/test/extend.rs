use super::util::build_test;
use crate::{raw::cstr, Document, RawDocumentBuf};

fn raw(doc: Document) -> RawDocumentBuf {
    RawDocumentBuf::from_document(doc).unwrap()
}

#[test]
fn empty_into_empty() {
    let expected = doc! {};
    build_test(expected, |buf| {
        buf.extend(raw(doc! {}));
    });
}

#[test]
fn non_empty_into_empty() {
    let expected = doc! { "a": 1_i32 };
    build_test(expected, |buf| {
        buf.extend(raw(doc! { "a": 1_i32 }));
    });
}

#[test]
fn empty_into_non_empty() {
    let expected = doc! { "a": 1_i32 };
    build_test(expected, |buf| {
        buf.append(cstr!("a"), 1_i32);
        buf.extend(raw(doc! {}));
    });
}

#[test]
fn multiple() {
    let expected = doc! {
        "a": 1_i32,
        "b": "two",
        "c": { "d": 3_i32 },
        "e": [4_i32]
    };
    build_test(expected, |buf| {
        buf.extend(raw(doc! { "a": 1_i32 }));
        buf.extend(raw(doc! { "b": "two", "c": { "d": 3_i32 } }));
        buf.extend(raw(doc! {}));
        buf.extend(raw(doc! { "e": [4_i32] }));
    });
}

#[test]
fn interleaved_with_append() {
    let expected = doc! {
        "a": 1_i32,
        "b": 2_i32,
        "c": 3_i32,
        "d": 4_i32
    };
    build_test(expected, |buf| {
        buf.append(cstr!("a"), 1_i32);
        buf.extend(raw(doc! { "b": 2_i32, "c": 3_i32 }));
        buf.append(cstr!("d"), 4_i32);
    });
}
