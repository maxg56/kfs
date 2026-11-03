//! The Physical memory manager's bitmap: one bit per Frame, 1 = used, first fit.

use core::ops::Range;

use super::{FRAME_SIZE, Frame};
use crate::multiboot::MemoryMap;

mod init;

/// Bitmap words for every Frame of 4 GiB: 2^20 bits, 128 KiB of .bss.
pub const WORDS: usize = (1 << 20) / 32;

/// Why a Frame request was refused.
///
/// Returned by [`FrameAllocator::alloc_at`] and [`FrameAllocator::free`], and by
/// [`crate::memory::Frame::at`] for `Unaligned`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameError {
    /// The address isn't a multiple of [`FRAME_SIZE`].
    Unaligned,
    /// The Frame is one the manager never hands out: the first MiB, the Kernel image, the
    /// loader's structures, a non-usable region, or beyond the bitmap.
    Reserved,
    /// [`FrameAllocator::alloc_at`] was asked for a Frame that is already used.
    InUse,
    /// [`FrameAllocator::free`] was asked to free a Frame that is already free.
    NotAllocated,
}

/// Frame counts of the Physical memory manager, in Frames, not bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Frames the manager can hand out: those usable and unreserved when it was initialised.
    pub total: u32,
    /// Frames of `total` handed out and not yet freed.
    pub used: u32,
    /// Frames of `total` still free; `used + free == total`.
    pub free: u32,
}

/// The bitmap behind the Physical memory manager: `W` words of 32 Frames each.
///
/// Sized by `W` so tests can use a small one; the Kernel's own uses [`WORDS`].
///
/// # Examples
///
/// ```ignore
/// let mut frames = FrameAllocator::<4>::new();
/// frames.init(&map, reserved);
/// let frame = frames.alloc().unwrap();
/// frames.free(frame).unwrap();
/// ```
pub struct FrameAllocator<const W: usize> {
    bits: [u32; W],
    map: MemoryMap,
    reserved: [Range<u32>; 4],
    total: u32,
    free: u32,
    /// Every word before this one is full.
    hint: usize,
}

impl<const W: usize> FrameAllocator<W> {
    /// An allocator with nothing to hand out until [`init`](Self::init); all zeroes, so
    /// its static stays in .bss.
    pub const fn new() -> Self {
        Self {
            bits: [0; W],
            map: MemoryMap::EMPTY,
            reserved: [0..0, 0..0, 0..0, 0..0],
            total: 0,
            free: 0,
            hint: 0,
        }
    }

    /// Takes the first free Frame, or returns `None` when none is left.
    pub fn alloc(&mut self) -> Option<Frame> {
        let word = (self.hint..W).find(|&w| self.bits[w] != !0)?;
        self.hint = word;
        let i = word * 32 + self.bits[word].trailing_ones() as usize;
        self.take(i);
        Some(Frame(i as u32 * FRAME_SIZE))
    }

    /// Takes the Frame `frame` specifically and returns it.
    ///
    /// # Errors
    ///
    /// [`FrameError::Reserved`] if the manager never hands `frame` out, and
    /// [`FrameError::InUse`] if it is already used.
    pub fn alloc_at(&mut self, frame: Frame) -> Result<Frame, FrameError> {
        let i = self.check(frame)?;
        if self.used(i) {
            return Err(FrameError::InUse);
        }
        self.take(i);
        Ok(frame)
    }

    /// Gives `frame` back to the manager.
    ///
    /// # Errors
    ///
    /// [`FrameError::Reserved`] if the manager never hands `frame` out, and
    /// [`FrameError::NotAllocated`] if it is already free.
    pub fn free(&mut self, frame: Frame) -> Result<(), FrameError> {
        let i = self.check(frame)?;
        if !self.used(i) {
            return Err(FrameError::NotAllocated);
        }
        self.bits[i / 32] &= !(1 << (i % 32));
        self.free += 1;
        self.hint = self.hint.min(i / 32);
        Ok(())
    }

    /// Whether `frame` was handed out (and is not reserved).
    pub fn allocated(&self, frame: Frame) -> bool {
        self.check(frame).is_ok_and(|i| self.used(i))
    }

    /// Whether `frame` can be handed out: not used, and not one the manager keeps out.
    pub fn is_free(&self, frame: Frame) -> bool {
        self.check(frame).is_ok_and(|i| !self.used(i))
    }

    /// The current [`Stats`]: `total` is fixed by `init`, `used` and `free` follow every
    /// allocation.
    pub fn stats(&self) -> Stats {
        Stats {
            total: self.total,
            used: self.total - self.free,
            free: self.free,
        }
    }

    /// The Memory map this allocator was initialised with.
    pub fn map(&self) -> &MemoryMap {
        &self.map
    }

    /// `frame`'s index, unless the manager never hands it out.
    fn check(&self, frame: Frame) -> Result<usize, FrameError> {
        let i = frame.index();
        if i >= W * 32 || self.reserved(i) {
            return Err(FrameError::Reserved);
        }
        Ok(i)
    }

    fn used(&self, i: usize) -> bool {
        self.bits[i / 32] & 1 << (i % 32) != 0
    }

    fn take(&mut self, i: usize) {
        self.bits[i / 32] |= 1 << (i % 32);
        self.free -= 1;
    }

    /// Whether Frame `i` is outside every usable region, or touches a reserved one.
    fn reserved(&self, i: usize) -> bool {
        let start = i as u64 * u64::from(FRAME_SIZE);
        let end = start + u64::from(FRAME_SIZE);
        let touches = |s: u64, e: u64| s < end && start < e;
        let regions = self.map.regions();
        !regions
            .iter()
            .any(|r| r.usable() && r.start <= start && end <= r.end)
            || regions
                .iter()
                .any(|r| !r.usable() && touches(r.start, r.end))
            || self
                .reserved
                .iter()
                .any(|r| touches(r.start.into(), r.end.into()))
    }
}

#[cfg(test)]
mod tests;
