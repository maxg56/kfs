//! The `alloc` crate on the Kernel heap (ADR 0012): `Box`, `Vec` and `String` call `kmalloc`.

use alloc::alloc::{GlobalAlloc, Layout};
use core::ptr::{self, NonNull};

use super::{kfree, kmalloc};

/// Alignment of every `kmalloc` block, the most it gives without help.
const NATIVE_ALIGN: usize = 16;
/// Bytes kept before an over-aligned pointer: the address of its block.
const BACK: usize = size_of::<*mut u8>();

/// The `#[global_allocator]`; stateless, the heap's `SpinLock` does the locking.
struct KernelAllocator;

#[global_allocator]
static ALLOCATOR: KernelAllocator = KernelAllocator;

// SAFETY: `kmalloc` returns blocks of the requested size that no other live block overlaps
// and `kfree` takes them back, which is all `GlobalAlloc` asks. An over-aligned pointer lies
// inside its block, with `size` bytes after it and the block's address just before it.
unsafe impl GlobalAlloc for KernelAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align();
        if align <= NATIVE_ALIGN {
            return kmalloc(layout.size()).map_or(ptr::null_mut(), NonNull::as_ptr);
        }
        // Worst case: `BACK` bytes, then padding up to `align`, then the `size` bytes.
        let Some(block) = layout.size().checked_add(align + BACK).and_then(kmalloc) else {
            return ptr::null_mut();
        };
        let start = block.as_ptr();
        let offset = (start as usize + BACK).next_multiple_of(align) - start as usize;
        // SAFETY: `BACK <= offset <= BACK + align - 1`, so `aligned - BACK` and the `size`
        // bytes from `aligned` are inside the block; the slot is aligned like a pointer.
        unsafe {
            let aligned = start.add(offset);
            aligned.sub(BACK).cast::<*mut u8>().write(start);
            aligned
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let block = if layout.align() <= NATIVE_ALIGN {
            ptr
        } else {
            // SAFETY: `alloc` stored the block's address just before an over-aligned pointer.
            unsafe { ptr.sub(BACK).cast::<*mut u8>().read() }
        };
        if let Some(block) = NonNull::new(block) {
            kfree(block);
        }
    }
}

#[cfg(test)]
mod tests;
