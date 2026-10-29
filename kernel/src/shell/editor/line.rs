//! The fixed-size line the [`LineEditor`](super::LineEditor) and the
//! [`History`](super::History) store.

use super::LINE_MAX;

/// Printable ASCII in a fixed-size buffer.
#[derive(Clone, Copy)]
pub struct Line {
    pub bytes: [u8; LINE_MAX],
    pub len: usize,
}

impl Line {
    pub const EMPTY: Self = Self {
        bytes: [0; LINE_MAX],
        len: 0,
    };

    pub fn as_str(&self) -> &str {
        ascii(&self.bytes[..self.len])
    }

    /// Replaces the contents with `text`, cut to [`LINE_MAX`].
    pub fn set(&mut self, text: &str) {
        self.len = text.len().min(LINE_MAX);
        self.bytes[..self.len].copy_from_slice(&text.as_bytes()[..self.len]);
    }
}

/// `bytes` as text: a [`Line`] only ever stores printable ASCII.
pub fn ascii(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or_default()
}
