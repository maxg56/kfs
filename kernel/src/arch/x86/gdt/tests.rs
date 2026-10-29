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
