//! Each test runs once per Backing: on the Kernel heap, then on the Virtual heap. Neither
//! heap is assumed empty, and each test leaves the end where it found it.

use super::*;
use crate::memory::kheap::{Contiguous, KERNEL_HEAP};
use crate::memory::vheap::{AnyFrame, VIRTUAL_HEAP};
use crate::memory::{FRAME_SIZE, WRITABLE, stats, translate};

const PAGE: isize = FRAME_SIZE as isize;

fn brk_maps_and_unmaps<B: Backing>(heap: &Heap<B>) {
    heap.brk(PAGE).unwrap(); // takes the Page Table, if any, once
    heap.brk(-PAGE).unwrap();
    let before = stats();
    let old = heap.brk(2 * PAGE).unwrap();
    assert_eq!(stats().used, before.used + 2);
    assert_ne!(translate(old).unwrap().1 & WRITABLE, 0);
    let end = VirtAddr(old.0 + 2 * FRAME_SIZE);
    assert_eq!(heap.end(), Some(end));
    assert_eq!(heap.brk(-2 * PAGE), Ok(end));
    assert_eq!(stats(), before);
    assert_eq!(translate(old), None);
}

#[test_case]
fn brk_maps_new_pages_and_shrinking_gives_them_back() {
    brk_maps_and_unmaps(&KERNEL_HEAP);
    brk_maps_and_unmaps(&VIRTUAL_HEAP);
}

fn brk_refuses<B: Backing>(heap: &Heap<B>) {
    let before = stats();
    assert_eq!(heap.brk(100), Err(HeapError::Unaligned));
    assert_eq!(heap.brk(isize::MIN), Err(HeapError::Limit)); // below the start
    let end = heap.brk(0).unwrap().0;
    let past = (B::LIMIT - end) as isize + PAGE;
    assert_eq!(heap.brk(past), Err(HeapError::Limit));
    assert_eq!(heap.brk(isize::MAX & !0xFFF), Err(HeapError::Limit));
    assert_eq!(stats(), before);
    let ptr = heap.alloc(16).unwrap();
    assert_eq!(heap.brk(-PAGE), Err(HeapError::InUse)); // the blocks reach the end
    assert!(translate(VirtAddr(ptr.as_ptr() as u32)).is_some());
    assert_eq!(heap.free(ptr), Ok(()));
}

#[test_case]
fn brk_refuses_an_unaligned_increment_the_bounds_and_the_blocks() {
    brk_refuses(&KERNEL_HEAP);
    brk_refuses(&VIRTUAL_HEAP);
}

fn alloc_size_and_free<B: Backing>(heap: &Heap<B>) {
    let ptr = heap.alloc(100).unwrap();
    assert_eq!(ptr.as_ptr() as usize % 16, 0);
    assert_eq!(heap.size(ptr), Some(112));
    assert_eq!(heap.free(ptr), Ok(()));
    assert_eq!(heap.size(ptr), None);
    assert_eq!(heap.alloc(100), Some(ptr)); // first fit again
    assert_eq!(heap.free(ptr), Ok(()));
}

#[test_case]
fn alloc_size_and_free_work_on_both_heaps() {
    alloc_size_and_free(&KERNEL_HEAP);
    alloc_size_and_free(&VIRTUAL_HEAP);
}

fn refused_frees<B: Backing>(heap: &Heap<B>) {
    let ptr = heap.alloc(32).unwrap();
    let keep = heap.alloc(32).unwrap(); // so the frees don't empty the heap
    assert_eq!(heap.free(NonNull::dangling()), Err(FreeError::Outside));
    let inside = NonNull::new((ptr.as_ptr() as usize + 16) as *mut u8).unwrap();
    assert!(heap.free(inside).is_err()); // no header before it
    assert_eq!(heap.free(ptr), Ok(()));
    assert_eq!(heap.free(ptr), Err(FreeError::DoubleFree));
    assert_eq!(heap.size(keep), Some(32));
    assert_eq!(heap.free(keep), Ok(()));
}

