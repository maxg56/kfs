use super::*;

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
fn stack_word_reads_only_aligned_words_on_the_stack() {
    let (bottom, top) = x86::stack_bounds();
    assert!(x86::stack_word(top - 4).is_some());
    for addr in [0, bottom - 4, top, top - 3] {
        assert_eq!(x86::stack_word(addr), None, "{addr:#x}");
    }
}

const BASE: usize = 0x0010_0000;

/// Walks a fake stack of `words` at [`BASE`] from `ebp`.
fn walk_fake(words: &[u32], ebp: usize) -> Buffer<512> {
    let mut out = Buffer::default();
    let top = BASE + size_of_val(words);
    walk(&mut out, ebp, BASE, top, |addr| words[(addr - BASE) / 4]).unwrap();
    out
}

/// Two frames at `BASE + 8` and `BASE + 0x18`; the second saved `last` as its caller's EBP.
fn two_frames(last: u32) -> [u32; 8] {
    let b = BASE as u32;
    [0, 0, b + 0x18, 0x0010_1aaa, 0, 0, last, 0x0010_1bbb]
}

#[test_case]
fn a_fake_chain_prints_one_line_per_frame() {
    let mut words = [0; 12];
    words[..8].copy_from_slice(&two_frames(BASE as u32 + 0x28));
    words[10..].copy_from_slice(&[0, 0x0010_1ccc]);
    let out = walk_fake(&words, BASE + 8);
    let mut lines = out.as_str().lines();
    assert_eq!(lines.next(), Some("#0 ret=0x00101aaa ebp=0x00100008"));
    assert_eq!(lines.next(), Some("#1 ret=0x00101bbb ebp=0x00100018"));
    assert_eq!(lines.next(), Some("#2 ret=0x00101ccc ebp=0x00100028"));
    assert_eq!(lines.next(), None);
}

#[test_case]
fn the_walk_stops_at_a_bad_saved_ebp() {
    let b = BASE as u32;
    let top = b + 0x20;
    // EBP 0, its return address past the top, misaligned, not above the previous one.
    for last in [0, top - 4, b + 0x1a, b + 0x18] {
        let out = walk_fake(&two_frames(last), BASE + 8);
        assert_eq!(out.as_str().lines().count(), 2, "saved EBP {last:#x}");
    }
    for ebp in [0, BASE - 8, BASE + 0x20] {
        assert_eq!(walk_fake(&two_frames(0), ebp).as_str(), "", "EBP {ebp:#x}");
    }
}

#[test_case]
fn the_walk_stops_after_max_frames() {
    let mut words = [0; 2 * (MAX_FRAMES + 2)];
    for (i, frame) in words.chunks_mut(2).enumerate() {
        frame[0] = (BASE + 8 * (i + 1)) as u32;
    }
    let out = walk_fake(&words, BASE);
    assert_eq!(out.as_str().lines().count(), MAX_FRAMES);
}

/// Calls itself `depth` times, then traces the live stack into `out`.
#[inline(never)]
fn nested(depth: usize, out: &mut Buffer<512>) {
    if depth > 0 {
        nested(depth - 1, out);
    } else {
        trace(out).unwrap();
    }
    // Keeps the call above from becoming a jump, which would drop this frame.
    core::hint::black_box(out);
}

#[test_case]
fn a_live_trace_walks_through_nested_calls() {
    const DEPTH: usize = 5;
    let mut out = Buffer::default();
    nested(DEPTH, &mut out);
    // Each `nested` frame called from `nested` returns to the same address.
    let rets = || out.as_str().lines().map(|line| line.get(7..17));
    let same = rets().map(|ret| rets().filter(|&r| r == ret).count()).max();
    assert!(same >= Some(DEPTH), "{}", out.as_str());
}
