// Paging and the Kernel heaps (KFS-3) are the callers outside the tests.
#![cfg_attr(not(test), allow(dead_code))]

mod frames;

use frames::{FrameAllocator, WORDS};
pub use frames::{FrameError, Stats};

use crate::arch::x86;
use crate::multiboot::MemoryMap;
use crate::sync::SpinLock;

pub const FRAME_SIZE: u32 = 4096;
/// The first MiB: BIOS data, the GDT at `0x800` (ADR 0004), the VGA buffer. Never handed out.
const LOW_MEMORY: u32 = 0x10_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysAddr(pub u32);

/// A 4 KiB-aligned block of physical memory, named by its first address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Frame(u32);

impl Frame {
    /// The Frame starting at `addr`; refuses an address that isn't 4 KiB-aligned.
    pub fn at(addr: PhysAddr) -> Result<Self, FrameError> {
        if addr.0.is_multiple_of(FRAME_SIZE) {
            Ok(Self(addr.0))
        } else {
            Err(FrameError::Unaligned)
        }
    }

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

pub fn alloc_frame_at(addr: PhysAddr) -> Result<Frame, FrameError> {
    FRAMES.lock().alloc_at(Frame::at(addr)?)
}

/// Gives `frame` back; refuses a reserved or already free Frame.
pub fn free_frame(frame: Frame) -> Result<(), FrameError> {
    FRAMES.lock().free(frame)
}

pub fn stats() -> Stats {
    FRAMES.lock().stats()
}

pub fn map() -> MemoryMap {
    FRAMES.lock().map().clone()
}

#[cfg(test)]
mod tests;
