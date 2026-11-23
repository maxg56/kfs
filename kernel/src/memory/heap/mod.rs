//! A Heap: a region of Kernel space whose end moves Page by Page and whose bytes are carved
//! into blocks. The Kernel heap and the Virtual heap are its two instances; their
//! [`Backing`] is all that sets them apart.

mod pages;

use core::ptr::NonNull;

use super::blocks::{Block, Blocks, FreeError};
use super::{FrameError, MapError, Page, VirtAddr};
use crate::kernel_error;
use crate::sync::SpinLock;
use pages::Pages;

/// Why a `brk` refused to move the end of a Heap; none of these is fatal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeapError {
    /// The increment isn't a multiple of [`FRAME_SIZE`](super::FRAME_SIZE).
    Unaligned,
    /// The end would leave the Heap's start up to its [`Backing::LIMIT`].
    Limit,
    /// The end would cut into the blocks.
    InUse,
    /// The Frame a Page needs can't be had (e.g. it is already used).
    Frame(FrameError),
    /// The Page can't be mapped, or RAM is exhausted.
    Map(MapError),
}

/// What sets one Heap apart from the other: where it may grow, and how it puts a Frame
/// behind each new Page.
pub trait Backing {
    /// The end never goes past this address.
    const LIMIT: u32;
    /// Whether a free gives the whole free Pages at the end back to the Physical memory
    /// manager.
    const TRIM: bool;

    /// Where the Heap starts; called once, the first time its end moves.
    fn start() -> u32;

    /// Maps `page` writable onto a Frame of its choosing.
    ///
    /// # Errors
    ///
    /// A [`HeapError`] if it can't; nothing stays taken then.
    fn back(page: Page) -> Result<(), HeapError>;
}

/// A Heap's blocks and end, behind one lock, so no caller has two locks to order.
pub struct Heap<B> {
    /// Reached from the tests only to release a lock a panicked test left held.
    pub(in crate::memory) blocks: SpinLock<Blocks<Pages<B>>>,
}

impl<B: Backing> Heap<B> {
    /// A Heap whose end hasn't moved yet.
    pub const fn new() -> Self {
        Self {
            blocks: SpinLock::new(Blocks::new(Pages::new())),
        }
    }

    /// Moves the end by `increment` bytes (a multiple of 4 KiB), placing the start first if
    /// the end never moved, and returns the old end. Growing backs each new Page; shrinking
    /// unmaps and frees, but never the Pages the blocks use. While the caller holds Pages
    /// grown this way, the blocks can't grow and a free gives nothing back (ADR 0013).
    ///
    /// # Errors
    ///
    /// A [`HeapError`], with the end unchanged.
    pub fn brk(&self, increment: isize) -> Result<VirtAddr, HeapError> {
        self.blocks.lock().region_mut().brk(increment)
    }

    /// A block of at least `size` bytes, 16-aligned, or `None` when the Heap can't grow
    /// enough.
    pub fn alloc(&self, size: usize) -> Option<NonNull<u8>> {
        self.blocks.lock().alloc(size)
    }

    /// Frees the block `ptr` points to, then, if the Backing trims, gives back the whole
    /// free Pages at the end. The lock is released on return, so the caller may report an
    /// error.
    ///
    /// # Errors
    ///
    /// A [`FreeError`] for a pointer that isn't a used block's; nothing changes then.
    pub fn free(&self, ptr: NonNull<u8>) -> Result<(), FreeError> {
        let mut blocks = self.blocks.lock();
        blocks.free(ptr)?;
        if B::TRIM {
            blocks.trim();
        }
        Ok(())
    }

    /// The usable size of the used block `ptr` points to, or `None` if it isn't one.
    pub fn size(&self, ptr: NonNull<u8>) -> Option<usize> {
        self.blocks.lock().size(ptr)
    }

    /// How many bytes the blocks span.
    #[cfg(test)]
    pub(in crate::memory) fn span(&self) -> usize {
        self.blocks.lock().region().used()
    }
}

impl<B: Backing> Default for Heap<B> {
    fn default() -> Self {
        Self::new()
    }
}

/// What the Shell reads of a Heap, whatever its Backing.
pub trait Inspect {
    /// Copies the first blocks, in address order, into `out` and returns how many there are
    /// in all.
    fn blocks(&self, out: &mut [Block]) -> usize;

    /// The end of the Heap, or `None` if it never moved; looking doesn't place it.
    fn end(&self) -> Option<VirtAddr>;
}

impl<B: Backing> Inspect for Heap<B> {
    fn blocks(&self, out: &mut [Block]) -> usize {
        self.blocks.lock().list(out)
    }

    fn end(&self) -> Option<VirtAddr> {
        self.blocks.lock().region().end()
    }
}

/// Reports a refused free of `ptr` by `name` as a Kernel error, then carries on.
pub fn report_free(name: &str, ptr: NonNull<u8>, freed: Result<(), FreeError>) {
    if let Err(error) = freed {
        kernel_error!("{name}({ptr:p}): {error:?}");
    }
}

#[cfg(test)]
mod tests;
