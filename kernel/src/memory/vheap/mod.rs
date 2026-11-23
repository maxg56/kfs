//! The virtual heap: memory contiguous in virtual addresses only, grown by `vbrk`.

use core::ops::Range;
use core::ptr::NonNull;

use super::blocks::{Block, Blocks};
use super::heap::HEAP_LIMIT;
use super::region::{self, Heap, HeapError, report_free};
use super::{Page, VirtAddr, WRITABLE, alloc_page};
use crate::arch::x86::paging::RECURSIVE_SPACE;
use crate::sync::SpinLock;

/// Where the virtual heap lives: from the Kernel heap's limit to the recursive mapping.
pub const VHEAP: Range<u32> = HEAP_LIMIT..RECURSIVE_SPACE.start;

/// The heap's bounds; empty at the start of [`VHEAP`] until the first move grows it.
static BRK: SpinLock<Range<u32>> = SpinLock::new(VHEAP.start..VHEAP.start);

/// Moves the end of `brk` as [`region::move_brk`] does; the virtual heap takes any free Frame.
fn move_brk(brk: &mut Range<u32>, increment: isize, used: usize) -> Result<VirtAddr, HeapError> {
    region::move_brk(brk, VHEAP.end, increment, used, |page| {
        let page = Page::at(VirtAddr(page)).map_err(HeapError::Map)?;
        alloc_page(page, WRITABLE).map(drop).map_err(HeapError::Map)
    })
}

/// Moves the end of the virtual heap by `increment` bytes (a multiple of 4 KiB) and returns
/// the old end. Growing maps any free Frame at each new Page; shrinking unmaps and frees,
/// but never the part `vmalloc` has taken from `vbrk`.
///
/// While the caller holds Pages grown this way, `vmalloc` can't grow the heap (ADR 0013).
///
/// # Errors
///
/// A [`HeapError`] (unaligned, past [`VHEAP`], in use, or RAM exhausted), with the end
/// unchanged.
pub fn vbrk(increment: isize) -> Result<VirtAddr, HeapError> {
    // The same order as `vmalloc`, which takes `BRK` while growing.
    let heap = HEAP.lock();
    move_brk(&mut BRK.lock(), increment, heap.region().used())
}

static HEAP: SpinLock<Blocks<Heap>> = SpinLock::new(Blocks::new(Heap::new(&BRK, move_brk)));

/// A block of at least `size` bytes, 16-aligned and contiguous in virtual addresses, or
/// `None` when the virtual heap can't grow enough.
pub fn vmalloc(size: usize) -> Option<NonNull<u8>> {
    HEAP.lock().alloc(size)
}

/// Frees a block of [`vmalloc`] and returns the whole Pages free at the end of the heap. A
/// pointer outside the heap, one that isn't a block's or a double free is a Kernel error,
/// then ignored.
pub fn vfree(ptr: NonNull<u8>) {
    let mut heap = HEAP.lock();
    let freed = heap.free(ptr);
    if freed.is_ok() {
        heap.trim();
    }
    drop(heap);
    report_free("vfree", ptr, freed);
}

/// The usable size of the block of [`vmalloc`] `ptr` points to, or `None` if it isn't one.
pub fn vsize(ptr: NonNull<u8>) -> Option<usize> {
    HEAP.lock().size(ptr)
}

/// Copies the first blocks of the virtual heap into `out`, returns how many there are in all.
pub fn vblocks(out: &mut [Block]) -> usize {
    HEAP.lock().list(out)
}

#[cfg(test)]
mod tests;
