//! The Kernel's own Page Directory, and its entries read through the recursive mapping:
//! the directory's last entry points at the directory itself (ADR 0007).

mod entry;

use core::sync::atomic::{AtomicU32, Ordering};

#[cfg(test)]
pub use entry::{ACCESSED, USER};
pub use entry::{Entry, WRITABLE};

use super::cpu::load_cr3;
use super::image::{KERNEL_VMA, kernel_image};

/// Index of the Page Directory entry that points at the directory itself (ADR 0007); the last one.
pub const RECURSIVE: usize = 1023;
/// Where the recursive entry shows the Page Tables (`TABLES + index * 4096`)...
const TABLES: u32 = (RECURSIVE as u32) << 22;
/// ... and the Page Directory, the last of them.
#[cfg(test)]
const DIRECTORY: u32 = TABLES | (RECURSIVE as u32) << 12;
/// Physical memory the Boot stub maps at `KERNEL_VMA`, where new tables are filled in.
const BOOT_MAPPED: u32 = 0x40_0000;
/// End of the physical memory mapped onto itself for good: the first MiB (ADR 0006).
const IDENTITY_END: u32 = 0x10_0000;
const ENTRIES: usize = 1024;

/// A Page Table: 1024 entries, each mapping a 4 KiB Page; 4 KiB-aligned, as CR3 and the
/// directory entries only hold bits 12-31 of its address.
#[repr(C, align(4096))]
pub struct PageTable(pub [Entry; ENTRIES]);

/// A Page Directory has the layout of a Page Table: 1024 entries, each covering 4 MiB.
pub type PageDirectory = PageTable;

/// Splits the virtual address `addr` into its Page Directory index, Page Table index and offset in the Page.
pub fn split(addr: u32) -> (usize, usize, u32) {
    (
        (addr >> 22) as usize,
        (addr >> 12 & 0x3FF) as usize,
        addr & 0xFFF,
    )
}

/// Where the recursive entry shows the Page Table of directory entry `index`; the Page
/// Directory itself is the one of `RECURSIVE`.
fn view(index: usize) -> *mut PageTable {
    (TABLES as usize + index * size_of::<PageTable>()) as *mut PageTable
}

unsafe extern "C" {
    // linker.ld: the virtual start of .data, so the image is read-only below it.
    static kernel_rw_start: u8;
}

/// Physical address of the Kernel's Page Directory, 0 until [`init`].
static DIRECTORY_FRAME: AtomicU32 = AtomicU32::new(0);

/// Builds the Kernel's Page Directory in Frames of the Physical memory manager and
/// switches CR3 to it: the first MiB identity-mapped, the Kernel image at `KERNEL_VMA`
/// (read-only up to .data), the recursive entry, and nothing else; supervisor only.
/// Refuses a second call: the Boot stub's mapping it fills tables through is gone then.
///
/// # Errors
///
/// Returns a message, and leaves the Boot stub's mapping in place, if the directory is
/// already in use (`"kfs: the Kernel's Page Directory is already in use"`) or if one of the
/// three Frames it needs can't be had below 4 MiB (`"kfs: no Frame below 4 MiB for the
/// Kernel's page tables"`). The Frames already taken are not given back: the boot stops.
pub fn init() -> Result<(), &'static str> {
    if directory().is_some() {
        return Err("kfs: the Kernel's Page Directory is already in use");
    }
    // A Frame from 4 MiB up can't be filled in; the boot stops, so it isn't given back.
    let frame = || {
        crate::memory::alloc_frame()
            .map(|frame| frame.start().0)
            .filter(|&frame| frame < BOOT_MAPPED)
            .ok_or("kfs: no Frame below 4 MiB for the Kernel's page tables")
    };
    let (directory, low, image_table) = (frame()?, frame()?, frame()?);
    let image = kernel_image();
    let rw_start = &raw const kernel_rw_start as u32 - KERNEL_VMA;
    let low_entry = |i| {
        let addr = i as u32 * 4096;
        (addr < IDENTITY_END).then(|| Entry::new(addr, WRITABLE))
    };
    // The image's directory entry covers physical 0-4 MiB, like the Boot stub's.
    let image_entry = |i| {
        let addr = i as u32 * 4096;
        let flags = if addr < rw_start { 0 } else { WRITABLE };
        (image.start <= addr && addr < image.end).then(|| Entry::new(addr, flags))
    };
    let directory_entry = |i| match i {
        0 => Some(Entry::new(low, WRITABLE)),
        _ if i == split(KERNEL_VMA).0 => Some(Entry::new(image_table, WRITABLE)),
        RECURSIVE => Some(Entry::new(directory, WRITABLE)),
        _ => None,
    };
    // SAFETY: three distinct free Frames below 4 MiB, just handed out for these tables,
    // and the Boot stub's directory is in use (`directory()` was `None`).
    unsafe {
        fill(low, low_entry);
        fill(image_table, image_entry);
        fill(directory, directory_entry);
    }
    // SAFETY: the new directory maps everything the Kernel uses from now on: its image
    // (code, statics, stack) where it runs, the GDT and VGA buffer in the first MiB, and
    // nothing reads the Multiboot structures any more (memory::init copied them).
    unsafe { load_cr3(directory) };
    DIRECTORY_FRAME.store(directory, Ordering::Relaxed);
    Ok(())
}

/// Writes each entry of the table in `frame` through the Boot stub's mapping: `entry(i)`,
/// or an absent one.
///
/// # Safety
///
/// `frame` is a free Frame below 4 MiB handed out for this table, and the Boot stub's
/// Page Directory, which maps it at `frame + KERNEL_VMA`, is still in use.
unsafe fn fill(frame: u32, entry: impl Fn(usize) -> Option<Entry>) {
    let table = (frame + KERNEL_VMA) as *mut PageTable;
    for i in 0..ENTRIES {
        let value = entry(i).unwrap_or(Entry(0));
        // SAFETY: by the caller's contract `table` is mapped, writable, aligned and unused.
        unsafe { (&raw mut (*table).0[i]).write_volatile(value) };
    }
}

/// Physical address of the Kernel's Page Directory, once [`init`] switched to it.
pub fn directory() -> Option<u32> {
    Some(DIRECTORY_FRAME.load(Ordering::Relaxed)).filter(|&d| d != 0)
}

/// The Page Directory entry covering `addr`, read through the recursive mapping, or `None` before [`init`].
#[cfg_attr(not(test), allow(dead_code))] // the page API (KFS-3) uses it
pub fn directory_entry(addr: u32) -> Option<Entry> {
    directory()?;
    // SAFETY: the Kernel's directory is in use and the recursive entry shows it at
    // `view(RECURSIVE)`.
    let directory = view(RECURSIVE) as *const PageDirectory;
    Some(unsafe { (&raw const (*directory).0[split(addr).0]).read_volatile() })
}

/// The present Page Table entry that maps `addr`, if any.
#[cfg_attr(not(test), allow(dead_code))] // the page API (KFS-3) uses it
pub fn lookup(addr: u32) -> Option<Entry> {
    directory_entry(addr).filter(|e| e.present())?;
    let (dir, table, _) = split(addr);
    // SAFETY: `addr`'s directory entry is present, so the recursive mapping shows its Page
    // Table at `view(dir)`.
    Some(unsafe { (&raw const (*view(dir)).0[table]).read_volatile() }).filter(|e| e.present())
}

#[cfg(test)]
mod tests;
