use super::LINE_MAX;

#[derive(Clone, Copy)]
/// A line of printable ASCII held in a fixed array, since there is no allocator.
pub struct Line {
    /// Storage; only the first `len` bytes mean anything.
    pub bytes: [u8; LINE_MAX],
    /// Bytes in use, at most [`LINE_MAX`].
    pub len: usize,
}

impl Line {
    /// The line with no characters.
    pub const EMPTY: Self = Self {
        bytes: [0; LINE_MAX],
        len: 0,
    };

    /// The characters in use, as text.
    pub fn as_str(&self) -> &str {
        ascii(&self.bytes[..self.len])
    }

    /// Replaces the contents with `text`, cut to [`LINE_MAX`] bytes if longer.
    pub fn set(&mut self, text: &str) {
        self.len = text.len().min(LINE_MAX);
        self.bytes[..self.len].copy_from_slice(&text.as_bytes()[..self.len]);
    }
}

/// `bytes` as text: a [`Line`] only ever stores printable ASCII.
pub fn ascii(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or_default()
}
