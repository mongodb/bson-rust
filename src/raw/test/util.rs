use crate::{Document, RawDocumentBuf};

use pretty_assertions::assert_eq;

pub(super) fn build_test(expected: Document, build: impl FnOnce(&mut RawDocumentBuf)) {
    let bytes = expected.encode_to_vec().unwrap();
    let mut buf = RawDocumentBuf::new();
    build(&mut buf);
    assert_eq!(buf.as_bytes(), bytes);
}
