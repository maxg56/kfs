//! PS/2 keyboard: turns scancodes (set 1) into [`Key`] events.
//!
//! Everything else asks [`next_key`] for the next event and never sees a port, so
//! KFS-4 can feed the [`Decoder`] from IRQ1 instead of polling without touching callers.

use crate::arch::x86::port::inb;
use crate::sync::SpinLock;

/// PS/2 controller status port; bit 0 says the output buffer holds a byte.
const STATUS_PORT: u16 = 0x64;
/// PS/2 controller data port.
const DATA_PORT: u16 = 0x60;
const OUTPUT_FULL: u8 = 1;
/// Status bit: the waiting byte comes from the auxiliary device (a PS/2 mouse), not the keyboard.
const FROM_AUX: u8 = 0x20;

/// A key press, with the layout and Shift already applied. Releases are never reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A printable ASCII character.
    Char(char),
    Enter,
    Backspace,
    PageUp,
    PageDown,
    /// F1 to F4 and F12, by number.
    Function(u8),
}

/// The scancode prefix of extended keys such as PgUp and PgDn.
const EXTENDED: u8 = 0xE0;
const RELEASE_BIT: u8 = 0x80;
const LEFT_SHIFT: u8 = 0x2A;
const RIGHT_SHIFT: u8 = 0x36;
const ENTER: u8 = 0x1C;
const BACKSPACE: u8 = 0x0E;
const F1: u8 = 0x3B;
const F4: u8 = 0x3E;
const F12: u8 = 0x58;
const PAGE_UP: u8 = 0x49;
const PAGE_DOWN: u8 = 0x51;

/// A layout: for each scancode below its length, the character without and with Shift,
/// or 0 for a key that types none. A new layout (e.g. AZERTY) is another pair of tables.
pub struct Layout {
    plain: &'static [u8],
    shifted: &'static [u8],
}

impl Layout {
    fn translate(&self, scancode: u8, shift: bool) -> Option<char> {
        let table = if shift { self.shifted } else { self.plain };
        match table.get(scancode as usize) {
            Some(&byte) if byte != 0 => Some(byte as char),
            _ => None,
        }
    }
}

/// US QWERTY, indexed by scancode: 0x00 is unused, 0x02 is `1`, 0x39 is Space.
pub const US_QWERTY: Layout = Layout {
    plain: b"\0\x001234567890-=\0\0qwertyuiop[]\0\0asdfghjkl;'`\0\\zxcvbnm,./\0\0\0 ",
    shifted: b"\0\0!@#$%^&*()_+\0\0QWERTYUIOP{}\0\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0\0\0 ",
};

/// Scancode state: which Shift keys are down and whether an `0xE0` prefix came first.
pub struct Decoder {
    layout: &'static Layout,
    left_shift: bool,
    right_shift: bool,
    extended: bool,
}

impl Decoder {
    pub const fn new(layout: &'static Layout) -> Self {
        Self {
            layout,
            left_shift: false,
            right_shift: false,
            extended: false,
        }
    }

    /// Consumes one scancode byte; returns the key it completes, if it is a press of one we know.
    pub fn feed(&mut self, scancode: u8) -> Option<Key> {
        if scancode == EXTENDED {
            self.extended = true;
            return None;
        }
        let extended = core::mem::replace(&mut self.extended, false);
        let released = scancode & RELEASE_BIT != 0;
        let code = scancode & !RELEASE_BIT;
        if extended {
            // Extended keys never touch Shift: the `E0 2A` of some keys is not Shift.
            return match (released, code) {
                (false, PAGE_UP) => Some(Key::PageUp),
                (false, PAGE_DOWN) => Some(Key::PageDown),
                _ => None,
            };
        }
        match code {
            LEFT_SHIFT => self.left_shift = !released,
            RIGHT_SHIFT => self.right_shift = !released,
            _ if released => {}
            ENTER => return Some(Key::Enter),
            BACKSPACE => return Some(Key::Backspace),
            F1..=F4 => return Some(Key::Function(code - F1 + 1)),
            F12 => return Some(Key::Function(12)),
            _ => {
                return self
                    .layout
                    .translate(code, self.left_shift || self.right_shift)
                    .map(Key::Char);
            }
        }
        None
    }
}

static DECODER: SpinLock<Decoder> = SpinLock::new(Decoder::new(&US_QWERTY));

/// The next key press, or `None` if the keyboard has nothing new. Never blocks.
pub fn next_key() -> Option<Key> {
    // SAFETY: 0x64 is the PS/2 controller's status port; reading it has no side effect.
    let status = unsafe { inb(STATUS_PORT) };
    if status & OUTPUT_FULL == 0 {
        return None;
    }
    // SAFETY: the status says a byte is waiting on the PS/2 data port; reading it consumes it.
    let byte = unsafe { inb(DATA_PORT) };
    // Mouse packets share the data port; they are no scancodes.
    if status & FROM_AUX != 0 {
        return None;
    }
    DECODER.lock().feed(byte)
}

#[cfg(test)]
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
