//! The Kernel's own GDT, at the physical address `0x800` the subject requires (see
//! docs/adr/0004-gdt-at-0x800.md).
//!
//! Flat model: every segment spans the whole 4 GiB from base 0; protection comes from
//! paging (KFS-3). The segments only differ by privilege level and code/data type.

use core::arch::asm;
use core::ops::Range;

/// Where the table lives.
const ADDRESS: u32 = 0x800;

/// Kernel code, ring 0 (index 1, RPL 0).
pub const KERNEL_CODE: u16 = 1 << 3;
/// Kernel data, ring 0 (index 2, RPL 0).
pub const KERNEL_DATA: u16 = 2 << 3;
/// Kernel stack, ring 0 (index 3, RPL 0).
pub const KERNEL_STACK: u16 = 3 << 3;
/// User code, ring 3 (index 4, RPL 3).
#[cfg_attr(not(test), allow(dead_code))] // used once ring 3 exists
pub const USER_CODE: u16 = 4 << 3 | 3;
/// User data, ring 3 (index 5, RPL 3).
#[cfg_attr(not(test), allow(dead_code))] // used once ring 3 exists
pub const USER_DATA: u16 = 5 << 3 | 3;
/// User stack, ring 3 (index 6, RPL 3).
#[cfg_attr(not(test), allow(dead_code))] // used once ring 3 exists
pub const USER_STACK: u16 = 6 << 3 | 3;

/// Largest limit (20 bits); with [`GRANULARITY_32`] it counts 4 KiB pages, so 4 GiB.
const FLAT_LIMIT: u32 = 0xF_FFFF;

/// Access byte bits: P(7) DPL(6-5) S(4) then the type: E(3) DC(2) RW(1) A(0).
/// A (accessed) is left 0: the CPU sets it when a segment register loads the descriptor.
/// 1001_1010: present, ring 0, code/data segment, executable, non-conforming, readable.
const KERNEL_CODE_ACCESS: u8 = 0x9A;
/// 1001_0010: present, ring 0, code/data segment, data, writable, grows up.
const KERNEL_DATA_ACCESS: u8 = 0x92;
/// 1111_1010: present, ring 3, code/data segment, executable, non-conforming, readable.
const USER_CODE_ACCESS: u8 = 0xFA;
/// 1111_0010: present, ring 3, code/data segment, data, writable, grows up.
const USER_DATA_ACCESS: u8 = 0xF2;

/// Flag bits: G(3) D/B(2) L(1) AVL(0).
/// 1100: limit in 4 KiB pages, 32-bit segment, not 64-bit code, AVL unused.
const GRANULARITY_32: u8 = 0xC;

/// The table, indexed by selector >> 3. Adding a row (e.g. a TSS) is all it takes to grow it.
const TABLE: &[Descriptor] = &[
    Descriptor::NULL,
    Descriptor::new(0, FLAT_LIMIT, KERNEL_CODE_ACCESS, GRANULARITY_32),
    Descriptor::new(0, FLAT_LIMIT, KERNEL_DATA_ACCESS, GRANULARITY_32),
    Descriptor::new(0, FLAT_LIMIT, KERNEL_DATA_ACCESS, GRANULARITY_32), // stack
    Descriptor::new(0, FLAT_LIMIT, USER_CODE_ACCESS, GRANULARITY_32),
    Descriptor::new(0, FLAT_LIMIT, USER_DATA_ACCESS, GRANULARITY_32),
    Descriptor::new(0, FLAT_LIMIT, USER_DATA_ACCESS, GRANULARITY_32), // stack
];

/// Size of the table in bytes.
const SIZE: u32 = size_of_val(TABLE) as u32;

/// Bytes of the Multiboot v1 information structure, through its last (framebuffer) field.
const MULTIBOOT_INFO_SIZE: u32 = 0x74;

/// Where GRUB loads the Kernel image (linker.ld); it runs up from there.
const KERNEL_START: u32 = 0x10_0000;

/// One 8-byte segment descriptor, in the layout the CPU reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Descriptor(u64);

#[cfg_attr(not(test), allow(dead_code))] // the accessors serve the Shell's `gdt` command
impl Descriptor {
    const NULL: Self = Self(0);

    /// Packs a 32-bit base, a 20-bit limit, the access byte and the 4 flag bits.
    const fn new(base: u32, limit: u32, access: u8, flags: u8) -> Self {
        let base = base as u64;
        let limit = limit as u64;
        Self(
            (limit & 0xFFFF)
                | (base & 0xFF_FFFF) << 16
                | (access as u64) << 40
                | (limit >> 16 & 0xF) << 48
                | (flags as u64 & 0xF) << 52
                | (base >> 24) << 56,
        )
    }

