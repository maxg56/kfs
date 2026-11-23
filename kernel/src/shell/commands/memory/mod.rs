use core::fmt;

use super::{Usage, no_args, optional_arg};
use crate::arch::x86::paging::{
    ACCESSED, DIRTY, GUARD, IDENTITY, KERNEL_SPACE, PRESENT, USER, USER_SPACE, WRITABLE,
    read_mapped,
};
use crate::drivers::vga::HEIGHT;
use crate::memory::{self, Block, Inspect, VirtAddr};
use crate::shell::parse::parse_number;

/// Blocks listed at most: with the command line, the skipped line, the heap's end and the
/// next prompt, the output fits the VGA buffer, as `stack`'s does.
const MAX_BLOCKS: usize = HEIGHT - 4;

/// Bytes per `dump` line.
const ROW: usize = 16;
/// Bytes `dump` shows by default, and at most (16 lines, which fit the VGA buffer).
const DUMP_DEFAULT: u32 = 128;
const DUMP_MAX: u32 = 256;

/// Writes the Memory map's regions, then the Physical memory manager's Frame counts.
///
/// # Errors
///
/// [`Usage`] if `args` is not empty.
pub fn mem(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    no_args(args)?;
    for r in memory::memory_map().regions() {
        let kind = if r.usable() { "usable" } else { "reserved" };
        let _ = writeln!(
            out,
            "{:#010x}-{:#010x} type {} {kind}",
            r.start, r.end, r.kind
        );
    }
    let s = memory::stats();
    let _ = writeln!(
        out,
        "Frames: {} total, {} used, {} free",
        s.total, s.used, s.free
    );
    Ok(())
}

/// Writes the physical address and flags `addr` maps to, or `not mapped`, and its space.
///
/// # Errors
///
/// [`Usage`] unless `args` is one number.
pub fn page(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let addr = parse_number(optional_arg(args)?.ok_or(Usage)?).ok_or(Usage)?;
    let space = match addr {
        a if IDENTITY.contains(&a) => "identity",
        a if GUARD.contains(&a) => "guard",
        a if USER_SPACE.contains(&a) => "User space",
        a if KERNEL_SPACE.contains(&a) => "Kernel space",
        _ => "recursive",
    };
    let _ = write!(out, "{addr:#010x} ({space}): ");
    let _ = match memory::translate(VirtAddr(addr)) {
        None => writeln!(out, "not mapped"),
        Some((phys, flags)) => {
            let flag = |bit, letter| if flags & bit != 0 { letter } else { '-' };
            let (p, w, u) = (flag(PRESENT, 'P'), flag(WRITABLE, 'W'), flag(USER, 'U'));
            let (a, d) = (flag(ACCESSED, 'A'), flag(DIRTY, 'D'));
            writeln!(out, "phys {:#010x} {p}{w}{u}{a}{d}", phys.0)
        }
    };
    Ok(())
}

/// Writes the blocks of the Kernel heap (`k`, the default) or the Virtual heap (`v`), then
/// the heap's end; blocks past what the VGA buffer holds are counted, not listed.
///
/// # Errors
///
/// [`Usage`] if `args` is anything but empty, `k` or `v`.
pub fn heap(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let heap: &dyn Inspect = match optional_arg(args)? {
        None | Some("k") => &memory::KERNEL_HEAP,
        Some("v") => &memory::VIRTUAL_HEAP,
        Some(_) => return Err(Usage),
    };
    list(heap, out);
    Ok(())
}

/// Writes the blocks of `heap`, then its end, or that it never grew.
fn list(heap: &dyn Inspect, out: &mut dyn fmt::Write) {
    // Copied out of the heap's lock first: printing happens with no lock held.
    let mut blocks = [Block::default(); MAX_BLOCKS];
    let total = heap.blocks(&mut blocks);
    let end = heap.end();
    for b in &blocks[..total.min(MAX_BLOCKS)] {
        let state = if b.used { "used" } else { "free" };
        let _ = writeln!(out, "{:#010x} {:>8} {state}", b.addr, b.size);
    }
    if total > MAX_BLOCKS {
        let _ = writeln!(out, "... {} more blocks", total - MAX_BLOCKS);
    }
    let _ = match end {
        Some(VirtAddr(end)) => writeln!(out, "heap end {end:#010x}"),
        None => writeln!(out, "heap never grew"),
    };
}

/// Writes `len` bytes (128 by default, 1-256) at `addr` as 16 per line, in hex then ASCII,
/// or says so, reading nothing, if a Page of them is not mapped.
///
/// # Errors
///
/// [`Usage`] unless `args` is an address and optionally a length in range.
pub fn dump(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let mut words = args.split_ascii_whitespace();
    let addr = parse_number(words.next().ok_or(Usage)?).ok_or(Usage)?;
    let len = words
        .next()
        .map_or(Some(DUMP_DEFAULT), parse_number)
        .ok_or(Usage)?;
    if words.next().is_some() || !(1..=DUMP_MAX).contains(&len) {
        return Err(Usage);
    }
    let mut bytes = [0; DUMP_MAX as usize];
    let bytes = &mut bytes[..len as usize];
    if !read_mapped(addr, bytes) {
        let _ = writeln!(out, "dump: {addr:#010x}+{len} is not mapped");
        return Ok(());
    }
    for (row, at) in bytes.chunks(ROW).zip((addr..).step_by(ROW)) {
        let _ = write!(out, "{at:#010x}:");
        for i in 0..ROW {
            let _ = match row.get(i) {
                Some(b) => write!(out, " {b:02x}"),
                None => out.write_str("   "),
            };
        }
        let _ = out.write_char(' ');
        for &b in row {
            let _ = out.write_char(if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            });
        }
        let _ = out.write_char('\n');
    }
    Ok(())
}

#[cfg(test)]
mod tests;
