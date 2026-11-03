/// A layout: for each scancode below its length, the character without and with Shift,
/// or 0 for a key that types none. A new layout (e.g. AZERTY) is another pair of tables.
pub struct Layout {
    plain: &'static [u8],
    shifted: &'static [u8],
}

impl Layout {
    /// The character `scancode` types, with Shift if `shift`, or `None` for a key that types none or a scancode past the table.
    pub(super) fn translate(&self, scancode: u8, shift: bool) -> Option<char> {
        let table = if shift { self.shifted } else { self.plain };
        match table.get(scancode as usize) {
            Some(&byte) if byte != 0 => Some(byte as char),
            _ => None,
        }
    }
}

/// The US QWERTY layout, for scancode set 1.
pub const US_QWERTY: Layout = Layout {
    plain: b"\0\x001234567890-=\0\0qwertyuiop[]\0\0asdfghjkl;'`\0\\zxcvbnm,./\0\0\0 ",
    shifted: b"\0\0!@#$%^&*()_+\0\0QWERTYUIOP{}\0\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0\0\0 ",
};

#[cfg(test)]
mod tests;
