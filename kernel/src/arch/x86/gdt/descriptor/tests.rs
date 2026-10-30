use super::*;

#[test_case]
fn a_descriptor_decodes_what_it_encodes() {
    let d = Descriptor::new(0x1234_5678, 0xA_BCDE, 0xF2, 0x4);
    assert_eq!(d.0, 0x124A_F234_5678_BCDE);
    assert_eq!(d.base(), 0x1234_5678);
    assert_eq!(d.limit(), 0xA_BCDE);
    assert_eq!(d.access(), 0xF2);
    assert_eq!(d.flags(), 0x4);
    assert_eq!(d.dpl(), 3);
    assert!(d.present());
    // The same descriptor with P cleared, and the null one.
    assert!(!Descriptor::new(0x1234_5678, 0xA_BCDE, 0x72, 0x4).present());
    assert!(!Descriptor::NULL.present());
}
