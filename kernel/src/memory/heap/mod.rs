//! The Kernel heap: physically contiguous memory in Kernel space, grown by `kbrk`.

mod brk;

use core::ptr::NonNull;

use super::VirtAddr;
use super::blocks::{Block, Blocks};
use super::region::{Heap, HeapError, report_free};
use crate::sync::SpinLock;
pub use brk::HEAP_LIMIT;
use brk::{BRK, move_brk};

static HEAP: SpinLock<Blocks<Heap>> = SpinLock::new(Blocks::new(Heap::new(&BRK, move_brk)));

/// Moves the end of the heap by `increment` bytes (a multiple of 4 KiB) and returns
/// the old end. Growing takes the Frames that follow the heap's physical end, so the heap
/// stays contiguous in physical memory; shrinking gives them back, but never the part
/// `kmalloc` has taken from `kbrk`.
///
/// While the caller holds Pages grown this way, `kmalloc` can't grow the heap (ADR 0013).
///
/// # Errors
///
/// A [`HeapError`], with the end unchanged.
pub fn kbrk(increment: isize) -> Result<VirtAddr, HeapError> {
    // The same order as `kmalloc`, which takes `BRK` while growing.
    let heap = HEAP.lock();
    move_brk(&mut BRK.lock(), increment, heap.region().used())
}

/// A block of at least `size` bytes, 16-aligned and physically contiguous, or `None` when
/// the heap can't grow enough.
pub fn kmalloc(size: usize) -> Option<NonNull<u8>> {
    HEAP.lock().alloc(size)
}

/// Frees a block of [`kmalloc`]. A pointer outside the heap, one that isn't a block's or a
/// double free is a Kernel error, then ignored.
pub fn kfree(ptr: NonNull<u8>) {
    report_free("kfree", ptr, HEAP.lock().free(ptr));
}

/// The usable size of the block of [`kmalloc`] `ptr` points to, or `None` if it isn't one.
pub fn ksize(ptr: NonNull<u8>) -> Option<usize> {
    HEAP.lock().size(ptr)
}

/// Copies the first blocks of the Kernel heap into `out`, returns how many there are in all.
pub fn kblocks(out: &mut [Block]) -> usize {
    HEAP.lock().list(out)
}

#[cfg(test)]
mod tests;
