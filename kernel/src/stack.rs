//! A readable dump of the Kernel stack, from ESP up to the top the Boot stub set, and a
//! trace of its frames by walking the EBP chain.

use core::fmt;
use core::ops::Range;

use crate::arch::x86;
use crate::drivers::vga::HEIGHT;

const ROW_WORDS: usize = 4;
const ROW_BYTES: usize = ROW_WORDS * size_of::<u32>();

/// Frames traced at most, so a corrupted chain can't loop.
const MAX_FRAMES: usize = 8;

/// Rows dumped at most, nearest ESP first: with a blank line before it, the header, the
/// skipped line and a full trace, F12's output fits the VGA buffer and leaves the
/// cursor's line free; the Terminal's Scrollback isn't needed to read it.
const MAX_ROWS: usize = HEIGHT - 4 - MAX_FRAMES;

/// Writes the live Kernel stack to `out`: a header with ESP, EBP, the stack bounds and
/// the bytes in use, then 16-byte rows from the one holding ESP upward, at most
/// [`MAX_ROWS`] of them. Takes no lock and doesn't allocate.
pub fn dump(out: &mut dyn fmt::Write) -> fmt::Result {
    snapshot(out, x86::esp(), x86::ebp())
}

/// Copies the rows [`dump`] shows and formats them. Never inlined, so the copy sits in
/// a frame below `esp`, outside the rows it copies.
#[inline(never)]
fn snapshot(out: &mut dyn fmt::Write, esp: usize, ebp: usize) -> fmt::Result {
    let (bottom, top) = x86::stack_bounds();
    let start = esp.clamp(bottom, top) & !(ROW_BYTES - 1);
    let mut words = [0; MAX_ROWS * ROW_WORDS];
    let count = x86::copy_stack(start, &mut words);
    format(out, &words[..count], start, bottom..top, esp, ebp)
}

/// Writes `words`, the stack's first rows from the 16-byte aligned `start` up to the top
/// of `stack`, as [`dump`] does. Words below `esp` are free stack and show as
/// `--------`; EBP's row is marked; the rows past `words` are counted.
fn format(
    out: &mut dyn fmt::Write,
    words: &[u32],
    start: usize,
    stack: Range<usize>,
    esp: usize,
    ebp: usize,
) -> fmt::Result {
    let Range {
        start: bottom,
        end: top,
    } = stack;
    writeln!(
        out,
        "ESP {esp:#010x}  EBP {ebp:#010x}  stack {bottom:#010x}-{top:#010x}, {} bytes used",
        top.saturating_sub(esp)
    )?;
    for (row, addr) in words.chunks(ROW_WORDS).zip((start..).step_by(ROW_BYTES)) {
        write!(out, "{addr:#010x}:")?;
        for (word, addr) in row.iter().zip((addr..).step_by(size_of::<u32>())) {
            if addr < esp {
                out.write_str(" --------")?;
            } else {
                write!(out, " {word:08x}")?;
            }
        }
        let is_ebp_row = ebp & !(ROW_BYTES - 1) == addr;
        out.write_str(if is_ebp_row { "  <- EBP\n" } else { "\n" })?;
    }
    let skipped = (top - start - size_of_val(words)) / ROW_BYTES;
    if skipped > 0 {
        writeln!(out, "... {skipped} more rows up to {top:#010x}")?;
    }
    Ok(())
}

/// Writes the live Kernel stack's frames to `out`, as [`trace_from`] does: `#0` is
/// `trace`'s own, never inlined so it returns into the caller, and the last `kmain`'s.
#[inline(never)]
pub fn trace(out: &mut dyn fmt::Write) -> fmt::Result {
    trace_from(x86::ebp(), out)
}

/// Writes one line per frame of the Kernel stack, `#0 ret=0x... ebp=0x...`, following
/// the chain of saved EBPs from `ebp`, e.g. the one saved at a fault. Takes no lock,
/// doesn't allocate and stops at the first frame that isn't on the stack.
pub fn trace_from(ebp: usize, out: &mut dyn fmt::Write) -> fmt::Result {
    let (bottom, top) = x86::stack_bounds();
    walk(out, ebp, bottom, top, |addr| {
        x86::stack_word(addr).unwrap_or(0)
    })
}

/// Walks the frames from `ebp`, reading words with `read`: `[ebp]` is the caller's EBP,
/// `[ebp + 4]` the return address. Stops when EBP is outside `bottom..top` (0 included,
/// which the Boot stub leaves above `kmain`), misaligned or not above the previous one,
/// and after [`MAX_FRAMES`]; `read` only sees addresses of words in `bottom..top`.
fn walk(
    out: &mut dyn fmt::Write,
    mut ebp: usize,
    bottom: usize,
    top: usize,
    read: impl Fn(usize) -> u32,
) -> fmt::Result {
    for depth in 0..MAX_FRAMES {
        if !(bottom..top.saturating_sub(4)).contains(&ebp) || !ebp.is_multiple_of(4) {
            break;
        }
        let ret = read(ebp + 4);
        writeln!(out, "#{depth} ret={ret:#010x} ebp={ebp:#010x}")?;
        let caller = read(ebp) as usize;
        if caller <= ebp {
            break;
        }
        ebp = caller;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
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
        // 13 rows shown: the last at 0x00100000 + 12 * 16; the top is 16 rows up.
        assert!(lines.next().unwrap().starts_with("0x001000c0: "));
        assert_eq!(lines.next(), Some("... 3 more rows up to 0x00100100"));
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
}