#[test_case]
fn a_refused_free_changes_nothing_and_the_heap_lives_on() {
    refused_frees(&KERNEL_HEAP);
    refused_frees(&VIRTUAL_HEAP);
}

fn alloc_refuses<B: Backing>(heap: &Heap<B>) {
    for size in [
        usize::MAX,
        usize::MAX - 31,
        isize::MAX as usize,
        B::LIMIT as usize,
    ] {
        assert_eq!(heap.alloc(size), None, "{size:#x}");
    }
    let ptr = heap.alloc(16).unwrap();
    assert_eq!(heap.free(ptr), Ok(()));
}

#[test_case]
fn alloc_gives_none_when_the_heap_cannot_grow() {
    alloc_refuses(&KERNEL_HEAP);
    alloc_refuses(&VIRTUAL_HEAP);
}

fn brk_pages_stay_the_callers<B: Backing>(heap: &Heap<B>) {
    let ptr = heap.alloc(16).unwrap(); // the blocks reach the end
    let mine = heap.brk(PAGE).unwrap();
    let more = heap.span() + FRAME_SIZE as usize; // more than any free block holds
    assert_eq!(heap.alloc(more), None); // growing would take the caller's Page
    assert_eq!(heap.alloc(B::LIMIT as usize), None);
    let count = heap.blocks(&mut []);
    let other = heap.alloc(16).unwrap(); // the walk still finds sound headers
    assert_eq!(heap.free(other), Ok(()));
    assert_eq!(heap.blocks(&mut []), count);
    assert_eq!(heap.free(ptr), Ok(())); // nothing trimmed: the end isn't the heap's
    assert!(translate(mine).is_some());
    assert_eq!(heap.brk(-PAGE), Ok(VirtAddr(mine.0 + FRAME_SIZE)));
    let big = heap.alloc(more).unwrap(); // the end is the heap's again
    assert_eq!(heap.free(big), Ok(()));
}

#[test_case]
fn the_heap_leaves_alone_the_pages_a_brk_caller_holds() {
    brk_pages_stay_the_callers(&KERNEL_HEAP);
    brk_pages_stay_the_callers(&VIRTUAL_HEAP);
}

fn free_trims<B: Backing>(heap: &Heap<B>) {
    let before = stats();
    let ptr = heap.alloc(heap.span() + FRAME_SIZE as usize).unwrap(); // moves the end
    let grown = heap.end();
    assert_eq!(heap.free(ptr), Ok(()));
    assert_eq!(heap.end() < grown, B::TRIM);
    assert_eq!(stats() == before, B::TRIM); // the trimmed Pages' Frames went back
}

#[test_case]
fn free_gives_the_free_pages_at_the_end_back_only_if_the_backing_trims() {
    free_trims(&KERNEL_HEAP);
    free_trims(&VIRTUAL_HEAP);
}

static FRESH_KERNEL: Heap<Contiguous> = Heap::new();
static FRESH_VIRTUAL: Heap<AnyFrame> = Heap::new();

fn fresh<B: Backing>(heap: &Heap<B>) {
    assert_eq!(heap.brk(100), Err(HeapError::Unaligned));
    assert_eq!(heap.end(), None); // the refused move placed nothing
    assert_eq!(heap.blocks(&mut []), 0);
    assert_eq!(heap.end(), None); // looking placed nothing
}

#[test_case]
fn a_heap_that_never_grew_has_no_end_and_inspecting_it_places_none() {
    fresh(&FRESH_KERNEL);
    fresh(&FRESH_VIRTUAL);
    let end = KERNEL_HEAP.brk(0).ok();
    assert_eq!(KERNEL_HEAP.end(), end);
    let end = VIRTUAL_HEAP.brk(0).ok();
    assert_eq!(VIRTUAL_HEAP.end(), end);
}
