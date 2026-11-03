//! Mapping single Pages in the Kernel's Page Directory, and the address spaces they fall in.

mod bytes;

use core::arch::asm;
use core::ops::Range;

use super::{ENTRIES, Entry, IDENTITY_END, RECURSIVE, TABLES, USER, WRITABLE, directory_entry};
use super::{KERNEL_VMA, lookup, split, view};
use crate::arch::x86::cpu::load_cr3;
use crate::arch::x86::{cr3, kernel_image};
use crate::sync::SpinLock;

pub use bytes::kernel_bytes;

/// The first MiB, mapped onto itself for good (GDT, VGA buffer); supervisor.
#[cfg_attr(not(test), allow(dead_code))] // no caller outside the tests yet
pub const IDENTITY: Range<u32> = 0..IDENTITY_END;
/// Never mapped, so a stray pointer just above the first MiB faults.
pub const GUARD: Range<u32> = IDENTITY_END..0x40_0000;
/// User space: Pages there are `USER` (used from KFS-5, when code runs in ring 3).
pub const USER_SPACE: Range<u32> = GUARD.end..KERNEL_VMA;
/// Kernel space: supervisor Pages, the Kernel image first.
pub const KERNEL_SPACE: Range<u32> = KERNEL_VMA..TABLES;
/// Where the recursive entry shows the paging structures (ADR 0007); never mapped by hand.
#[cfg_attr(not(test), allow(dead_code))] // no caller outside the tests yet
pub const RECURSIVE_SPACE: Range<u32> = TABLES..u32::MAX;

/// Why a mapping request was refused; none of these is fatal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MapError {
    /// The Page or Frame isn't 4 KiB-aligned.
    Unaligned,
    /// The Page already maps a Frame.
    AlreadyMapped,
    /// The Page maps nothing.
    NotMapped,
    /// `USER` asked outside User space, or missing in it.
    WrongSpace,
    /// The identity, guard or recursive range, or the Kernel image: fixed at boot.
    Reserved,
    /// No Frame left for a new Page Table.
    NoMemory,
}

/// Serialises edits of the tables; reads (`lookup`) need no lock.
static TABLES_LOCK: SpinLock<()> = SpinLock::new(());

/// Maps the Page at `page` onto the Frame at `frame` with `flags` (`WRITABLE`, `USER`),
/// taking a zeroed Page Table from `alloc_table` if its directory entry is absent.
pub fn map(
    page: u32,
    frame: u32,
    flags: u32,
    alloc_table: impl FnOnce() -> Option<u32>,
) -> Result<(), MapError> {
    if !frame.is_multiple_of(4096) {
        return Err(MapError::Unaligned);
    }
    check(page)?;
    let user = USER_SPACE.contains(&page);
    if user != (flags & USER != 0) {
        return Err(MapError::WrongSpace);
    }
    let (dir, index, _) = split(page);
    let _lock = TABLES_LOCK.lock();
    if !directory_entry(page).is_some_and(Entry::present) {
        let table = alloc_table().ok_or(MapError::NoMemory)?;
        let table_flags = WRITABLE | if user { USER } else { 0 };
        // SAFETY: entry `dir` of the directory, which the recursive entry always shows; the
        // new table is zeroed right after, before any of its Pages is used.
        unsafe { write(RECURSIVE, dir, Entry::new(table, table_flags)) };
        for i in 0..ENTRIES {
            // SAFETY: the directory entry `dir` was just made present.
            unsafe { write(dir, i, Entry(0)) };
        }
        // The CPU may have cached what the table held before the zeroing: flush the TLB.
        // SAFETY: the same directory again, which maps everything the Kernel uses.
        unsafe { load_cr3(cr3()) };
    } else if lookup(page).is_some() {
        return Err(MapError::AlreadyMapped);
    }
    // SAFETY: the directory entry `dir` is present (just checked or made so).
    unsafe { write(dir, index, Entry::new(frame, flags & (WRITABLE | USER))) };
    invlpg(page);
    Ok(())
}

/// Unmaps the Page at `page` and returns its Frame, which stays allocated.
pub fn unmap(page: u32) -> Result<u32, MapError> {
    check(page)?;
    let _lock = TABLES_LOCK.lock();
    let entry = lookup(page).ok_or(MapError::NotMapped)?;
    let (dir, index, _) = split(page);
    // SAFETY: `lookup` found the Page, so its directory entry is present.
    unsafe { write(dir, index, Entry(0)) };
    invlpg(page);
    Ok(entry.addr())
}

/// The physical address `addr` maps to, and its entry's flags.
pub fn translate(addr: u32) -> Option<(u32, u32)> {
    lookup(addr).map(|e| (e.addr() | addr & 0xFFF, e.flags()))
}

/// Refuses a misaligned Page and the ones fixed at boot.
fn check(page: u32) -> Result<(), MapError> {
    let image = kernel_image();
    let image = image.start + KERNEL_VMA..(image.end + KERNEL_VMA).next_multiple_of(4096);
    if !page.is_multiple_of(4096) {
        Err(MapError::Unaligned)
    } else if !(USER_SPACE.contains(&page) || KERNEL_SPACE.contains(&page)) || image.contains(&page)
    {
        Err(MapError::Reserved)
    } else {
        Ok(())
    }
}

/// Writes entry `index` of the Page Table of directory entry `table` (the Page Directory
/// for `RECURSIVE`), through the recursive mapping.
///
/// # Safety
///
/// Directory entry `table` is present (or is `RECURSIVE`), so the recursive mapping shows
/// that table; and the entry is for a Page `check` accepted, so nothing the Kernel itself
/// runs on (its image, the first MiB) changes.
unsafe fn write(table: usize, index: usize, entry: Entry) {
    // SAFETY: by the caller's contract `view(table)` is a mapped, writable Page Table.
    unsafe { (&raw mut (*view(table)).0[index]).write_volatile(entry) };
}

/// Drops `addr`'s Page from the TLB.
fn invlpg(addr: u32) {
    // SAFETY: `invlpg` only invalidates a TLB entry; the next access walks the tables again.
    unsafe { asm!("invlpg [{}]", in(reg) addr, options(nostack, preserves_flags)) };
}

#[cfg(test)]
mod tests;
