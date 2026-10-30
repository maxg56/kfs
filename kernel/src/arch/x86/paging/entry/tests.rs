use super::*;

#[test_case]
fn each_flag_encodes_to_its_bit_and_decodes_back() {
    for (flag, bit) in [
        (PRESENT, 0),
        (WRITABLE, 1),
        (USER, 2),
        (ACCESSED, 5),
        (DIRTY, 6),
    ] {
        assert_eq!(flag, 1 << bit);
        let entry = Entry::new(0x0012_3000, flag);
        assert_eq!(entry.0, 0x0012_3000 | flag | PRESENT);
        assert_eq!(entry.flags() & flag, flag);
    }
    let entry = Entry::new(0xFFFF_F000, WRITABLE | USER);
    assert_eq!(entry.0, 0xFFFF_F007);
    assert_eq!((entry.addr(), entry.flags()), (0xFFFF_F000, 0b111));
    assert!(entry.present() && !Entry(WRITABLE).present());
    // Low address bits never leak into the flags.
    assert_eq!(Entry::new(0x1FFF, 0), Entry(0x1001));
}
