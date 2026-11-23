//! The Virtual heap: memory contiguous in virtual addresses only, grown by `vbrk`.

use core::ops::Range;
use core::ptr::NonNull;

use super::heap::{Backing, Heap, HeapError, report_free};
use super::kheap::HEAP_LIMIT;
use super::{Page, VirtAddr, WRITABLE, alloc_page};
use crate::arch::x86::paging::RECURSIVE_SPACE;

/// Where the Virtual heap lives: from the Kernel heap's limit to the recursive mapping.
pub const VHEAP: Range<u32> = HEAP_LIMIT..RECURSIVE_SPACE.start;

/// The Virtual heap's Backing: each Page on any free Frame.
pub struct AnyFrame;

impl Backing for AnyFrame {
    const LIMIT: u32 = VHEAP.end;
    /// Big buffers come and go: their Frames go back as soon as they are free.
    const TRIM: bool = true;

    fn start() -> u32 {
        VHEAP.start
    }

    fn back(page: Page) -> Result<(), HeapError> {
        alloc_page(page, WRITABLE).map(drop).map_err(HeapError::Map)
    }
}

/// The Virtual heap.
pub static VIRTUAL_HEAP: Heap<AnyFrame> = Heap::new();

/// Moves the end of the Virtual heap by `increment` bytes (a multiple of 4 KiB) and returns
/// the old end, as [`Heap::brk`]: growing maps any free Frame at each new Page.
///
/// # Errors
///
/// A [`HeapError`] (unaligned, past [`VHEAP`], in use, or RAM exhausted), with the end
/// unchanged.
pub fn vbrk(increment: isize) -> Result<VirtAddr, HeapError> {
    VIRTUAL_HEAP.brk(increment)
}

/// A block of at least `size` bytes, 16-aligned and contiguous in virtual addresses, or
/// `None` when the Virtual heap can't grow enough.
pub fn vmalloc(size: usize) -> Option<NonNull<u8>> {
    VIRTUAL_HEAP.alloc(size)
}

/// Frees a block of [`vmalloc`] and returns the whole Pages free at the end of the heap. A
/// pointer outside the heap, one that isn't a block's or a double free is a Kernel error,
/// then ignored.
pub fn vfree(ptr: NonNull<u8>) {
    report_free("vfree", ptr, VIRTUAL_HEAP.free(ptr));
}

/// The usable size of the block of [`vmalloc`] `ptr` points to, or `None` if it isn't one.
pub fn vsize(ptr: NonNull<u8>) -> Option<usize> {
    VIRTUAL_HEAP.size(ptr)
}

#[cfg(test)]
mod tests;
