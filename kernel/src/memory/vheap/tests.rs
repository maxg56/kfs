use super::*;
use crate::memory::{FRAME_SIZE, Frame, alloc_frame, free_frame, stats, translate};
use crate::testing::ShouldPanic;
use core::sync::atomic::{AtomicUsize, Ordering};

/// The low byte of the block magic `0xB10C_B10C`, little-endian.
const MAGIC_LOW: u8 = 0x0C;

// These tests assume an empty Virtual heap at the start; each one leaves it empty.
const PAGE: isize = FRAME_SIZE as isize;

/// Maps and unmaps one Page, so a Page Table, if one is needed, is taken once and for all.
fn warm_up() {
    vbrk(PAGE).unwrap();
    vbrk(-PAGE).unwrap();
}

#[test_case]
fn vbrk_maps_any_frame_and_shrinking_gives_it_back() {
    warm_up();
    let before = stats();
    let old = vbrk(2 * PAGE).unwrap();
    assert_eq!(stats().used, before.used + 2);
    assert_ne!(translate(old).unwrap().1 & WRITABLE, 0);
    let end = VirtAddr(old.0 + 2 * FRAME_SIZE);
    assert_eq!(vbrk(0), Ok(end));
    assert_eq!(vbrk(-2 * PAGE), Ok(end));
    assert_eq!(stats(), before);
    assert_eq!(translate(old), None);
}

#[test_case]
fn vbrk_refuses_an_unaligned_increment_and_the_bounds() {
    let before = stats();
    assert_eq!(vbrk(100), Err(HeapError::Unaligned));
    assert_eq!(vbrk(-PAGE), Err(HeapError::Limit)); // below the start
    let past = (VHEAP.end - VHEAP.start) as isize + PAGE;
    assert_eq!(vbrk(past), Err(HeapError::Limit));
    assert_eq!(stats(), before);
    let ptr = vmalloc(16).unwrap();
    assert_eq!(vbrk(-PAGE), Err(HeapError::InUse)); // the block lives in that Page
    vfree(ptr);
}

#[test_case]
fn vmalloc_over_scattered_frames_is_contiguous_and_usable() {
    warm_up();
    let mut held = [Frame(0); 12];
    for frame in &mut held {
        *frame = alloc_frame().unwrap();
    }
    for frame in held.iter().step_by(2) {
        free_frame(*frame).unwrap(); // every other Frame is free again
    }
    let size = 4 * FRAME_SIZE as usize - 16;
    let ptr = vmalloc(size).unwrap();
    let base = ptr.as_ptr() as u32 - 16;
    let frames: [u32; 4] = core::array::from_fn(|i| {
        translate(VirtAddr(base + i as u32 * FRAME_SIZE))
            .unwrap()
            .0
            .0
    });
    assert!(frames.windows(2).all(|w| w[1] != w[0] + FRAME_SIZE));
    // SAFETY: `size` bytes of the block `vmalloc` just returned, owned by this test.
    let bytes = unsafe { core::slice::from_raw_parts_mut(ptr.as_ptr(), size) };
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = i as u8;
    }
    assert!(bytes.iter().enumerate().all(|(i, &b)| b == i as u8));
    vfree(ptr);
    for frame in held.iter().skip(1).step_by(2) {
        free_frame(*frame).unwrap();
    }
}

#[test_case]
fn vmalloc_vsize_and_vfree_split_and_merge_on_the_real_heap() {
    let a = vmalloc(100).unwrap();
    let b = vmalloc(100).unwrap();
    assert_eq!(a.as_ptr() as usize % 16, 0);
    assert_eq!(vsize(a), Some(112));
    assert_eq!(b.as_ptr() as usize, a.as_ptr() as usize + 112 + 16); // split off `a`
    vfree(a);
    assert_eq!(vsize(a), None);
    assert_eq!(vmalloc(100), Some(a)); // first fit again
    vfree(a);
    vfree(b); // merges with the free neighbours, and the heap shrinks
    assert_eq!(
        vmalloc(200).map(|p| p.as_ptr() as usize),
        Some(a.as_ptr() as usize)
    );
    vfree(a);
}

#[test_case]
fn vfree_of_the_last_block_gives_the_pages_back() {
    warm_up();
    let before = stats();
    let ptr = vmalloc(3 * FRAME_SIZE as usize).unwrap();
    assert!(stats().used >= before.used + 3);
    let other = vmalloc(16).unwrap();
    vfree(ptr); // not the last block: its pages stay
    assert!(stats().used >= before.used + 3);
    vfree(other);
    assert_eq!(stats(), before);
}

#[test_case]
fn vmalloc_gives_none_when_the_heap_cannot_grow() {
    assert!(vmalloc(usize::MAX).is_none());
    assert!(vmalloc(VHEAP.end as usize).is_none());
    assert!(vmalloc(16).map(vfree).is_some());
}

#[test_case]
fn vfree_of_a_bad_pointer_or_twice_is_a_kernel_error_and_the_heap_lives_on() {
    let ptr = vmalloc(32).unwrap();
    let keep = vmalloc(32).unwrap(); // so the heap isn't emptied by the frees
    vfree(NonNull::dangling()); // outside the heap
    vfree(NonNull::new((ptr.as_ptr() as usize + 16) as *mut u8).unwrap()); // no header
    vfree(ptr);
    vfree(ptr); // double free
    assert_eq!(vsize(ptr), None);
    assert_eq!(vsize(keep), Some(32));
    vfree(keep);
}

/// The header the panic test breaks, and its first byte before.
static BROKEN: AtomicUsize = AtomicUsize::new(0);

fn use_a_corrupted_header() {
    let ptr = vmalloc(16).unwrap();
    let header = ptr.as_ptr() as usize - 16;
    BROKEN.store(header, Ordering::Relaxed);
    // SAFETY: the header is the 16 bytes before the block, inside the heap, and this test
    // owns the block; the write breaks its magic on purpose.
    unsafe { (header as *mut u8).write_volatile(0) };
    vmalloc(16);
}

/// Mends the header and the lock the panic left behind, so the next tests find a sound heap.
fn mend() {
    let header = BROKEN.load(Ordering::Relaxed);
    // SAFETY: the same byte, still in the heap; the panicked allocation never runs again, so
    // nothing uses its guard.
    unsafe {
        (header as *mut u8).write_volatile(MAGIC_LOW);
        HEAP.force_unlock();
    }
    vfree(NonNull::new((header + 16) as *mut u8).unwrap());
}

#[test_case]
static A_CORRUPTED_VHEAP_HEADER_IS_A_KERNEL_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::memory::vheap::a_corrupted_vheap_header_is_a_kernel_panic",
    test: use_a_corrupted_header,
    check: mend,
};

#[test_case]
fn vmalloc_and_vfree_leave_alone_the_pages_a_vbrk_caller_holds() {
    warm_up();
    let ptr = vmalloc(16).unwrap();
    let mine = vbrk(PAGE).unwrap();
    assert_eq!(vmalloc(FRAME_SIZE as usize), None); // growing would take the caller's Page
    vfree(ptr); // the free tail can't go back: it isn't at the end
    assert!(translate(mine).is_some());
    let again = vmalloc(16).unwrap();
    assert!((again.as_ptr() as u32) < mine.0);
    vfree(again);
    assert_eq!(vbrk(-PAGE), Ok(VirtAddr(mine.0 + FRAME_SIZE)));
    vfree(vmalloc(16).unwrap()); // the end is the heap's again: the trim empties it
    assert_eq!(vbrk(0), Ok(VirtAddr(VHEAP.start)));
}
