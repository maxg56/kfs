//! The Symbol table: function names by address, built from the linked Kernel by
//! tools/symbols.py and linked back in (ADR 0008).
//!
//! Little-endian: `u32 count`, `u32 address[count]` ascending, `u32 name_offset[count + 1]`,
//! then the names. Name `i` is `names[name_offset[i]..name_offset[i + 1]]`; an empty name
//! ends the function before it (the end of .text). A build made without symbols has an
//! empty table, and a malformed one finds nothing.

use crate::arch::x86;

/// A view of the Symbol table bytes; the layout is in the module docs. It owns nothing,
/// and a malformed table just finds nothing.
pub struct Table<'a>(&'a [u8]);

impl<'a> Table<'a> {
    /// Wraps `bytes` without checking them: [`Self::lookup`] does that on every call.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let table = Table::new(bytes);
    /// if let Some((name, offset)) = table.lookup(eip) {
    ///     println!("{name}+{offset:#x}");
    /// }
    /// ```
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// The little-endian word at byte `at`.
    fn word(&self, at: usize) -> Option<u32> {
        let bytes = self.0.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }

    /// The function holding `addr` and how far into it `addr` is: the last symbol at or
    /// below it, by binary search; none before the first or from the end of .text on.
    pub fn lookup(&self, addr: u32) -> Option<(&'a str, u32)> {
        let count = self.word(0)? as usize;
        // The header and both arrays must fit (it also keeps the index arithmetic below
        // from overflowing).
        if self.0.len() < count.checked_mul(8)?.checked_add(8)? {
            return None;
        }
        let offsets = 4 + 4 * count;
        let names = offsets + 4 * (count + 1);
        let (mut low, mut high) = (0, count);
        while low < high {
            let mid = low + (high - low) / 2;
            if self.word(4 + 4 * mid)? <= addr {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let symbol = low.checked_sub(1)?;
        let start = self.word(4 + 4 * symbol)?;
        let from = names.checked_add(self.word(offsets + 4 * symbol)? as usize)?;
        let to = names.checked_add(self.word(offsets + 4 * symbol + 4)? as usize)?;
        let name = core::str::from_utf8(self.0.get(from..to)?).ok()?;
        (!name.is_empty()).then_some((name, addr - start))
    }
}

/// The Symbol table linked into this Kernel; empty when the build made none.
pub fn table() -> Table<'static> {
    Table::new(x86::symbol_table())
}

#[cfg(test)]
pub(crate) mod tests;
