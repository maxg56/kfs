// Paging and the Kernel heaps (KFS-3) are the callers outside the tests.
#![cfg_attr(not(test), allow(dead_code))]

mod allocator;
mod blocks;
mod frames;
mod heap;
mod kheap;
mod pages;
mod vheap;

pub use blocks::Block;
use frames::{FrameAllocator, WORDS};
pub use frames::{FrameError, Stats};
#[allow(unused_imports)] // no caller outside the tests yet
pub use heap::{Backing, Heap, HeapError, Inspect};
#[allow(unused_imports)] // no caller outside the tests yet
pub use kheap::{Contiguous, HEAP_LIMIT, KERNEL_HEAP, kbrk, kfree, kmalloc, ksize};
#[allow(unused_imports)] // no caller outside the tests yet
pub use pages::{
    MapError, Page, USER, VirtAddr, WRITABLE, alloc_page, free_page, map, translate, unmap,
};
#[allow(unused_imports)] // no caller outside the tests yet
pub use vheap::{AnyFrame, VHEAP, VIRTUAL_HEAP, vbrk, vfree, vmalloc, vsize};

use crate::arch::x86;
use crate::multiboot::MemoryMap;
use crate::sync::SpinLock;

/// 4 KiB: the x86 page size, so one Frame backs one page.
pub const FRAME_SIZE: u32 = 4096;
/// The first MiB: BIOS data, the GDT at `0x800` (ADR 0004), the VGA buffer. Never handed out.
const LOW_MEMORY: u32 = 0x10_0000;

/// A physical address, in bytes, with no alignment guarantee; see [`Frame`] for aligned ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysAddr(pub u32);

/// A 4 KiB-aligned block of physical memory, named by its first address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Frame(u32);

impl Frame {
    /// The Frame starting at `addr`.
    ///
    /// # Errors
    ///
    /// [`FrameError::Unaligned`] if `addr` isn't a multiple of [`FRAME_SIZE`].
    pub fn at(addr: PhysAddr) -> Result<Self, FrameError> {
        if addr.0.is_multiple_of(FRAME_SIZE) {
            Ok(Self(addr.0))
        } else {
            Err(FrameError::Unaligned)
        }
    }

    /// The physical address of the Frame's first byte, always a multiple of [`FRAME_SIZE`].
    pub fn start(self) -> PhysAddr {
        PhysAddr(self.0)
    }

    fn index(self) -> usize {
        (self.0 / FRAME_SIZE) as usize
    }
}

static FRAMES: SpinLock<FrameAllocator<WORDS>> = SpinLock::new(FrameAllocator::new());

/// Hands the usable RAM of `map` to the Physical memory manager, minus the first MiB,
/// the Kernel image and the loader's structures, then switches to the Kernel's own Page
/// Directory, built in Frames from it.
///
/// # Errors
///
/// The message of [`x86::paging::init`] if the Kernel's Page Directory can't be built.
pub fn init(map: &MemoryMap) -> Result<(), &'static str> {
    let image = x86::kernel_image();
    let reserved = [
        0..LOW_MEMORY,
        image.start..image.end,
        map.info.clone(),
        map.buffer.clone(),
    ];
    FRAMES.lock().init(map, reserved);
    x86::paging::init()
}

/// The first free Frame, now used, or `None` when RAM is exhausted.
pub fn alloc_frame() -> Option<Frame> {
    FRAMES.lock().alloc()
}

/// Takes the Frame at `addr` specifically, e.g. for a device or a fixed structure.
///
/// # Errors
///
/// [`FrameError::Unaligned`] if `addr` isn't a multiple of [`FRAME_SIZE`], otherwise as
/// [`FrameAllocator::alloc_at`]: [`FrameError::Reserved`] or [`FrameError::InUse`].
///
/// # Examples
///
/// ```ignore
/// let frame = memory::alloc_frame_at(PhysAddr(0x20_0000))?;
/// memory::free_frame(frame)?;
/// ```
pub fn alloc_frame_at(addr: PhysAddr) -> Result<Frame, FrameError> {
    FRAMES.lock().alloc_at(Frame::at(addr)?)
}

/// Gives `frame` back.
///
/// # Errors
///
/// [`FrameError::Reserved`] for a Frame kept out at init, [`FrameError::NotAllocated`] for
/// one that is already free.
pub fn free_frame(frame: Frame) -> Result<(), FrameError> {
    FRAMES.lock().free(frame)
}

/// The Physical memory manager's current Frame counts.
pub fn stats() -> Stats {
    FRAMES.lock().stats()
}

/// A copy of the Memory map the Physical memory manager was initialised with.
pub fn memory_map() -> MemoryMap {
    FRAMES.lock().map().clone()
}

#[cfg(test)]
mod tests;
