//! The Kernel heap: physically contiguous memory in Kernel space, grown by `kbrk`.

mod brk;

use core::ptr::NonNull;

use super::blocks::{Blocks, Region};
use super::{FRAME_SIZE, VirtAddr};
use crate::arch::x86::paging::kernel_bytes;
use crate::kernel_error;
use crate::sync::SpinLock;
pub use brk::HeapError;
use brk::{BRK, move_brk};

/// The heap as the block allocator's [`Region`]: its start up to the end `kbrk` has reached
/// for it.
struct Heap {
    bytes: &'static mut [u8],
}

impl Region for Heap {
    fn bytes(&mut self) -> &mut [u8] {
        self.bytes
    }

    fn grow(&mut self, min: usize) -> bool {
        let Some(increment) = min
            .checked_next_multiple_of(FRAME_SIZE as usize)
            .and_then(|pages| isize::try_from(pages).ok())
        else {
            return false;
        };
        let mut brk = BRK.lock();
        let Ok(old) = move_brk(&mut brk, increment, self.bytes.len()) else {
            return false;
        };
        let start = brk.start;
        // Dropped first, so the old and the new slice never live together.
        self.bytes = &mut [];
        // SAFETY: the heap owns `start..brk.end`: this is the only slice over it, and the
        // range is unmapped only by `move_brk`, which refuses to cut into `self.bytes`.
        let bytes = unsafe { kernel_bytes(start, old.0 - start + increment as u32) };
        // `move_brk` just mapped these Pages writable: failing here means the tables lie,
        // and going on with an empty slice would let the next block overwrite live ones.
        self.bytes = bytes.expect("the Kernel heap's Pages are not mapped");
        true
    }
}

static HEAP: SpinLock<Blocks<Heap>> = SpinLock::new(Blocks::new(Heap { bytes: &mut [] }));

/// Moves the end of the heap by `increment` bytes (a multiple of [`FRAME_SIZE`]) and returns
/// the old end. Growing takes the Frames that follow the heap's physical end, so the heap
/// stays contiguous in physical memory; shrinking gives them back, but never the part
/// `kmalloc` has taken from `kbrk`.
///
/// # Errors
///
/// A [`HeapError`], with the end unchanged.
pub fn kbrk(increment: isize) -> Result<VirtAddr, HeapError> {
    // The same order as `kmalloc`, which takes `BRK` while growing.
    let heap = HEAP.lock();
    move_brk(&mut BRK.lock(), increment, heap.region().bytes.len())
}

/// A block of at least `size` bytes, 16-aligned and physically contiguous, or `None` when
/// the heap can't grow enough.
pub fn kmalloc(size: usize) -> Option<NonNull<u8>> {
    HEAP.lock().alloc(size)
}

/// Frees a block of [`kmalloc`]. A pointer outside the heap, one that isn't a block's or a
/// double free is a Kernel error, then ignored.
pub fn kfree(ptr: NonNull<u8>) {
    let freed = HEAP.lock().free(ptr);
    if let Err(error) = freed {
        kernel_error!("kfree({ptr:p}): {error:?}");
    }
}

/// The usable size of the block of [`kmalloc`] `ptr` points to, or `None` if it isn't one.
pub fn ksize(ptr: NonNull<u8>) -> Option<usize> {
    HEAP.lock().size(ptr)
}

#[cfg(test)]
mod tests;
