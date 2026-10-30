//! A Page Directory or Page Table entry (PDE / PTE), a 4 KiB-aligned physical address in
//! bits 12-31 and flags in bits 0-11, and the tables made of them.

/// Bit 0: the entry maps something; the CPU ignores every other bit when it is clear.
pub const PRESENT: u32 = 1 << 0;
/// Bit 1: writes are allowed (in ring 0 too, since the Boot stub sets `CR0.WP`).
pub const WRITABLE: u32 = 1 << 1;
/// Bit 2: ring 3 may access it; both the PDE and the PTE must allow it.
#[cfg_attr(not(test), allow(dead_code))] // the page API (KFS-3) uses it
pub const USER: u32 = 1 << 2;
/// Bit 5: set by the CPU when the page (or table) is read or written.
#[cfg_attr(not(test), allow(dead_code))] // the page API (KFS-3) uses it
pub const ACCESSED: u32 = 1 << 5;
/// Bit 6 (PTE only): set by the CPU when the page is written.
#[cfg_attr(not(test), allow(dead_code))] // the page API (KFS-3) uses it
pub const DIRTY: u32 = 1 << 6;
/// Bits 12-31: the physical address of the page or of the Page Table.
const ADDRESS: u32 = !0xFFF;

/// A Page Directory or Page Table entry, as the 32 raw bits the CPU reads.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Entry(pub u32);

impl Entry {
    /// A present entry mapping the 4 KiB-aligned `addr` with `flags`.
    pub const fn new(addr: u32, flags: u32) -> Self {
        Self(addr & ADDRESS | flags & !ADDRESS | PRESENT)
    }

    /// The 4 KiB-aligned physical address in bits 12-31.
    #[cfg_attr(not(test), allow(dead_code))] // the page API (KFS-3) uses it
    pub fn addr(self) -> u32 {
        self.0 & ADDRESS
    }

    /// The flag bits 0-11, such as [`PRESENT`] and [`WRITABLE`].
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn flags(self) -> u32 {
        self.0 & !ADDRESS
    }

    /// Whether [`PRESENT`] is set; when it is clear the CPU ignores every other bit.
    pub fn present(self) -> bool {
        self.0 & PRESENT != 0
    }
}

/// Entries in a Page Directory or a Page Table.
pub const ENTRIES: usize = 1024;

/// A Page Table: 1024 entries, each mapping a 4 KiB Page; 4 KiB-aligned, as CR3 and the
/// directory entries only hold bits 12-31 of its address.
#[repr(C, align(4096))]
pub struct PageTable(pub [Entry; ENTRIES]);

/// A Page Directory has the same layout: each entry maps 4 MiB through a Page Table.
pub type PageDirectory = PageTable;

/// Splits a virtual address 10 + 10 + 12: its directory index, its Page Table index and
/// its offset in the Page.
pub fn split(addr: u32) -> (usize, usize, u32) {
    (
        (addr >> 22) as usize,
        (addr >> 12 & 0x3FF) as usize,
        addr & 0xFFF,
    )
}

#[cfg(test)]
mod tests;