    pub fn base(self) -> u32 {
        (self.0 >> 16 & 0xFF_FFFF | (self.0 >> 56) << 24) as u32
    }

    /// The raw 20-bit limit, in bytes or 4 KiB pages depending on the G flag.
    pub fn limit(self) -> u32 {
        (self.0 & 0xFFFF | (self.0 >> 48 & 0xF) << 16) as u32
    }

    pub fn access(self) -> u8 {
        (self.0 >> 40) as u8
    }

    pub fn flags(self) -> u8 {
        (self.0 >> 52 & 0xF) as u8
    }

    /// Descriptor privilege level: the ring allowed to use the segment.
    pub fn dpl(self) -> u8 {
        self.access() >> 5 & 0b11
    }
}

/// The GDTR: the table's last valid byte offset and its linear address.
#[repr(C, packed)]
pub struct Gdtr {
    pub limit: u16,
    pub base: u32,
}

/// What a table at `gdt` would overwrite, if anything, given the Multiboot information
/// structure's address.
fn conflict(gdt: Range<u32>, multiboot_info: u32) -> Option<&'static str> {
    let info = multiboot_info..multiboot_info.saturating_add(MULTIBOOT_INFO_SIZE);
    if overlaps(&gdt, &info) {
        Some("kfs: the GDT at 0x800 would overwrite the Multiboot info")
    } else if overlaps(&gdt, &(KERNEL_START..u32::MAX)) {
        Some("kfs: the GDT at 0x800 would overwrite the Kernel")
    } else {
        None
    }
}

fn overlaps(a: &Range<u32>, b: &Range<u32>) -> bool {
    a.start < b.end && b.start < a.end
}

/// Copies the table to [`ADDRESS`], loads it and reloads every segment register:
/// `CS` with [`KERNEL_CODE`], `DS`/`ES`/`FS`/`GS` with [`KERNEL_DATA`], `SS` with
/// [`KERNEL_STACK`]. Refuses, with the reason, if the table would overwrite the
/// Multiboot information at `multiboot_info` or the Kernel.
pub fn init(multiboot_info: u32) -> Result<(), &'static str> {
    if let Some(reason) = conflict(ADDRESS..ADDRESS + SIZE, multiboot_info) {
        return Err(reason);
    }
    let gdtr = Gdtr {
        limit: (SIZE - 1) as u16,
        base: ADDRESS,
    };
    // SAFETY: `ADDRESS..ADDRESS + SIZE` is free conventional memory (the BIOS data area
    // ends at 0x500) that neither the Kernel nor the Multiboot information uses (checked
    // above), and paging is off.
    unsafe {
        core::ptr::copy_nonoverlapping(TABLE.as_ptr(), ADDRESS as *mut Descriptor, TABLE.len())
    };
    // SAFETY: the new table is flat like GRUB's, so every address stays valid. The far
    // return pops the two dwords pushed just before it, leaving the stack as it was.
    unsafe {
        asm!(
            "lgdt [{gdtr}]",
            "mov ds, {data:x}",
            "mov es, {data:x}",
            "mov fs, {data:x}",
            "mov gs, {data:x}",
            "mov ss, {stack:x}",
            // A far return is the only way to reload CS: pop EIP, then CS.
            "push {code}",
            "lea {next}, [2f]",
            "push {next}",
            "retf",
            "2:",
            gdtr = in(reg) &gdtr,
            data = in(reg) KERNEL_DATA as u32,
            stack = in(reg) KERNEL_STACK as u32,
            code = const KERNEL_CODE,
            next = out(reg) _,
            options(preserves_flags),
        )
    };
    Ok(())
}

/// Reads the GDTR.
#[cfg_attr(not(test), allow(dead_code))] // for the Shell's `gdt` command (#27)
pub fn sgdt() -> Gdtr {
    let mut gdtr = Gdtr { limit: 0, base: 0 };
    // SAFETY: `sgdt` only stores the GDTR into `gdtr`.
    unsafe { asm!("sgdt [{}]", in(reg) &mut gdtr, options(nostack, preserves_flags)) };
    gdtr
}

