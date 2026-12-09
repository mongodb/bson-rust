use crate::{raw::CStr, RawBsonRef};

pub(super) struct RawWriter<'a> {
    data: &'a mut Vec<u8>,
}

impl<'a> RawWriter<'a> {
    pub(super) fn new(data: &'a mut Vec<u8>) -> Self {
        Self { data }
    }

    pub(super) fn append(&mut self, key: &CStr, value: RawBsonRef) {
        let original_len = self.data.len();
        self.data[original_len - 1] = value.element_type() as u8;

        key.append_to(self.data);
        value.append_to(self.data);

        self.finish();
    }

    pub(super) fn extend(&mut self, other: &[u8]) {
        // Drop trailing null, then copy the other document's elements (everything between its
        // length prefix and its trailing null)
        self.data.pop();
        self.data.extend_from_slice(&other[4..other.len() - 1]);
        self.finish();
    }

    /// Append the trailing null byte and update the length prefix.
    fn finish(&mut self) {
        self.data.push(0);
        let new_len = (self.data.len() as i32).to_le_bytes();
        self.data[0..4].copy_from_slice(&new_len);
    }
}
