//! What only the Kernel heap does: its Pages sit on the Frames at their physical address.
//! What both heaps share is tested in `memory/heap/tests.rs`.

use super::*;
use crate::memory::heap::Inspect;
use crate::memory::{FrameError, translate};

const PAGE: isize = FRAME_SIZE as isize;

#[test_case]
fn kbrk_grows_onto_the_frames_at_the_physical_address() {
    kbrk(PAGE).unwrap(); // takes the Page Table, if any, once
    kbrk(-PAGE).unwrap();
    let old = kbrk(2 * PAGE).unwrap();
    for i in 0..2 {
        let page = VirtAddr(old.0 + i * FRAME_SIZE);
        assert_eq!(translate(page).unwrap().0.0, page.0 - KERNEL_VMA); // phys + 0xC0000000
    }
    assert_eq!(kbrk(-2 * PAGE), Ok(VirtAddr(old.0 + 2 * FRAME_SIZE)));
}

#[test_case]
fn kbrk_fails_without_a_change_when_the_next_frame_is_taken() {
    let end = kbrk(0).unwrap().0;
    let taken = alloc_frame_at(PhysAddr(end + FRAME_SIZE - KERNEL_VMA)).unwrap();
    let before = crate::memory::stats();
    // The first Page is free to take, the second isn't: nothing stays mapped.
    assert_eq!(kbrk(2 * PAGE), Err(HeapError::Frame(FrameError::InUse)));
    assert_eq!(crate::memory::stats(), before);
    assert_eq!(KERNEL_HEAP.end(), Some(VirtAddr(end)));
    free_frame(taken).unwrap();
}

#[test_case]
fn kmalloc_beyond_the_heap_grows_it_and_stays_physically_contiguous() {
    let end = kbrk(0).unwrap().0;
    // One Page more than the whole heap, whatever other tests made it grow to.
    let pages = KERNEL_HEAP.span() / FRAME_SIZE as usize + 1;
    let ptr = kmalloc(pages * FRAME_SIZE as usize).unwrap();
    assert!(kbrk(0).unwrap().0 > end);
    assert!(ksize(ptr) >= Some(pages * FRAME_SIZE as usize));
    let base = ptr.as_ptr() as u32;
    let (phys, _) = translate(VirtAddr(base)).unwrap();
    for i in 0..pages as u32 {
        let (page, _) = translate(VirtAddr(base + i * FRAME_SIZE)).unwrap();
        assert_eq!(page.0, phys.0 + i * FRAME_SIZE);
    }
    kfree(ptr);
}

#[test_case]
fn kfree_of_a_bad_pointer_is_a_kernel_error_and_the_heap_lives_on() {
    let ptr = kmalloc(32).unwrap();
    kfree(NonNull::dangling()); // outside the heap
    kfree(ptr);
    kfree(ptr); // double free
    let again = kmalloc(32).unwrap();
    assert_eq!(ksize(again), Some(32));
    kfree(again);
}
