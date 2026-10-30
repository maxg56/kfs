use super::*;
use crate::memory::PhysAddr;
use crate::multiboot::{MemoryMap, Region};

/// 64 Frames: usable from 0x1800 (Frame 2) to 0x30000, Frame 8 under a reserved region,
/// Frames 0-1 kept by a fixed range, and a usable region past the bitmap.
fn allocator() -> FrameAllocator<2> {
    let region = |start, end, kind| Region { start, end, kind };
    let map = MemoryMap::of(&[
        region(0x1800, 0x3_0000, 1),
        region(0x8800, 0x8900, 2),
        region(0x10_0000, 0x20_0000, 1),
    ]);
    let mut frames = FrameAllocator::new();
    frames.init(&map, [0..0x2000, 0..0, 0..0, 0..0]);
    frames
}

fn frame(addr: u32) -> Frame {
    Frame::at(PhysAddr(addr)).unwrap()
}

#[test_case]
fn init_frees_only_whole_usable_unreserved_frames() {
    let frames = allocator();
    // Frames 2-47 minus Frame 8.
    let stats = Stats {
        total: 45,
        used: 0,
        free: 45,
    };
    assert_eq!(frames.stats(), stats);
    for addr in [0, 0x1000, 0x8000, 0x3_0000, 0x10_0000] {
        assert_eq!(
            frames.check(frame(addr)),
            Err(FrameError::Reserved),
            "{addr:#x}"
        );
    }
}

#[test_case]
fn alloc_is_first_fit_and_free_gives_frames_back() {
    let mut frames = allocator();
    assert_eq!(frames.alloc(), Some(frame(0x2000)));
    assert_eq!(frames.alloc(), Some(frame(0x3000)));
    assert_eq!(frames.free(frame(0x2000)), Ok(()));
    assert_eq!(frames.free(frame(0x2000)), Err(FrameError::NotAllocated));
    assert_eq!(frames.free(frame(0x8000)), Err(FrameError::Reserved));
    assert_eq!(frames.alloc(), Some(frame(0x2000)));
    assert_eq!(frames.stats().used, 2);
}

#[test_case]
fn alloc_at_takes_a_free_frame_once() {
    let mut frames = allocator();
    assert_eq!(frames.alloc_at(frame(0x5000)), Ok(frame(0x5000)));
    assert_eq!(frames.alloc_at(frame(0x5000)), Err(FrameError::InUse));
    assert_eq!(frames.alloc_at(frame(0x1000)), Err(FrameError::Reserved));
    assert_eq!(Frame::at(PhysAddr(0x5004)), Err(FrameError::Unaligned));
}

#[test_case]
fn exhaustion_gives_none_and_skips_reserved_frames() {
    let mut frames = allocator();
    let mut count = 0;
    while let Some(f) = frames.alloc() {
        assert!(frames.check(f).is_ok() && f != frame(0x8000));
        count += 1;
    }
    assert_eq!(count, 45);
    assert_eq!(
        frames.stats(),
        Stats {
            total: 45,
            used: 45,
            free: 0
        }
    );
    frames.free(frame(0x2_F000)).unwrap();
    assert_eq!(frames.alloc(), Some(frame(0x2_F000)));
}
