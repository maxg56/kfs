//! The Physical memory manager's bitmap: one bit per Frame, 1 = used, first fit.

use core::ops::Range;

use super::{FRAME_SIZE, Frame};
use crate::multiboot::MemoryMap;

/// Bitmap words for every Frame of 4 GiB: 2^20 bits, 128 KiB of .bss.
pub const WORDS: usize = (1 << 20) / 32;

/// Why a Frame request was refused; none of these is fatal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameError {
    Unaligned,
    /// Not usable RAM, or kept for the Kernel and the loader.
    Reserved,
    InUse,
    /// Freed while already free.
    NotAllocated,
}

/// Frames of usable RAM handed to the manager at init, and how they are split now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub total: u32,
    pub used: u32,
    pub free: u32,
}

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

    /// Frees every Frame wholly inside a usable region of `map`, then takes back each
    /// one that another region or a `reserved` range touches.
    pub fn init(&mut self, map: &MemoryMap, reserved: [Range<u32>; 4]) {
        self.bits.fill(!0);
        self.map = map.clone();
        (self.free, self.hint) = (0, 0);
        let size = u64::from(FRAME_SIZE);
        let frames = |start: u64, end: u64| start as usize..(end as usize).min(W * 32);
        for r in map.regions().iter().filter(|r| r.usable()) {
            for i in frames(r.start.div_ceil(size), r.end / size) {
                if self.used(i) {
                    self.bits[i / 32] &= !(1 << (i % 32));
                    self.free += 1;
                }
            }
        }
        let others = map
            .regions()
            .iter()
            .filter(|r| !r.usable())
            .map(|r| (r.start, r.end));
        let fixed = reserved.iter().map(|r| (r.start.into(), r.end.into()));
        for (start, end) in others.chain(fixed) {
            for i in frames(start / size, end.div_ceil(size)) {
                if !self.used(i) {
                    self.take(i);
                }
            }
        }
        self.reserved = reserved;
        self.total = self.free;
    }

    pub fn alloc(&mut self) -> Option<Frame> {
        let word = (self.hint..W).find(|&w| self.bits[w] != !0)?;
        self.hint = word;
        let i = word * 32 + self.bits[word].trailing_ones() as usize;
        self.take(i);
        Some(Frame(i as u32 * FRAME_SIZE))
    }

    pub fn alloc_at(&mut self, frame: Frame) -> Result<Frame, FrameError> {
        let i = self.check(frame)?;
        if self.used(i) {
            return Err(FrameError::InUse);
        }
        self.take(i);
        Ok(frame)
    }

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

    pub fn stats(&self) -> Stats {
        Stats {
            total: self.total,
            used: self.total - self.free,
            free: self.free,
        }
    }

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
