//! The end of the Kernel heap: where it starts, and how it moves Page by Page.

use core::ops::Range;

use crate::arch::x86::{KERNEL_VMA, kernel_image};
use crate::memory::region::{self, HeapError};
use crate::memory::{FRAME_SIZE, FRAMES, Frame, Page, PhysAddr, VirtAddr};
use crate::memory::{WRITABLE, alloc_frame_at, free_frame, map};
use crate::sync::SpinLock;

/// The heap never grows to this address or past it (256 MiB of heap at most), so the rest
/// of Kernel space stays free for `vmalloc` (KFS-3).
pub const HEAP_LIMIT: u32 = 0xD000_0000;

/// How many Frames in a row must be free where the heap starts.
const ROOM: u32 = 64;

/// The heap's bounds; empty (`0..0`) until the first move sets its start.
pub static BRK: SpinLock<Range<u32>> = SpinLock::new(0..0);

/// The first Page after the Kernel image that is followed by [`ROOM`] free Frames, as a
/// virtual address. The Frames just after the image go first to what boot and the first
/// page tables take with `alloc_frame`, which hands out the lowest Frame, so the heap
/// starts past them: it can then grow without meeting a used Frame.
fn first_room() -> u32 {
    let free = |addr: u32| Frame::at(PhysAddr(addr)).is_ok_and(|f| FRAMES.lock().is_free(f));
    let mut run = 0;
    let mut addr = kernel_image().end.next_multiple_of(FRAME_SIZE);
    while run < ROOM && addr < HEAP_LIMIT - KERNEL_VMA {
        run = if free(addr) { run + 1 } else { 0 };
        addr += FRAME_SIZE;
    }
    addr - run * FRAME_SIZE + KERNEL_VMA
}

/// Moves the end of `brk`, starting it at the first room if it never moved, as
/// [`region::move_brk`] does; the Kernel heap takes the Frames at the matching physical addresses.
pub fn move_brk(
    brk: &mut Range<u32>,
    increment: isize,
    used: usize,
) -> Result<VirtAddr, HeapError> {
    if brk.end == 0 {
        let start = first_room();
        *brk = start..start;
    }
    region::move_brk(brk, HEAP_LIMIT, increment, used, map_next)
}

/// Maps the Page at `page` onto the Frame at its physical address.
fn map_next(page: u32) -> Result<(), HeapError> {
    let page = Page::at(VirtAddr(page)).map_err(HeapError::Map)?;
    let frame = alloc_frame_at(PhysAddr(page.start().0 - KERNEL_VMA)).map_err(HeapError::Frame)?;
    map(page, frame, WRITABLE).map_err(|error| {
        let _ = free_frame(frame);
        HeapError::Map(error)
    })
}
