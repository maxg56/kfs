use super::super::{ADDRESS, SIZE};
use super::*;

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
    let image = kernel_image();
    assert_eq!(conflict(image.start - 8..image.start + 8, 0x9500), kernel);
    assert_eq!(conflict(image.end - 8..image.end + 8, 0x9500), kernel);
    assert_eq!(conflict(image.start - SIZE..image.start, 0x9500), None);
    assert_eq!(conflict(image.end..image.end + SIZE, 0x9500), None);
}
