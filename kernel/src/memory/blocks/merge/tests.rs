use super::super::tests::{blocks, offset};
use super::super::*;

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
fn trim_returns_whole_units_of_a_free_tail_and_keeps_the_rest_as_a_block() {
    let mut b = blocks(64);
    let first = b.alloc(48).unwrap();
    let big = b.alloc(200).unwrap(); // the region grows to 64 + 224
    b.trim();
    assert_eq!(b.region.len, 288); // the last block is used: nothing to give
    b.free(big).unwrap();
    b.trim(); // a free tail of 224 bytes: three units go, 32 bytes stay
    assert_eq!(b.region.len, 96);
    assert_eq!(
        b.alloc(16).map(|ptr| offset(&mut b, ptr)),
        Some(64 + HEADER)
    );
    b.free(first).unwrap();
}

#[test_case]
fn trim_removes_a_free_tail_that_is_exactly_whole_units() {
    let mut b = blocks(96);
    let a = b.alloc(16).unwrap(); // a free tail of 64 bytes follows
    b.trim();
    assert_eq!(b.region.len, 32);
    assert_eq!(b.size(a), Some(16));
    assert!(b.alloc(16).is_some()); // grows again
}
