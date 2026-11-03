use alloc::alloc::{GlobalAlloc, alloc, dealloc, handle_alloc_error};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::alloc::Layout;
use core::ptr::NonNull;

use crate::memory::{kfree, kmalloc, ksize};
use crate::testing::ShouldPanic;

/// Runs `work`, then checks that everything it allocated went back: a big block, taken
/// before and freed, is handed out again at the same address, so no leak sits in its way.
fn leaves_the_heap_as_it_was(work: impl FnOnce()) {
    let probe = kmalloc(64 * 1024).unwrap();
    kfree(probe);
    work();
    assert_eq!(kmalloc(64 * 1024), Some(probe));
    kfree(probe);
}

#[test_case]
fn box_vec_and_string_use_the_kernel_heap() {
    leaves_the_heap_as_it_was(|| {
        let boxed = Box::new(0xCAFE_u32);
        assert_eq!(ksize(NonNull::from(&*boxed).cast()), Some(16));
        let mut v = Vec::new();
        for i in 0..1000_u32 {
            v.push(i); // doubles the capacity: reallocation, with the contents kept
        }
        assert!(v.iter().copied().eq(0..1000));
        let s = format!("{}-{}", String::from("kernel"), *boxed);
        assert_eq!(s, "kernel-51966");
        assert_eq!(
            vec![7_u8; 5000].iter().map(|&b| u32::from(b)).sum::<u32>(),
            35000
        );
    });
}

#[test_case]
fn an_over_aligned_layout_gives_an_aligned_address_and_frees_its_block() {
    leaves_the_heap_as_it_was(|| {
        for align in [32, 256, 4096] {
            let layout = Layout::from_size_align(100, align).unwrap();
            // SAFETY: the layout has a non-zero size; the block is freed with the same layout.
            unsafe {
                let ptr = alloc(layout);
                assert_eq!(ptr as usize % align, 0);
                ptr.write_bytes(0xAB, 100);
                dealloc(ptr, layout);
            }
        }
    });
}

#[test_case]
fn alloc_returns_null_without_memory() {
    let layout = Layout::from_size_align(0x4000_0000, 8).unwrap(); // beyond the heap's limit
    // SAFETY: the layout has a non-zero size; a null result is not dereferenced.
    // Not `alloc()`: the optimiser may assume that succeeds.
    assert!(unsafe { super::ALLOCATOR.alloc(layout) }.is_null());
}

#[test_case]
static AN_ALLOCATION_ERROR_IS_A_KERNEL_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::memory::allocator::an_allocation_error_is_a_kernel_panic",
    test: || handle_alloc_error(Layout::new::<u32>()),
    check: || {},
};
