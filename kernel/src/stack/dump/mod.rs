use core::fmt;
use core::ops::Range;

use super::{MAX_ROWS, ROW_BYTES, ROW_WORDS, Saved};
use crate::arch::x86;

/// Writes the live Kernel stack to `out`: a header with ESP, EBP, the stack bounds and
/// the bytes in use, then 16-byte rows from the one holding ESP upward, at most
/// [`MAX_ROWS`] of them. Takes no lock and doesn't allocate.
pub fn dump(out: &mut dyn fmt::Write) -> fmt::Result {
    snapshot(out, x86::esp(), x86::ebp())
}

/// Writes the saved copy of the stack to `out` as [`dump`] does the live one, from the
/// copy's ESP and EBP, but at most `rows` rows of it. Reads nothing live.
pub fn dump_saved(out: &mut dyn fmt::Write, saved: &Saved, rows: usize) -> fmt::Result {
    let (bottom, top) = saved.bounds();
    let words = saved.words();
    let shown = &words[..words.len().min(rows * ROW_WORDS)];
    format(
        out,
        shown,
        saved.start(),
        bottom..top,
        saved.esp(),
        saved.ebp(),
    )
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
mod tests;
