use super::*;

use super::super::Saved;
use super::super::fake::{BOTTOM, fake_stack};

use crate::testing::Buffer;

#[test_case]
fn a_fake_stack_prints_as_marked_hex_rows() {
    let words = [1, 2, 3, 4, 0xdead_beef, 0x0010_ab12, 0, 0xffff_ffff];
    let mut out = Buffer::<512>::default();
    format(
        &mut out,
        &words,
        0x0010_ffe0,
        0x0010_0000..0x0011_0000,
        0x0010_ffe8,
        0x0010_fff4,
    )
    .unwrap();
    let mut lines = out.as_str().lines();
    assert_eq!(
        lines.next(),
        Some("ESP 0x0010ffe8  EBP 0x0010fff4  stack 0x00100000-0x00110000, 24 bytes used")
    );
    assert_eq!(
        lines.next(),
        Some("0x0010ffe0: -------- -------- 00000003 00000004")
    );
    assert_eq!(
        lines.next(),
        Some("0x0010fff0: deadbeef 0010ab12 00000000 ffffffff  <- EBP")
    );
    assert_eq!(lines.next(), None);
}

#[test_case]
fn a_long_stack_is_capped_with_the_skipped_count() {
    let words = [0; MAX_ROWS * ROW_WORDS];
    let mut out = Buffer::<2048>::default();
    let (start, top) = (0x0010_0000, 0x0010_0000 + (MAX_ROWS + 3) * ROW_BYTES);
    format(&mut out, &words, start, start..top, start, 0).unwrap();
    assert_eq!(out.as_str().lines().count(), 1 + MAX_ROWS + 1);
    let mut lines = out.as_str().lines().skip(MAX_ROWS);
    // 9 rows shown: the last at 0x00100000 + 8 * 16; the top is 12 rows up.
    assert!(lines.next().unwrap().starts_with("0x00100080: "));
    assert_eq!(lines.next(), Some("... 3 more rows up to 0x001000c0"));
}

#[test_case]
fn esp_lies_within_the_stack_bounds() {
    let (bottom, top) = x86::stack_bounds();
    let esp = x86::esp();
    assert!(bottom < esp && esp <= top);
    let mut words = [0; 4];
    assert_eq!(x86::copy_stack(top - 8, &mut words), 2);
    assert_eq!(x86::copy_stack(0, &mut words), 4); // clamped to the bottom
}

#[test_case]
fn the_short_dump_shows_the_nearest_rows_of_the_copy() {
    let (top, copy) = fake_stack(256);
    let mut saved = Saved::empty();
    saved.record(top - 0x40, top - 0x10, (BOTTOM, top), copy);
    let mut out = Buffer::<512>::default();
    dump_saved(&mut out, &saved, 2).unwrap();
    let mut lines = out.as_str().lines();
    assert!(lines.next().unwrap().starts_with("ESP 0x001003c0"));
    assert!(
        lines
            .next()
            .unwrap()
            .starts_with("0x001003c0: 001003c0 001003c4")
    );
    assert!(lines.next().unwrap().starts_with("0x001003d0:"));
    assert_eq!(lines.next(), Some("... 2 more rows up to 0x00100400"));
    assert_eq!(lines.next(), None);
}
