//! The Kernel heap: physically contiguous memory in Kernel space, grown by `kbrk`.

use core::ptr::NonNull;

use super::heap::{Backing, Heap, HeapError, report_free};
use super::{FRAME_SIZE, FRAMES, Frame, Page, PhysAddr, VirtAddr};
use super::{WRITABLE, alloc_frame_at, free_frame, map};
use crate::arch::x86::{KERNEL_VMA, kernel_image};

/// The heap never grows past this address (256 MiB of heap at most), so the rest of Kernel
/// space stays free for the Virtual heap.
pub const HEAP_LIMIT: u32 = 0xD000_0000;

/// How many Frames in a row must be free where the heap starts.
const ROOM: u32 = 64;

/// The Kernel heap's Backing: each Page on the Frame at its physical address
/// (`virt - 0xC0000000`), so the heap is contiguous in physical memory too.
pub struct Contiguous;

impl Backing for Contiguous {
    const LIMIT: u32 = HEAP_LIMIT;
    /// `Box`, `Vec` and `String` free near the end all the time (ADR 0012): trimming would
    /// map and unmap a Page each time.
    const TRIM: bool = false;

    /// The first Page after the Kernel image that is followed by [`ROOM`] free Frames. The
    /// Frames just after the image go first to what boot and the first page tables take with
    /// `alloc_frame`, which hands out the lowest Frame, so the heap starts past them: it can
    /// then grow without meeting a used Frame.
    fn start() -> u32 {
        let free = |addr: u32| Frame::at(PhysAddr(addr)).is_ok_and(|f| FRAMES.lock().is_free(f));
        let mut run = 0;
        let mut addr = kernel_image().end.next_multiple_of(FRAME_SIZE);
        while run < ROOM && addr < HEAP_LIMIT - KERNEL_VMA {
            run = if free(addr) { run + 1 } else { 0 };
            addr += FRAME_SIZE;
        }
        addr - run * FRAME_SIZE + KERNEL_VMA
    }

    fn back(page: Page) -> Result<(), HeapError> {
        let frame =
            alloc_frame_at(PhysAddr(page.start().0 - KERNEL_VMA)).map_err(HeapError::Frame)?;
        map(page, frame, WRITABLE).map_err(|error| {
            let _ = free_frame(frame);
            HeapError::Map(error)
        })
    }
}

/// The Kernel heap.
pub static KERNEL_HEAP: Heap<Contiguous> = Heap::new();

/// Moves the end of the Kernel heap by `increment` bytes (a multiple of 4 KiB) and returns
/// the old end, as [`Heap::brk`]: growing takes the Frames that follow the heap's physical
/// end, so it stays contiguous in physical memory.
///
/// # Errors
///
/// A [`HeapError`], with the end unchanged.
pub fn kbrk(increment: isize) -> Result<VirtAddr, HeapError> {
    KERNEL_HEAP.brk(increment)
}

/// A block of at least `size` bytes, 16-aligned and physically contiguous, or `None` when
/// the heap can't grow enough.
pub fn kmalloc(size: usize) -> Option<NonNull<u8>> {
    KERNEL_HEAP.alloc(size)
}

/// Frees a block of [`kmalloc`]. A pointer outside the heap, one that isn't a block's or a
/// double free is a Kernel error, then ignored.
pub fn kfree(ptr: NonNull<u8>) {
    report_free("kfree", ptr, KERNEL_HEAP.free(ptr));
}

/// The usable size of the block of [`kmalloc`] `ptr` points to, or `None` if it isn't one.
pub fn ksize(ptr: NonNull<u8>) -> Option<usize> {
    KERNEL_HEAP.size(ptr)
}

#[cfg(test)]
mod tests;
