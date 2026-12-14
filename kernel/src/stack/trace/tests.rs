use super::*;

use super::super::Saved;
use super::super::fake::{BOTTOM, fake_stack};

use crate::drivers::vga::WIDTH;
use crate::symbols::tests::encode;
use crate::testing::Buffer;

#[test_case]
fn stack_word_reads_only_aligned_words_on_the_stack() {
    let (bottom, top) = x86::stack_bounds();
    assert!(x86::stack_word(top - 4).is_some());
    for addr in [0, bottom - 4, top, top - 3] {
        assert_eq!(x86::stack_word(addr), None, "{addr:#x}");
    }
}

const BASE: usize = 0x0010_0000;

fn walk_fake(words: &[u32], ebp: usize) -> Buffer<512> {
    walk_named(words, ebp, &Table::new(&[]))
}

fn walk_named(words: &[u32], ebp: usize, names: &Table) -> Buffer<512> {
    let mut out = Buffer::default();
    let top = BASE + size_of_val(words);
    walk(&mut out, names, ebp, BASE, top, |addr| {
        words[(addr - BASE) / 4]
    })
    .unwrap();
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

#[test_case]
fn kmain_is_called_with_a_16_byte_aligned_stack() {
    // The Boot stub's alignment, checked here as it walks the same EBP chain as the trace.
    // Up the chain to `kmain`'s frame, the one that saved the Boot stub's EBP 0.
    let mut ebp = x86::ebp();
    while let Some(caller) = x86::stack_word(ebp).filter(|&caller| caller != 0) {
        ebp = caller as usize;
    }
    // `[ebp + 8]` is `kmain`'s first argument, where ESP was at the `call`.
    assert!((ebp + 8).is_multiple_of(16), "kmain's EBP {ebp:#x}");
    assert_eq!(
        x86::stack_word(ebp + 8),
        Some(crate::MULTIBOOT_BOOTLOADER_MAGIC)
    );
}

#[test_case]
fn a_known_function_is_named_with_its_offset() {
    let mut buf = [0; 512];
    let names = encode(
        &[(0x0010_1a00, "kernel::first"), (0x0010_1b00, "")],
        &mut buf,
    );
    let out = walk_named(&two_frames(0), BASE + 8, &names);
    let mut lines = out.as_str().lines();
    // Frame 0 returns to 0x101aaa, frame 1 to 0x101bbb, past the end of the symbols.
    assert_eq!(
        lines.next(),
        Some("#0 ret=0x00101aaa ebp=0x00100008 kernel::first+0xaa")
    );
    assert_eq!(lines.next(), Some("#1 ret=0x00101bbb ebp=0x00100018"));
}

#[test_case]
fn a_return_just_past_a_function_is_named_after_that_function() {
    let mut buf = [0; 512];
    let names = encode(&[(0x0010_1a00, "caller"), (0x0010_1aaa, "next")], &mut buf);
    let out = walk_named(&two_frames(0), BASE + 8, &names);
    // The call was the caller's last instruction, so 0x101aaa is `next`'s address.
    assert!(
        out.as_str()
            .starts_with("#0 ret=0x00101aaa ebp=0x00100008 caller+0xaa\n")
    );
}

#[test_case]
fn a_long_name_is_cut_to_fit_the_line() {
    const LONG: &str =
        "kernel::a_module::another_module::a_type::a_very_long_function_name_indeed_yes";
    let mut buf = [0; 512];
    let names = encode(&[(0x0010_1a00, LONG), (0x0010_1b00, "")], &mut buf);
    let out = walk_named(&two_frames(0), BASE + 8, &names);
    let line = out.as_str().lines().next().unwrap();
    assert_eq!(line.len(), WIDTH - 1, "{line}");
    assert!(
        line.contains(" ..") && line.ends_with("on_name_indeed_yes+0xaa"),
        "{line}"
    );
}

#[test_case]
fn the_live_trace_names_the_function_that_called_it() {
    let mut buf = [0; 512];
    let me = outer as *const () as u32;
    let names = encode(&[(me, "outer"), (me + 0x1000, "")], &mut buf);
    let mut out = Buffer::default();
    outer(&names, &mut out);
    let first = out.as_str().lines().next().unwrap();
    assert!(first.contains(" outer+0x"), "{first}");
}

/// Calls [`inner`], whose frame #0 returns into this function.
#[inline(never)]
fn outer(names: &Table, out: &mut Buffer<512>) {
    inner(names, out);
    // Keeps the call above from becoming a jump, which would drop this frame.
    core::hint::black_box(out);
}

#[inline(never)]
fn inner(names: &Table, out: &mut Buffer<512>) {
    trace_with(x86::ebp(), names, out).unwrap();
}

/// A copy of a fake stack holding two frames, at `top - 0x28` and `top - 0x18`, that no
/// live stack has: tracing it can only read the copy.
fn saved_two_frames() -> Saved {
    let top = BOTTOM + 64 * 4;
    let words = [
        0,
        0,
        (top - 0x18) as u32,
        0x0010_1aaa,
        0,
        0,
        0,
        0x0010_1bbb,
        0,
        0,
        0,
        0,
    ];
    let mut saved = Saved::empty();
    saved.record(top - 0x30, top - 0x28, (BOTTOM, top), |_, buf| {
        buf[..words.len()].copy_from_slice(&words);
        words.len()
    });
    saved
}

#[test_case]
fn the_trace_reads_the_copy_not_the_live_stack() {
    let saved = saved_two_frames();
    let mut out = Buffer::<256>::default();
    trace_saved_with(saved.ebp(), &saved, &Table::new(&[]), &mut out).unwrap();
    let mut lines = out.as_str().lines();
    assert_eq!(lines.next(), Some("#0 ret=0x00101aaa ebp=0x001000d8"));
    assert_eq!(lines.next(), Some("#1 ret=0x00101bbb ebp=0x001000e8"));
    assert_eq!(lines.next(), None);
}

#[test_case]
fn the_trace_stops_where_the_copy_ends() {
    let (top, copy) = fake_stack(256);
    let mut saved = Saved::empty();
    saved.record(top - 0x30, top - 0x30, (BOTTOM, top), copy);
    let mut out = Buffer::<256>::default();
    // Every fake word is its own address, so each saved EBP is the frame itself: no loop.
    trace_saved_with(top - 0x30, &saved, &Table::new(&[]), &mut out).unwrap();
    assert_eq!(out.as_str().lines().count(), 1);
    out = Buffer::default();
    trace_saved_with(top - 0x40, &saved, &Table::new(&[]), &mut out).unwrap();
    assert_eq!(out.as_str(), "");
}
