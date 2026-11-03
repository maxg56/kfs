//! The block allocator core: a list of blocks over a region of bytes, first fit.
//!
//! It knows nothing of paging: a [`Region`] hands out the bytes and grows when no block
//! fits, so the Kernel heap (`kbrk`) and `vmalloc` (`vbrk`) share it.
//!
//! ```text
//! offset 0                                        region end
//! | header | payload ... | header | payload ... | header | payload ... |
//!   16 B     size bytes
//! header: magic u32 | size u32 | state u32 (0 free, 1 used) | 0 u32
//! ```

mod header;

use core::ptr::NonNull;

use header::Header;

/// Alignment of every payload; also the size of a header, so a payload follows it directly.
pub const ALIGN: usize = 16;
const HEADER: usize = 16;
/// Starts every header; anything else there means the list is corrupted.
const MAGIC: u32 = 0xB10C_B10C;

/// The bytes a [`Blocks`] manages.
pub trait Region {
    /// The whole region, [`ALIGN`]-aligned. Its length is a multiple of [`ALIGN`].
    fn bytes(&mut self) -> &mut [u8];

    /// Adds at least `min` bytes at the end of the region; `false` if it can't.
    fn grow(&mut self, min: usize) -> bool;
}

/// Why [`Blocks::free`] refused a pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FreeError {
    /// Outside the region, or not [`ALIGN`]-aligned from its start.
    Outside,
    /// No valid header before the pointer: it was not returned by [`Blocks::alloc`].
    BadMagic,
    /// The block is already free.
    DoubleFree,
}

/// A list of blocks over `R`.
pub struct Blocks<R> {
    region: R,
}

impl<R: Region> Blocks<R> {
    /// Blocks over `region`, which is empty or starts with a free block spanning it all.
    pub const fn new(region: R) -> Self {
        Self { region }
    }

    /// The region the blocks are over.
    pub fn region(&self) -> &R {
        &self.region
    }

    /// A block of at least `size` bytes (16 if `size` is smaller), or `None` when no block
    /// fits and the region can't grow enough. A corrupted header met on the way is a
    /// Kernel panic.
    pub fn alloc(&mut self, size: usize) -> Option<NonNull<u8>> {
        let need = size.max(1).checked_next_multiple_of(ALIGN)?;
        let len = self.region.bytes().len();
        let mut off = 0;
        let mut tail = None;
        while off < len {
            let block = self.read(off);
            if !block.used && block.size >= need {
                return Some(self.take(off, block.size, need));
            }
            tail = Some((off, block));
            off += HEADER + block.size;
        }
        // Nothing fits: the added bytes join a free tail, or make a free block of their own.
        let min = HEADER.checked_add(need)?;
        if !self.region.grow(min) || self.region.bytes().len() < len + min {
            return None;
        }
        let added = self.region.bytes().len() - len;
        let (at, size) = match tail {
            Some((at, Header { size, used: false })) => (at, size + added),
            _ => (len, added - HEADER),
        };
        Some(self.take(at, size, need))
    }

    /// Frees the block `ptr` points to and merges it with free neighbours.
    ///
    /// # Errors
    ///
    /// A [`FreeError`] for a pointer that isn't a used block's; nothing changes then.
    pub fn free(&mut self, ptr: NonNull<u8>) -> Result<(), FreeError> {
        let off = self.header_of(ptr).ok_or(FreeError::Outside)?;
        match self.peek(off).ok_or(FreeError::BadMagic)? {
            Header { used: false, .. } => Err(FreeError::DoubleFree),
            Header { size, .. } => {
                self.write(off, size, false);
                self.coalesce(off);
                Ok(())
            }
        }
    }

    /// The usable size of the used block `ptr` points to.
    pub fn size(&mut self, ptr: NonNull<u8>) -> Option<usize> {
        let off = self.header_of(ptr)?;
        self.peek(off).filter(|h| h.used).map(|h| h.size)
    }

    /// Marks the free block at `off`, of `size` bytes, used for `need` bytes, giving the
    /// rest back as a free block if it can hold a header and a block.
    fn take(&mut self, off: usize, size: usize, need: usize) -> NonNull<u8> {
        if size >= need + HEADER + ALIGN {
            self.write(off + HEADER + need, size - need - HEADER, false);
            self.write(off, need, true);
        } else {
            self.write(off, size, true);
        }
        NonNull::from(&mut self.region.bytes()[off + HEADER..]).cast()
    }

    /// Merges the free neighbours around the block at `freed`, walking from the start up to it.
    fn coalesce(&mut self, freed: usize) {
        let len = self.region.bytes().len();
        let mut off = 0;
        while off <= freed {
            let Header { size, used } = self.read(off);
            let next = off + HEADER + size;
            let neighbour = if used || next >= len {
                None
            } else {
                Some(self.read(next))
            };
            match neighbour {
                Some(Header {
                    size: more,
                    used: false,
                }) => {
                    self.write(off, size + HEADER + more, false);
                }
                _ => off = next,
            }
        }
    }
}

#[cfg(test)]
mod tests;
