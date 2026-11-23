use super::brk::{BRK, HEAP_LIMIT};
use super::*;
use crate::arch::x86::KERNEL_VMA;
use crate::memory::{
    FRAME_SIZE, FrameError, PhysAddr, WRITABLE, alloc_frame_at, free_frame, stats, translate,
};

#[test_case]
fn kbrk_grows_by_the_next_frames_and_shrinking_gives_them_back() {
    kbrk(FRAME_SIZE as isize).unwrap(); // takes the Page Table, if any, once
    kbrk(-(FRAME_SIZE as isize)).unwrap();
    let before = stats();
    let old = kbrk(2 * FRAME_SIZE as isize).unwrap();
    assert_eq!(stats().used, before.used + 2);
    let (first, flags) = translate(old).unwrap();
    assert_eq!(first.0, old.0 - KERNEL_VMA); // virt = phys + 0xC0000000
    assert_ne!(flags & WRITABLE, 0);
    let end = VirtAddr(old.0 + 2 * FRAME_SIZE);
    assert_eq!(kbrk(0), Ok(end));
    assert_eq!(kbrk(-2 * FRAME_SIZE as isize), Ok(end));
    assert_eq!(stats(), before);
    assert_eq!(translate(old), None);
}

#[test_case]
fn kbrk_refuses_an_unaligned_increment_and_the_bounds() {
    let before = stats();
    assert_eq!(kbrk(100), Err(HeapError::Unaligned));
    assert_eq!(kbrk(isize::MAX & !0xFFF), Err(HeapError::Limit));
    assert_eq!(kbrk(isize::MIN), Err(HeapError::Limit)); // below the heap's start
    let end = kbrk(0).unwrap().0;
    let to_limit = (HEAP_LIMIT - end) as isize;
    assert_eq!(kbrk(to_limit + FRAME_SIZE as isize), Err(HeapError::Limit));
    assert_eq!(stats(), before);
}

#[test_case]
fn kbrk_fails_without_a_change_when_the_next_frame_is_taken() {
    let end = kbrk(0).unwrap().0;
    let taken = alloc_frame_at(PhysAddr(end + FRAME_SIZE - KERNEL_VMA)).unwrap();
    let before = stats();
    // The first Page is free to take, the second isn't: nothing stays mapped.
    assert_eq!(
        kbrk(2 * FRAME_SIZE as isize),
        Err(HeapError::Frame(FrameError::InUse))
    );
    assert_eq!(stats(), before);
    assert_eq!(kbrk(0), Ok(VirtAddr(end)));
    free_frame(taken).unwrap();
}

#[test_case]
fn kmalloc_ksize_and_kfree_work_on_the_real_heap() {
    let ptr = kmalloc(100).unwrap();
    assert_eq!(ptr.as_ptr() as usize % 16, 0);
    assert_eq!(ksize(ptr), Some(112));
    kfree(ptr);
    assert_eq!(ksize(ptr), None);
    assert_eq!(kmalloc(100), Some(ptr)); // the freed block is first fit again
    kfree(ptr);
}

#[test_case]
fn kmalloc_beyond_the_heap_forces_a_kbrk_and_stays_physically_contiguous() {
    let end = kbrk(0).unwrap().0;
    // One Page more than the whole heap, whatever other tests made it grow to.
    let pages = BRK.lock().len() / FRAME_SIZE as usize + 1;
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
fn kmalloc_gives_none_when_the_heap_cannot_grow() {
    assert!(kmalloc(usize::MAX).is_none());
    assert!(kmalloc(HEAP_LIMIT as usize).is_none());
    assert!(kmalloc(16).is_some());
}

#[test_case]
fn kfree_of_a_bad_pointer_or_twice_is_a_kernel_error_and_the_heap_lives_on() {
    let ptr = kmalloc(32).unwrap();
    kfree(NonNull::dangling()); // outside the heap
    kfree(NonNull::new((ptr.as_ptr() as usize + 16) as *mut u8).unwrap()); // no header
    kfree(ptr);
    kfree(ptr); // double free
    let again = kmalloc(32).unwrap();
    assert_eq!(ksize(again), Some(32));
    kfree(again);
}

#[test_case]
fn kmalloc_refuses_sizes_that_overflow_the_page_rounding() {
    assert!(kmalloc(usize::MAX - 31).is_none());
    assert!(kmalloc(isize::MAX as usize).is_none());
    assert!(kmalloc(16).is_some());
}

#[test_case]
fn kbrk_refuses_to_shrink_into_the_blocks_in_use() {
    let ptr = kmalloc(100).unwrap();
    let end = kbrk(0).unwrap();
    assert_eq!(kbrk(-(FRAME_SIZE as isize)), Err(HeapError::InUse));
    assert_eq!(kbrk(0), Ok(end));
    assert!(translate(VirtAddr(ptr.as_ptr() as u32)).is_some());
    kfree(ptr);
    assert!(kmalloc(100).is_some()); // the heap still works
}

#[test_case]
fn kmalloc_leaves_alone_the_pages_a_kbrk_caller_holds() {
    let mine = kbrk(FRAME_SIZE as isize).unwrap();
    // More than the heap holds, so `kmalloc` would have to grow past the caller's Page.
    let pages = BRK.lock().len() / FRAME_SIZE as usize + 1;
    assert_eq!(kmalloc(pages * FRAME_SIZE as usize), None);
    assert_eq!(kmalloc(HEAP_LIMIT as usize), None); // a failed grow keeps the heap as it was
    let blocks = kblocks(&mut []);
    let ptr = kmalloc(16).unwrap(); // the heap walks fine
    kfree(ptr);
    assert_eq!(kblocks(&mut []), blocks);
    assert!(translate(mine).is_some());
    assert_eq!(
        kbrk(-(FRAME_SIZE as isize)),
        Ok(VirtAddr(mine.0 + FRAME_SIZE))
    );
    let ptr = kmalloc(pages * FRAME_SIZE as usize).unwrap(); // the end is the heap's again
    kfree(ptr);
}
