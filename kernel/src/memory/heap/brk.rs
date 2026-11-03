//! The end of the Kernel heap: where it starts, and how it moves Page by Page.

use core::ops::Range;

use crate::arch::x86::{KERNEL_VMA, kernel_image};
use crate::memory::{FRAME_SIZE, FRAMES, Frame, FrameError, MapError, Page, PhysAddr, VirtAddr};
use crate::memory::{WRITABLE, alloc_frame_at, free_frame, free_page, map};
use crate::sync::SpinLock;

/// The heap never grows to this address or past it (256 MiB of heap at most), so the rest
/// of Kernel space stays free for `vmalloc` (KFS-3).
pub const HEAP_LIMIT: u32 = 0xD000_0000;

/// How many Frames in a row must be free where the heap starts.
const ROOM: u32 = 64;

/// Why [`kbrk`](super::kbrk) refused to move the end of the heap; none of these is fatal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeapError {
    /// The increment isn't a multiple of [`FRAME_SIZE`].
    Unaligned,
    /// The end would leave `heap start..=HEAP_LIMIT`.
    Limit,
    /// The end would cut into the blocks of `kmalloc`.
    InUse,
    /// The Frame after the heap's physical end can't be had (e.g. it is already used).
    Frame(FrameError),
    /// The Page can't be mapped.
    Map(MapError),
}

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

/// Moves the end of `brk` by `increment` bytes and returns the old end. A shrink may not
/// go below `used` bytes from the start, the part the block allocator manages.
pub fn move_brk(
    brk: &mut Range<u32>,
    increment: isize,
    used: usize,
) -> Result<VirtAddr, HeapError> {
    if brk.end == 0 {
        let start = first_room();
        *brk = start..start;
    }
    let Range { start, end: old } = *brk;
    if increment % FRAME_SIZE as isize != 0 {
        return Err(HeapError::Unaligned);
    }
    let new = u32::try_from(i64::from(old) + increment as i64).map_err(|_| HeapError::Limit)?;
    if !(start..=HEAP_LIMIT).contains(&new) {
        return Err(HeapError::Limit);
    }
    if increment < 0 {
        if ((new - start) as usize) < used {
            return Err(HeapError::InUse);
        }
        release(new, old);
    }
    for page in (old..new).step_by(FRAME_SIZE as usize) {
        if let Err(error) = map_next(page) {
            release(old, page);
            return Err(error);
        }
    }
    brk.end = new;
    Ok(VirtAddr(old))
}

/// Unmaps the Pages from `from` up to `to` and frees their Frames.
fn release(from: u32, to: u32) {
    for addr in (from..to).step_by(FRAME_SIZE as usize) {
        if let Ok(page) = Page::at(VirtAddr(addr)) {
            let _ = free_page(page);
        }
    }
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
