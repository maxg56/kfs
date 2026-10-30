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
fn paging_is_on_with_the_boot_stubs_page_directory() {
    assert_eq!(cr0() & (CR0_PG | CR0_WP), CR0_PG | CR0_WP);
    assert_eq!(cr3(), boot_directory());
}

#[test_case]
fn the_image_is_loaded_at_1_mib_and_ends_below_4_mib() {
    let image = kernel_image();
    assert_eq!(image.start, 0x10_0000);
    assert!(image.start < image.end && image.end <= 0x40_0000);
    assert!(image.contains(&boot_directory()));
}
