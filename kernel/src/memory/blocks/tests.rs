use super::*;
use crate::testing::ShouldPanic;

/// A region over an array: the first `len` bytes of `buf` are the region, and it grows up
/// to the whole array.
#[repr(align(16))]
struct Array {
    buf: [u8; 1024],
    len: usize,
}

impl Region for Array {
    fn bytes(&mut self) -> &mut [u8] {
        &mut self.buf[..self.len]
    }

    fn grow(&mut self, min: usize) -> bool {
        let len = self.len + min.next_multiple_of(ALIGN);
        let fits = len <= self.buf.len();
        if fits {
            self.len = len;
        }
        fits
    }
}

/// Blocks over `len` bytes holding one free block.
fn blocks(len: usize) -> Blocks<Array> {
    let mut blocks = Blocks::new(Array {
        buf: [0; 1024],
        len,
    });
    blocks.write(0, len - HEADER, false);
    blocks
}

fn offset(blocks: &mut Blocks<Array>, ptr: NonNull<u8>) -> usize {
    ptr.as_ptr() as usize - blocks.region.bytes().as_ptr() as usize
}

#[test_case]
fn first_fit_takes_the_first_free_block_that_is_big_enough() {
    let mut b = blocks(512);
    let a = b.alloc(16).unwrap();
    let hole = b.alloc(64).unwrap();
    let c = b.alloc(16).unwrap();
    b.free(a).unwrap();
    b.free(hole).unwrap();
    // `a` and `hole` merged into the first free block, big enough for 80 bytes.
    assert_eq!(b.alloc(80), Some(a));
    assert_ne!(b.alloc(16), Some(c));
}

#[test_case]
fn a_big_block_is_split_and_a_tight_one_given_whole() {
    let mut b = blocks(256);
    let a = b.alloc(20).unwrap();
    assert_eq!(b.size(a), Some(32)); // rounded up to the alignment
    assert_eq!(offset(&mut b, a), HEADER);
    let rest = b.alloc(1).unwrap();
    assert_eq!(offset(&mut b, rest), 2 * HEADER + 32);
    b.free(rest).unwrap();
    // 16 bytes would leave a rest that can't hold a header and a block: the whole goes.
    let tight = b.alloc(256 - 2 * HEADER - 32 - HEADER).unwrap();
    assert_eq!(b.size(tight), Some(256 - 2 * HEADER - 32));
}

#[test_case]
fn free_merges_with_the_next_and_the_previous_block() {
    let mut b = blocks(256);
    let ptrs = [b.alloc(16), b.alloc(16), b.alloc(16)].map(Option::unwrap);
    b.free(ptrs[0]).unwrap();
    b.free(ptrs[2]).unwrap(); // merges forward with the rest of the region
    b.free(ptrs[1]).unwrap(); // merges both ways: one block again
    let all = b.alloc(256 - HEADER).unwrap();
    assert_eq!(offset(&mut b, all), HEADER);
}

#[test_case]
fn freeing_the_middle_block_first_then_both_sides_leaves_one_block() {
    let mut b = blocks(256);
    let ptrs = [b.alloc(16), b.alloc(16), b.alloc(16)].map(Option::unwrap);
    b.free(ptrs[1]).unwrap();
    b.free(ptrs[0]).unwrap(); // merges forward with the middle one
    b.free(ptrs[2]).unwrap(); // merges backward and forward
    let all = b.alloc(256 - HEADER).unwrap();
    assert_eq!(offset(&mut b, all), HEADER);
}

#[test_case]
fn blocks_are_aligned() {
    let mut b = blocks(512);
    for size in [1, 3, 16, 17, 40] {
        let ptr = b.alloc(size).unwrap();
        assert_eq!(ptr.as_ptr() as usize % ALIGN, 0, "{size}");
        assert!(b.size(ptr).unwrap() >= size);
    }
}

#[test_case]
fn an_exhausted_region_gives_none() {
    let mut b = blocks(1024);
    assert!(b.alloc(1024).is_none()); // the header doesn't fit
    let ptr = b.alloc(1024 - HEADER).unwrap();
    assert!(b.alloc(1).is_none());
    b.free(ptr).unwrap();
    assert!(b.alloc(usize::MAX).is_none());
    assert!(b.alloc(1024 - HEADER).is_some());
}

#[test_case]
fn alloc_grows_the_region_when_nothing_fits() {
    let mut b = blocks(64);
    let first = b.alloc(48).unwrap();
    let big = b.alloc(200).unwrap(); // a new block at the end
    assert_eq!(b.region.len, 64 + HEADER + 208);
    assert_eq!(b.size(big), Some(208));
    b.free(big).unwrap();
    // The free tail is merged with what grows next to it.
    let bigger = b.alloc(400).unwrap();
    assert_eq!(bigger, big);
    b.free(first).unwrap();
    assert!(b.alloc(2000).is_none()); // the region can't grow that far
}

#[test_case]
fn free_refuses_a_bad_pointer_and_a_double_free() {
    let mut b = blocks(128);
    let ptr = b.alloc(16).unwrap();
    let at = |addr: usize| NonNull::new(addr as *mut u8).unwrap();
    let addr = ptr.as_ptr() as usize;
    assert_eq!(b.free(at(0x1000)), Err(FreeError::Outside));
    assert_eq!(b.free(at(addr + 1)), Err(FreeError::Outside));
    assert_eq!(b.free(at(addr + 16)), Err(FreeError::BadMagic)); // 16-aligned, no header
    assert_eq!(b.size(at(addr + 16)), None);
    assert_eq!(b.free(ptr), Ok(()));
    assert_eq!(b.free(ptr), Err(FreeError::DoubleFree));
    assert_eq!(b.size(ptr), None);
    assert!(b.alloc(16).is_some()); // still usable
}

fn walk_over_a_corrupted_header() {
    let mut b = blocks(128);
    b.alloc(16).unwrap();
    b.region.bytes()[0] ^= 0xFF; // the first header's magic
    b.alloc(16);
}

#[test_case]
static A_CORRUPTED_HEADER_IS_A_KERNEL_PANIC: ShouldPanic = ShouldPanic {
    name: "kernel::memory::blocks::a_corrupted_header_is_a_kernel_panic",
    test: walk_over_a_corrupted_header,
    check: || {},
};
