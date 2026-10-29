//! A readable dump of the Kernel stack, from ESP up to the top the Boot stub set.

use core::fmt;
use core::ops::Range;

use crate::arch::x86;
use crate::drivers::vga::HEIGHT;

const ROW_WORDS: usize = 4;
const ROW_BYTES: usize = ROW_WORDS * size_of::<u32>();

/// Rows printed at most, nearest ESP first: with a blank line before it, the header and
/// the skipped line, the dump fits the VGA buffer and leaves the cursor's line free.
const MAX_ROWS: usize = HEIGHT - 4;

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
        // 21 rows shown: the last at 0x00100000 + 20 * 16; the top is 24 rows up.
        assert!(lines.next().unwrap().starts_with("0x00100140: "));
        assert_eq!(lines.next(), Some("... 3 more rows up to 0x00100180"));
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
}
