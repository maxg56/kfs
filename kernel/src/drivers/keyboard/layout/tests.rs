use super::*;

#[test_case]
fn every_us_entry_is_printable_ascii_or_unused() {
    assert_eq!(US_QWERTY.plain.len(), 0x3A);
    assert_eq!(US_QWERTY.shifted.len(), 0x3A);
    for scancode in 0..=0x39 {
        for shift in [false, true] {
            if let Some(c) = US_QWERTY.translate(scancode, shift, false) {
                assert!(c.is_ascii_graphic() || c == ' ');
            }
        }
    }
    assert_eq!(US_QWERTY.translate(0x0B, false, true), None);
}

#[test_case]
fn the_azerty_tables_reach_the_102nd_key() {
    for table in [FR_AZERTY.plain, FR_AZERTY.shifted, FR_AZERTY.altgr] {
        assert_eq!(table.len(), 0x57);
    }
    assert_eq!(FR_AZERTY.translate(0x56, false, false), Some('<'));
    assert_eq!(FR_AZERTY.translate(0x56, true, false), Some('>'));
    assert_eq!(FR_AZERTY.translate(0x57, false, false), None);
}

#[test_case]
fn azerty_swaps_the_letters_and_needs_shift_for_digits() {
    let plain = |code| FR_AZERTY.translate(code, false, false);
    let shifted = |code| FR_AZERTY.translate(code, true, false);
    // The scancodes of QWERTY's Q, W, A, Z and M.
    assert_eq!(plain(0x10), Some('a'));
    assert_eq!(plain(0x11), Some('z'));
    assert_eq!(plain(0x1E), Some('q'));
    assert_eq!(plain(0x2C), Some('w'));
    assert_eq!(plain(0x27), Some('m'));
    assert_eq!(shifted(0x10), Some('A'));
    assert_eq!(shifted(0x27), Some('M'));
    assert_eq!(plain(0x32), Some(','));
    let row: [char; 12] = ['&', 'é', '"', '\'', '(', '-', 'è', '_', 'ç', 'à', ')', '='];
    let digits: [char; 12] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '°', '+'];
    for (i, (p, s)) in row.into_iter().zip(digits).enumerate() {
        assert_eq!(plain(0x02 + i as u8), Some(p));
        assert_eq!(shifted(0x02 + i as u8), Some(s));
    }
}

#[test_case]
fn azerty_altgr_gives_the_symbols_and_wins_over_shift() {
    let altgr = |code| FR_AZERTY.translate(code, false, true);
    let symbols = ['~', '#', '{', '[', '|', '`', '\\', '^', '@', ']', '}'];
    for (i, c) in symbols.into_iter().enumerate() {
        assert_eq!(altgr(0x03 + i as u8), Some(c));
    }
    assert_eq!(FR_AZERTY.translate(0x0B, true, true), Some('@'));
    assert_eq!(altgr(0x10), None);
    assert_eq!(altgr(0x02), None);
}

#[test_case]
fn azerty_has_the_other_french_keys_and_dead_keys_type_themselves() {
    let plain = |code| FR_AZERTY.translate(code, false, false);
    let shifted = |code| FR_AZERTY.translate(code, true, false);
    assert_eq!((plain(0x1A), shifted(0x1A)), (Some('^'), Some('¨')));
    assert_eq!((plain(0x1B), shifted(0x1B)), (Some('$'), Some('£')));
    assert_eq!((plain(0x28), shifted(0x28)), (Some('ù'), Some('%')));
    assert_eq!((plain(0x29), shifted(0x29)), (Some('²'), None));
    assert_eq!((plain(0x2B), shifted(0x2B)), (Some('*'), Some('µ')));
    assert_eq!((plain(0x33), shifted(0x33)), (Some(';'), Some('.')));
    assert_eq!((plain(0x34), shifted(0x34)), (Some(':'), Some('/')));
    assert_eq!((plain(0x35), shifted(0x35)), (Some('!'), Some('§')));
    assert_eq!(plain(0x39), Some(' '));
}

#[test_case]
fn set_active_switches_by_name_and_refuses_an_unknown_one() {
    assert!(set_active("fr"));
    assert_eq!(active().name, "fr");
    assert!(!set_active("de"));
    assert_eq!(active().name, "fr");
    assert!(set_active("us"));
    assert_eq!(active().name, "us");
}
