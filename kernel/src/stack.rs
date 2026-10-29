//! A readable dump of the Kernel stack, from ESP up to the top the Boot stub set, and a
//! trace of its frames by walking the EBP chain.

use core::fmt;
use core::ops::Range;

use crate::arch::x86;
use crate::drivers::vga::HEIGHT;

const ROW_WORDS: usize = 4;
const ROW_BYTES: usize = ROW_WORDS * size_of::<u32>();

/// Frames traced at most, so a corrupted chain can't loop.
const MAX_FRAMES: usize = 12;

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
mod tests;
