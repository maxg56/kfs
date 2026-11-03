//! Filling the bitmap from the Multiboot memory map.

use core::ops::Range;

use super::FrameAllocator;
use crate::memory::FRAME_SIZE;
use crate::multiboot::MemoryMap;

impl<const W: usize> FrameAllocator<W> {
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
}
