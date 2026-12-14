use core::fmt;

use super::{MAX_FRAMES, Saved};
use crate::arch::x86;
use crate::drivers::vga::WIDTH;
use crate::symbols::{self, Table};

/// Characters of a frame's line before its function: `#0 ret=0x........ ebp=0x........ `.
const LINE_HEAD: usize = 33;

/// Writes the live Kernel stack's frames to `out`, as [`trace_from`] does: `#0` is
/// `trace`'s own, never inlined so it returns into the caller, and the last `kmain`'s.
#[inline(never)]
pub fn trace(out: &mut dyn fmt::Write) -> fmt::Result {
    trace_from(x86::ebp(), out)
}

/// Writes one line per frame of the Kernel stack, `#0 ret=0x... ebp=0x... name+0x12`,
/// following the chain of saved EBPs from `ebp`, e.g. the one saved at a fault. The
/// function holding the return address comes from the Symbol table, cut to fit the line
/// and left out if there is none. Takes no lock, doesn't allocate and stops at the first
/// frame that isn't on the stack.
pub fn trace_from(ebp: usize, out: &mut dyn fmt::Write) -> fmt::Result {
    trace_with(ebp, &symbols::table(), out)
}

/// [`trace_from`] on the saved copy of the stack: reads its words, never the live stack,
/// and ends where the copy does.
pub fn trace_saved(ebp: usize, saved: &Saved, out: &mut dyn fmt::Write) -> fmt::Result {
    trace_saved_with(ebp, saved, &symbols::table(), out)
}

pub(super) fn trace_saved_with(
    ebp: usize,
    saved: &Saved,
    names: &Table,
    out: &mut dyn fmt::Write,
) -> fmt::Result {
    let (start, end) = (saved.start(), saved.end());
    walk(out, names, ebp, start, end, |addr| {
        saved.word_at(addr).unwrap_or(0)
    })
}

/// [`trace_from`], naming functions from `names`.
fn trace_with(ebp: usize, names: &Table, out: &mut dyn fmt::Write) -> fmt::Result {
    let (bottom, top) = x86::stack_bounds();
    walk(out, names, ebp, bottom, top, |addr| {
        x86::stack_word(addr).unwrap_or(0)
    })
}

/// Walks the frames from `ebp`, reading words with `read`: `[ebp]` is the caller's EBP,
/// `[ebp + 4]` the return address. Stops when EBP is outside `bottom..top` (0 included,
/// which the Boot stub leaves above `kmain`), misaligned or not above the previous one,
/// and after [`MAX_FRAMES`]; `read` only sees addresses of words in `bottom..top`.
fn walk(
    out: &mut dyn fmt::Write,
    names: &Table,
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
        write!(out, "#{depth} ret={ret:#010x} ebp={ebp:#010x}")?;
        // The call may be the function's last instruction (it never returns): look up the
        // byte before the return address, which is inside the caller.
        if let Some((name, offset)) = names.lookup(ret.wrapping_sub(1)) {
            write_symbol(out, depth, name, offset.wrapping_add(1))?;
        }
        out.write_char('\n')?;
        let caller = read(ebp) as usize;
        if caller <= ebp {
            break;
        }
        ebp = caller;
    }
    Ok(())
}

/// Writes ` name+0xoffset`, with the start of `name` replaced by `..` if the line would
/// pass the VGA buffer's last column (a full line would also wrap onto a blank one).
fn write_symbol(out: &mut dyn fmt::Write, depth: usize, name: &str, offset: u32) -> fmt::Result {
    let suffix = 3 + (32 - offset.leading_zeros() as usize).div_ceil(4).max(1);
    let room = (WIDTH - 1 - LINE_HEAD - usize::from(depth >= 10)).saturating_sub(suffix);
    out.write_char(' ')?;
    let cut = name.len().saturating_sub(room);
    if cut == 0 {
        out.write_str(name)?;
    } else {
        // Names are ASCII (tools/symbols.py), so any byte index is a boundary.
        write!(out, "..{}", name.get(cut + 2..).unwrap_or(""))?;
    }
    write!(out, "+{offset:#x}")
}

#[cfg(test)]
mod tests;
