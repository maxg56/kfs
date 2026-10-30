//! The page API: Pages mapped onto Frames, in Kernel space or User space.

use super::{FRAME_SIZE, FRAMES, Frame, PhysAddr, alloc_frame, free_frame};
use crate::arch::x86::paging;
pub use crate::arch::x86::paging::{MapError, USER, WRITABLE};

/// A virtual address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VirtAddr(pub u32);

/// A 4 KiB-aligned block of virtual addresses, named by its first address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Page(u32);

impl Page {
    /// The Page starting at `addr`; refuses an address that isn't 4 KiB-aligned.
    pub fn at(addr: VirtAddr) -> Result<Self, MapError> {
        if addr.0.is_multiple_of(FRAME_SIZE) {
            Ok(Self(addr.0))
        } else {
            Err(MapError::Unaligned)
        }
    }

    /// The first virtual address of the Page.
    pub fn start(self) -> VirtAddr {
        VirtAddr(self.0)
    }
}

/// Maps `page` onto `frame` with `flags`; a new Page Table comes from the Physical memory
/// manager. Refuses a Frame the manager didn't hand out (so never one of the Kernel image
/// or the first MiB), a mapped Page, flags that don't match its space, and the ranges fixed
/// at boot (the first MiB, the guard, the Kernel image, the recursive range).
pub fn map(page: Page, frame: Frame, flags: u32) -> Result<(), MapError> {
    if !FRAMES.lock().allocated(frame) {
        return Err(MapError::Reserved);
    }
    paging::map(page.0, frame.0, flags, || alloc_frame().map(|f| f.0))
}

/// Unmaps `page` and returns its Frame, still allocated: the caller decides what to do with it.
pub fn unmap(page: Page) -> Result<Frame, MapError> {
    paging::unmap(page.0).map(Frame)
}

/// The physical address `addr` maps to and its entry's flags ("get a page").
pub fn translate(addr: VirtAddr) -> Option<(PhysAddr, u32)> {
    paging::translate(addr.0).map(|(phys, flags)| (PhysAddr(phys), flags))
}

/// Creates a Page: a free Frame mapped at `page`.
pub fn alloc_page(page: Page, flags: u32) -> Result<Frame, MapError> {
    let frame = alloc_frame().ok_or(MapError::NoMemory)?;
    map(page, frame, flags).inspect_err(|_| {
        let _ = free_frame(frame);
    })?;
    Ok(frame)
}

/// Unmaps `page` and frees its Frame.
pub fn free_page(page: Page) -> Result<(), MapError> {
    let frame = unmap(page)?;
    match free_frame(frame) {
        Ok(()) => Ok(()),
        // A mapped Frame the manager holds free: the tables and the bitmap disagree.
        Err(error) => panic!("page {:#x} mapped {:#x}: {error:?}", page.0, frame.0),
    }
}

#[cfg(test)]
mod tests;
