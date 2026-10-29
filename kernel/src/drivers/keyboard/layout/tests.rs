use super::*;

#[test_case]
fn every_table_entry_is_printable_ascii_or_unused() {
    assert_eq!(US_QWERTY.plain.len(), 0x3A);
    assert_eq!(US_QWERTY.shifted.len(), 0x3A);
    for scancode in 0..=0x39 {
        for shift in [false, true] {
            if let Some(c) = US_QWERTY.translate(scancode, shift) {
                assert!(c.is_ascii_graphic() || c == ' ');
            }
        }
    }
}
