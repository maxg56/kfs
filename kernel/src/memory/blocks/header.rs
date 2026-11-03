//! Block headers: how they sit in the region's bytes.

use core::ptr::NonNull;

use super::{ALIGN, Blocks, HEADER, MAGIC, Region};

#[derive(Clone, Copy)]
pub struct Header {
    pub size: usize,
    pub used: bool,
}

impl<R: Region> Blocks<R> {
    /// Where the header of the block `ptr` points to would be, if that is in the region.
    pub(super) fn header_of(&mut self, ptr: NonNull<u8>) -> Option<usize> {
        let bytes = self.region.bytes();
        let off = (ptr.as_ptr() as usize).checked_sub(bytes.as_ptr() as usize + HEADER)?;
        (off < bytes.len() && off % ALIGN == 0).then_some(off)
    }

    /// The header at `off`, or `None` if it isn't a valid one.
    pub(super) fn peek(&mut self, off: usize) -> Option<Header> {
        let bytes = self.region.bytes();
        let len = bytes.len();
        let b = bytes.get(off..off.checked_add(HEADER)?)?;
        let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let (size, state) = (word(4) as usize, word(8));
        let valid = word(0) == MAGIC && state <= 1 && size % ALIGN == 0;
        (valid && size <= len - off - HEADER).then_some(Header {
            size,
            used: state == 1,
        })
    }

    /// Like [`peek`](Self::peek), but a bad header is a Kernel panic: a walk met it.
    pub(super) fn read(&mut self, off: usize) -> Header {
        self.peek(off)
            .unwrap_or_else(|| panic!("corrupted block header at offset {off:#x}"))
    }

    pub(super) fn write(&mut self, off: usize, size: usize, used: bool) {
        let words = [MAGIC, size as u32, u32::from(used), 0];
        let header = &mut self.region.bytes()[off..off + HEADER];
        for (bytes, word) in header.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
    }
}
