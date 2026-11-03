//! The Kernel's own GDT, at the physical address `0x800` the subject requires (see
//! docs/adr/0004-gdt-at-0x800.md).
//!
//! Flat model: every segment spans the whole 4 GiB from base 0; protection comes from
//! paging (KFS-3). The segments only differ by privilege level and code/data type.

mod descriptor;
mod guard;

use core::arch::asm;
pub use descriptor::Descriptor;
use descriptor::{
    FLAT_LIMIT, GRANULARITY_32, KERNEL_CODE_ACCESS, KERNEL_DATA_ACCESS, USER_CODE_ACCESS,
    USER_DATA_ACCESS,
};
use guard::conflict;

const ADDRESS: u32 = 0x800;

/// Selector of the Kernel code segment: index 1 of [`TABLE`], ring 0.
pub const KERNEL_CODE: u16 = 1 << 3;
/// Selector of the Kernel data segment: index 2 of [`TABLE`], ring 0.
pub const KERNEL_DATA: u16 = 2 << 3;
/// Selector of the Kernel stack segment: index 3 of [`TABLE`], ring 0.
pub const KERNEL_STACK: u16 = 3 << 3;
/// Selector of the user code segment: index 4 of [`TABLE`], requested privilege level 3.
#[cfg_attr(not(test), allow(dead_code))] // used once ring 3 exists
pub const USER_CODE: u16 = 4 << 3 | 3;
/// Selector of the user data segment: index 5 of [`TABLE`], requested privilege level 3.
#[cfg_attr(not(test), allow(dead_code))] // used once ring 3 exists
pub const USER_DATA: u16 = 5 << 3 | 3;
/// Selector of the user stack segment: index 6 of [`TABLE`], requested privilege level 3.
#[cfg_attr(not(test), allow(dead_code))] // used once ring 3 exists
pub const USER_STACK: u16 = 6 << 3 | 3;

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

const SIZE: u32 = size_of_val(TABLE) as u32;

/// The GDTR: the table's last valid byte offset and its linear address.
#[repr(C, packed)]
pub struct Gdtr {
    /// Size of the table in bytes, minus one.
    pub limit: u16,
    /// Linear address of the table's first descriptor.
    pub base: u32,
}

/// Copies the table to [`ADDRESS`], loads it and reloads every segment register:
/// `CS` with [`KERNEL_CODE`], `DS`/`ES`/`FS`/`GS` with [`KERNEL_DATA`], `SS` with
/// [`KERNEL_STACK`]. Refuses, with the reason, if the table would overwrite the
/// Multiboot information at `multiboot_info` or the Kernel.
///
/// # Errors
///
/// Returns a message naming the conflict, and changes nothing, if `ADDRESS..ADDRESS + SIZE`
/// overlaps the Multiboot information (`"kfs: the GDT at 0x800 would overwrite the Multiboot
/// info"`) or the Kernel (`"kfs: the GDT at 0x800 would overwrite the Kernel"`).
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
    // above), and the Boot stub maps the first 4 MiB onto themselves.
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

/// Reads the GDTR the CPU is using (`sgdt`), whichever table that is.
pub fn sgdt() -> Gdtr {
    let mut gdtr = Gdtr { limit: 0, base: 0 };
    // SAFETY: `sgdt` only stores the GDTR into `gdtr`.
    unsafe { asm!("sgdt [{}]", in(reg) &mut gdtr, options(nostack, preserves_flags)) };
    gdtr
}

/// The descriptors of the table the GDTR points at, in index order, the null one first.
pub fn entries() -> impl Iterator<Item = Descriptor> {
    let Gdtr { limit, base } = sgdt();
    let table = base as *const Descriptor;
    (0..(limit as usize + 1) / size_of::<Descriptor>()).map(move |i| {
        // SAFETY: the GDTR covers `limit + 1` readable bytes at `base`, in the identity
        // mapped first 4 MiB; GRUB's table may not be 8-byte aligned.
        unsafe { table.add(i).read_unaligned() }
    })
}

#[cfg(test)]
mod tests;
