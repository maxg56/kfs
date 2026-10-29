use core::fmt;

use super::MAX_FRAMES;
use crate::arch::x86;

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
