use super::*;
use crate::arch::x86::{CR0_PG, CR0_WP, cr0, cr3};

static A_STATIC: u8 = 0;

#[test_case]
fn the_kernel_runs_in_the_higher_half() {
    assert!(crate::kmain as *const () as usize >= KERNEL_VMA as usize);
    assert!(&raw const A_STATIC as usize >= KERNEL_VMA as usize);
    assert!(crate::arch::x86::esp() >= KERNEL_VMA as usize);
}

#[test_case]
fn paging_is_on_and_the_boot_stubs_page_directory_is_left() {
    assert_eq!(cr0() & (CR0_PG | CR0_WP), CR0_PG | CR0_WP);
    assert_ne!(cr3(), boot_directory());
}

#[test_case]
fn the_image_is_loaded_at_1_mib_and_ends_below_4_mib() {
    let image = kernel_image();
    assert_eq!(image.start, 0x10_0000);
    assert!(image.start < image.end && image.end <= 0x40_0000);
    assert!(image.contains(&boot_directory()));
}

#[test_case]
fn with_identity_reads_only_conventional_memory() {
    // The GDT the Kernel copied to 0x800 starts with its null descriptor.
    assert_eq!(with_identity(0x800, 8, |b| b == [0; 8]), Some(true));
    assert_eq!(with_identity(CONVENTIONAL_END - 1, 1, |b| b.len()), Some(1));
    // Null, the VGA buffer, the Kernel image, past 4 GiB.
    assert_eq!(with_identity(0, 1, |_| ()), None);
    assert_eq!(with_identity(CONVENTIONAL_END - 1, 2, |_| ()), None);
    assert_eq!(with_identity(0xB_8000, 2, |_| ()), None);
    assert_eq!(with_identity(kernel_image().start, 4, |_| ()), None);
    assert_eq!(with_identity(u32::MAX, 2, |_| ()), None);
}

#[test_case]
fn the_symbol_table_lies_in_the_image() {
    let table = symbol_table();
    let start = table.as_ptr() as u32 - KERNEL_VMA;
    assert!(start + table.len() as u32 <= kernel_image().end);
}
