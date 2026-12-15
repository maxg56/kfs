use super::*;
use crate::drivers::keyboard::{FR_AZERTY, US_QWERTY};

fn feed_all(scancodes: &[u8]) -> [Option<Key>; 8] {
    let mut decoder = Decoder::new(&US_QWERTY);
    let mut keys = [None; 8];
    for (key, &scancode) in keys.iter_mut().zip(scancodes) {
        *key = decoder.feed(scancode);
    }
    keys
}

#[test_case]
fn letters_and_digits_translate_without_shift() {
    let keys = feed_all(&[0x1E, 0x02, 0x39, 0x35]);
    assert_eq!(
        keys[..4],
        [
            Some(Key::Char('a')),
            Some(Key::Char('1')),
            Some(Key::Char(' ')),
            Some(Key::Char('/'))
        ]
    );
}

#[test_case]
fn shift_gives_capitals_and_symbols_until_released() {
    // LShift down, a, 1, LShift up, a, RShift down, `, RShift up
    let keys = feed_all(&[0x2A, 0x1E, 0x02, 0xAA, 0x1E, 0x36, 0x29, 0xB6]);
    assert_eq!(keys[1], Some(Key::Char('A')));
    assert_eq!(keys[2], Some(Key::Char('!')));
    assert_eq!(keys[4], Some(Key::Char('a')));
    assert_eq!(keys[6], Some(Key::Char('~')));
}

#[test_case]
fn releases_and_unknown_scancodes_produce_nothing() {
    let keys = feed_all(&[0x9E, 0x01, 0x57, 0x3A]);
    assert_eq!(keys[..4], [None; 4]);
}

#[test_case]
fn enter_and_backspace_translate_on_press_only() {
    let keys = feed_all(&[0x1C, 0x9C, 0x0E, 0x8E]);
    assert_eq!(
        keys[..4],
        [Some(Key::Enter), None, Some(Key::Backspace), None]
    );
}

#[test_case]
fn page_keys_need_the_extended_prefix() {
    let keys = feed_all(&[0xE0, 0x49, 0xE0, 0x51, 0xE0, 0xC9, 0x49]);
    assert_eq!(
        keys[..4],
        [None, Some(Key::PageUp), None, Some(Key::PageDown)]
    );
    assert_eq!(keys[5], None);
    assert_eq!(keys[6], None); // keypad 9, not PgUp, and no layout entry
}

#[test_case]
fn function_keys_f1_to_f4() {
    let keys = feed_all(&[0x3B, 0x3C, 0x3D, 0x3E, 0x3F]);
    assert_eq!(
        keys[..5],
        [
            Some(Key::Function(1)),
            Some(Key::Function(2)),
            Some(Key::Function(3)),
            Some(Key::Function(4)),
            None
        ]
    );
}

#[test_case]
fn f12_is_function_12_on_press_only() {
    let keys = feed_all(&[0x58, 0xD8]);
    assert_eq!(keys[..2], [Some(Key::Function(12)), None]);
}

#[test_case]
fn an_extended_shift_does_not_latch_shift() {
    let keys = feed_all(&[0xE0, 0x2A, 0x1E]);
    assert_eq!(keys[2], Some(Key::Char('a')));
}

#[test_case]
fn editing_keys_need_the_extended_prefix_and_report_presses_only() {
    let keys = feed_all(&[0xE0, 0x4B, 0xE0, 0x4D, 0xE0, 0x48, 0xE0, 0x50]);
    assert_eq!(
        keys,
        [
            None,
            Some(Key::Left),
            None,
            Some(Key::Right),
            None,
            Some(Key::Up),
            None,
            Some(Key::Down)
        ]
    );
    let keys = feed_all(&[0xE0, 0x47, 0xE0, 0x4F, 0xE0, 0x53, 0xE0, 0xCB]);
    assert_eq!(keys[1], Some(Key::Home));
    assert_eq!(keys[3], Some(Key::End));
    assert_eq!(keys[5], Some(Key::Delete));
    assert_eq!(keys[7], None); // Left released
}

#[test_case]
fn keypad_codes_without_the_prefix_produce_nothing() {
    let keys = feed_all(&[0x4B, 0x4D, 0x48, 0x50, 0x47, 0x4F, 0x53]);
    assert_eq!(keys, [None; 8]);
}

#[test_case]
fn tab_translates_on_press_only() {
    let keys = feed_all(&[0x0F, 0x8F]);
    assert_eq!(keys[..2], [Some(Key::Tab), None]);
}

fn feed_azerty(scancodes: &[u8]) -> [Option<Key>; 8] {
    let mut decoder = Decoder::new(&FR_AZERTY);
    let mut keys = [None; 8];
    for (key, &scancode) in keys.iter_mut().zip(scancodes) {
        *key = decoder.feed(scancode);
    }
    keys
}

#[test_case]
fn altgr_with_zero_gives_an_at_sign_in_azerty() {
    // E0 38 down, 0, E0 B8 up, 0
    let keys = feed_azerty(&[0xE0, 0x38, 0x0B, 0xE0, 0xB8, 0x0B]);
    assert_eq!(keys[2], Some(Key::Char('@')));
    assert_eq!(keys[5], Some(Key::Char('à')));
    assert_eq!(keys[1], None);
    assert_eq!(keys[4], None);
}

#[test_case]
fn left_alt_is_not_altgr() {
    let keys = feed_azerty(&[0x38, 0x0B, 0xB8, 0x0B]);
    assert_eq!(keys[1], Some(Key::Char('à')));
    assert_eq!(keys[3], Some(Key::Char('à')));
}

#[test_case]
fn altgr_with_a_key_that_has_no_altgr_character_gives_nothing() {
    let keys = feed_azerty(&[0xE0, 0x38, 0x10, 0x1C, 0xE0, 0xB8, 0x10]);
    assert_eq!(keys[2], None);
    assert_eq!(keys[3], Some(Key::Enter));
    assert_eq!(keys[6], Some(Key::Char('a')));
}

#[test_case]
fn a_fake_shift_and_the_extended_keys_work_around_altgr() {
    // AltGr held: the fake shift of a Delete changes nothing, Left still moves, 0 is still @.
    let keys = feed_azerty(&[0xE0, 0x38, 0xE0, 0x2A, 0xE0, 0x4B, 0x0B]);
    assert_eq!(keys[3], None);
    assert_eq!(keys[5], Some(Key::Left));
    assert_eq!(keys[6], Some(Key::Char('@')));
}

#[test_case]
fn the_102nd_key_and_shift_in_azerty() {
    // < , Shift down, >, Shift up, then the digit row: 1 is & plain and 1 with Shift
    let keys = feed_azerty(&[0x56, 0x2A, 0x56, 0xAA, 0x02, 0x2A, 0x02]);
    assert_eq!(keys[0], Some(Key::Char('<')));
    assert_eq!(keys[2], Some(Key::Char('>')));
    assert_eq!(keys[4], Some(Key::Char('&')));
    assert_eq!(keys[6], Some(Key::Char('1')));
}

#[test_case]
fn altgr_types_nothing_in_us_qwerty() {
    let keys = feed_all(&[0xE0, 0x38, 0x0B, 0xE0, 0xB8, 0x0B]);
    assert_eq!(keys[2], None);
    assert_eq!(keys[5], Some(Key::Char('0')));
}