/// The descriptors of the table the CPU uses now, read through the GDTR.
#[cfg_attr(not(test), allow(dead_code))] // for the Shell's `gdt` command (#27)
pub fn entries() -> impl Iterator<Item = Descriptor> {
    let Gdtr { limit, base } = sgdt();
    let table = base as *const Descriptor;
    (0..(limit as usize + 1) / size_of::<Descriptor>()).map(move |i| {
        // SAFETY: the GDTR covers `limit + 1` readable bytes at `base` (identity
        // mapped, paging is off); GRUB's table may not be 8-byte aligned.
        unsafe { table.add(i).read_unaligned() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Base 0, limit 0xFFFFF, flags 0xC, and the access byte at bits 40-47.
    fn flat(access: u64) -> u64 {
        0x00CF_0000_0000_FFFF | access << 40
    }

    #[test_case]
    fn each_row_encodes_to_its_known_descriptor() {
        let expected = [
            0,
            flat(0x9A),
            flat(0x92),
            flat(0x92),
            flat(0xFA),
            flat(0xF2),
            flat(0xF2),
        ];
        assert_eq!(TABLE.len(), expected.len());
        for (row, value) in TABLE.iter().zip(expected) {
            assert_eq!(row.0, value);
        }
    }

    #[test_case]
    fn a_descriptor_decodes_what_it_encodes() {
        let d = Descriptor::new(0x1234_5678, 0xA_BCDE, 0xF2, 0x4);
        assert_eq!(d.0, 0x124A_F234_5678_BCDE);
        assert_eq!(d.base(), 0x1234_5678);
        assert_eq!(d.limit(), 0xA_BCDE);
        assert_eq!(d.access(), 0xF2);
        assert_eq!(d.flags(), 0x4);
        assert_eq!(d.dpl(), 3);
    }

    #[test_case]
    fn selectors_index_their_rows_with_their_ring() {
        let selectors = [
            (KERNEL_CODE, 0x08, KERNEL_CODE_ACCESS),
            (KERNEL_DATA, 0x10, KERNEL_DATA_ACCESS),
            (KERNEL_STACK, 0x18, KERNEL_DATA_ACCESS),
            (USER_CODE, 0x23, USER_CODE_ACCESS),
            (USER_DATA, 0x2B, USER_DATA_ACCESS),
            (USER_STACK, 0x33, USER_DATA_ACCESS),
        ];
        for (selector, value, access) in selectors {
            let row = TABLE[selector as usize >> 3];
            assert_eq!(selector, value);
            assert_eq!(row.access(), access);
            assert_eq!(row.dpl() as u16, selector & 0b11);
        }
    }

    #[test_case]
    fn the_gdtr_points_at_the_table_at_0x800() {
        // kmain called `init` before the tests ran.
        let Gdtr { limit, base } = sgdt();
        assert_eq!(base, 0x800);
        assert_eq!(limit as usize, TABLE.len() * 8 - 1);
    }

    #[test_case]
    fn the_live_table_matches_the_source_table() {
        let mut count = 0;
        for (live, row) in entries().zip(TABLE) {
            // Loading a segment register sets the accessed bit (bit 0 of the access byte).
            assert_eq!(live.0 & !(1 << 40), row.0);
            count += 1;
        }
        assert_eq!(count, TABLE.len());
    }

    #[test_case]
    fn segment_registers_hold_the_kernel_selectors() {
        let (cs, ds, es, fs, gs, ss): (u16, u16, u16, u16, u16, u16);
        // SAFETY: only copies the segment registers into general-purpose ones.
        unsafe {
            asm!(
                "mov {:x}, cs", "mov {:x}, ds", "mov {:x}, es",
                "mov {:x}, fs", "mov {:x}, gs", "mov {:x}, ss",
                out(reg) cs, out(reg) ds, out(reg) es,
                out(reg) fs, out(reg) gs, out(reg) ss,
                options(nomem, nostack, preserves_flags),
            )
        };
        assert_eq!(cs, KERNEL_CODE);
        assert_eq!([ds, es, fs, gs], [KERNEL_DATA; 4]);
        assert_eq!(ss, KERNEL_STACK);
    }

    #[test_case]
    fn the_table_must_not_overwrite_the_multiboot_info_or_the_kernel() {
        assert!(overlaps(&(0..10), &(9..20)));
        assert!(overlaps(&(5..6), &(0..10)));
        assert!(!overlaps(&(0..10), &(10..20)));
        assert!(!overlaps(&(10..20), &(0..10)));

        let (start, end) = (ADDRESS, ADDRESS + SIZE);
        let info = |at| conflict(start..end, at);
        let message = Some("kfs: the GDT at 0x800 would overwrite the Multiboot info");
        assert_eq!(info(start), message);
        assert_eq!(info(end - 1), message);
        assert_eq!(info(start - MULTIBOOT_INFO_SIZE + 1), message);
        assert_eq!(info(start - MULTIBOOT_INFO_SIZE), None);
        assert_eq!(info(end), None);
        assert_eq!(info(u32::MAX), None);

        let kernel = Some("kfs: the GDT at 0x800 would overwrite the Kernel");
        assert_eq!(conflict(KERNEL_START - 8..KERNEL_START + 8, 0x9500), kernel);
        assert_eq!(conflict(KERNEL_START - SIZE..KERNEL_START, 0x9500), None);
    }
}
