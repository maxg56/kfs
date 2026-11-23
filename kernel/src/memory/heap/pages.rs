//! A Heap's Pages as the block allocator's [`Region`]: from its start up to its end.

use core::marker::PhantomData;
use core::ops::Range;

use super::{Backing, HeapError};
use crate::arch::x86::paging::kernel_bytes;
use crate::memory::blocks::Region;
use crate::memory::{FRAME_SIZE, Page, VirtAddr, free_page};

pub struct Pages<B> {
    /// The bytes the blocks span: the whole Heap, unless a `brk` caller holds Pages past it.
    bytes: &'static mut [u8],
    /// From the start to the end; `None` until the end first moves.
    brk: Option<Range<u32>>,
    backing: PhantomData<fn() -> B>,
}

impl<B: Backing> Pages<B> {
    pub const fn new() -> Self {
        Self {
            bytes: &mut [],
            brk: None,
            backing: PhantomData,
        }
    }

    pub fn used(&self) -> usize {
        self.bytes.len()
    }

    pub fn end(&self) -> Option<VirtAddr> {
        self.brk.as_ref().map(|brk| VirtAddr(brk.end))
    }

    /// Moves the end for a `brk` caller: never into the bytes the blocks span.
    pub fn brk(&mut self, increment: isize) -> Result<VirtAddr, HeapError> {
        self.move_end(increment, self.bytes.len())
    }

    fn range(&mut self) -> &mut Range<u32> {
        self.brk.get_or_insert_with(|| {
            let start = B::start();
            start..start
        })
    }

    /// Moves the end by `increment` bytes, keeping at least `keep` bytes from the start,
    /// and returns the old end. On the first Page the Backing can't back, the Pages added
    /// so far go back and the end stays.
    fn move_end(&mut self, increment: isize, keep: usize) -> Result<VirtAddr, HeapError> {
        if increment % FRAME_SIZE as isize != 0 {
            return Err(HeapError::Unaligned); // before the start is placed: a refusal places nothing
        }
        let Range { start, end: old } = *self.range();
        let new = u32::try_from(i64::from(old) + increment as i64).map_err(|_| HeapError::Limit)?;
        if !(start..=B::LIMIT).contains(&new) {
            return Err(HeapError::Limit);
        }
        if increment < 0 {
            if ((new - start) as usize) < keep {
                return Err(HeapError::InUse);
            }
            release(new, old);
        }
        for page in (old..new).step_by(FRAME_SIZE as usize) {
            let backed = Page::at(VirtAddr(page))
                .map_err(HeapError::Map)
                .and_then(B::back);
            if let Err(error) = backed {
                release(old, page);
                return Err(error);
            }
        }
        self.range().end = new;
        Ok(VirtAddr(old))
    }

    /// Moves the end for the blocks and rebuilds the slice over the whole Heap. Refuses
    /// while a `brk` caller holds Pages past the slice: the end isn't the Heap's, and moving
    /// it would hand out, or unmap, the caller's Pages (ADR 0013).
    fn resize(&mut self, increment: isize) -> bool {
        let len = self.bytes.len();
        if self.range().len() != len {
            return false;
        }
        // Dropped first, so the old and the new slice never live together, nor a slice over
        // Pages being unmapped.
        self.bytes = &mut [];
        let moved = self
            .move_end(increment, len.saturating_add_signed(increment))
            .is_ok();
        let Range { start, end } = *self.range();
        // SAFETY: the Heap owns `start..end`: the check above leaves no `brk` caller's Pages
        // in it, this is the only slice over it, and the range is unmapped only by
        // `move_end`, which refuses to cut into the slice that is rebuilt here.
        let bytes = unsafe { kernel_bytes(start, end - start) };
        // Pages of the Heap that are not mapped writable mean the tables lie, and going on
        // with an empty slice would let the next block overwrite live ones.
        self.bytes = bytes.expect("the heap's Pages are not mapped");
        moved
    }
}

/// Unmaps the Pages from `from` up to `to` and frees their Frames.
fn release(from: u32, to: u32) {
    for addr in (from..to).step_by(FRAME_SIZE as usize) {
        if let Ok(page) = Page::at(VirtAddr(addr)) {
            let _ = free_page(page);
        }
    }
}

impl<B: Backing> Region for Pages<B> {
    fn bytes(&mut self) -> &mut [u8] {
        self.bytes
    }

    fn grow(&mut self, min: usize) -> bool {
        min.checked_next_multiple_of(FRAME_SIZE as usize)
            .and_then(|pages| isize::try_from(pages).ok())
            .is_some_and(|increment| self.resize(increment))
    }

    fn shrink(&mut self, max: usize) -> usize {
        let cut = max / FRAME_SIZE as usize * FRAME_SIZE as usize;
        if cut > 0 && isize::try_from(cut).is_ok_and(|cut| self.resize(-cut)) {
            cut
        } else {
            0
        }
    }
}
