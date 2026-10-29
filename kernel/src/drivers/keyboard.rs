//! PS/2 keyboard: turns scancodes (set 1) into [`Key`] events.
//!
//! [`poll`] is the producer: it reads the controller, decodes and pushes into a lock-free
//! [`KeyQueue`]. Everything else takes keys with [`next_key`] and never sees a port, so
//! KFS-4 can call [`poll`] from IRQ1 instead of the `kmain` loop without touching callers.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::arch::x86::port::inb;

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
    Tab,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// F1 to F4 and F12, by number.
    Function(u8),
}

/// The scancode prefix of extended keys such as PgUp, PgDn and the arrows; without it,
/// the same codes are the numeric keypad's, which types nothing.
const EXTENDED: u8 = 0xE0;
const RELEASE_BIT: u8 = 0x80;
const LEFT_SHIFT: u8 = 0x2A;
const RIGHT_SHIFT: u8 = 0x36;
const ENTER: u8 = 0x1C;
const BACKSPACE: u8 = 0x0E;
const TAB: u8 = 0x0F;
const F1: u8 = 0x3B;
const F4: u8 = 0x3E;
const F12: u8 = 0x58;
const PAGE_UP: u8 = 0x49;
const PAGE_DOWN: u8 = 0x51;
const HOME: u8 = 0x47;
const UP: u8 = 0x48;
const LEFT: u8 = 0x4B;
const RIGHT: u8 = 0x4D;
const END: u8 = 0x4F;
const DOWN: u8 = 0x50;
const DELETE: u8 = 0x53;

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
            if released {
                return None;
            }
            return match code {
                PAGE_UP => Some(Key::PageUp),
                PAGE_DOWN => Some(Key::PageDown),
                HOME => Some(Key::Home),
                UP => Some(Key::Up),
                LEFT => Some(Key::Left),
                RIGHT => Some(Key::Right),
                END => Some(Key::End),
                DOWN => Some(Key::Down),
                DELETE => Some(Key::Delete),
                _ => None,
            };
        }
        match code {
            LEFT_SHIFT => self.left_shift = !released,
            RIGHT_SHIFT => self.right_shift = !released,
            _ if released => {}
            ENTER => return Some(Key::Enter),
            BACKSPACE => return Some(Key::Backspace),
            TAB => return Some(Key::Tab),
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

/// How many keys the queue holds before [`KeyQueue::push`] drops them.
/// A power of two, so the wrapping counters below stay continuous `% QUEUE_SIZE`.
const QUEUE_SIZE: usize = 16;
const _: () = assert!(QUEUE_SIZE.is_power_of_two());

/// A fixed-size ring of keys for one producer and one consumer, with no lock: the
/// producer may be an interrupt handler, which must never wait for the code it interrupted.
///
/// `head` and `tail` count pops and pushes since creation (wrapping); a slot is
/// `count % QUEUE_SIZE`. Only the producer writes `tail` and only the consumer `head`.
/// It isn't `Sync` (its slots are `UnsafeCell`s): sharing one between contexts is
/// [`Keyboard`]'s job, which states who produces and who consumes.
pub struct KeyQueue {
    slots: [UnsafeCell<Key>; QUEUE_SIZE],
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl KeyQueue {
    pub const fn new() -> Self {
        Self {
            slots: [const { UnsafeCell::new(Key::Enter) }; QUEUE_SIZE],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Appends `key`; if the queue is full, drops it and returns `false`. Never blocks.
    /// Producer side only.
    pub fn push(&self, key: Key) -> bool {
        let tail = self.tail.load(Ordering::Relaxed); // only this side writes it
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) == QUEUE_SIZE {
            return false;
        }
        // SAFETY: the slot is free (the Acquire load of `head` saw the consumer move past
        // it) and stays the producer's until the Release store of `tail` below.
        unsafe { *self.slots[tail % QUEUE_SIZE].get() = key };
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    /// Takes the oldest key, or `None` if the queue is empty. Consumer side only.
    pub fn pop(&self) -> Option<Key> {
        let head = self.head.load(Ordering::Relaxed); // only this side writes it
        if self.tail.load(Ordering::Acquire) == head {
            return None;
        }
        // SAFETY: the Acquire load of `tail` saw the producer publish this slot, and it
        // won't write it again until the Release store of `head` below frees it.
        let key = unsafe { *self.slots[head % QUEUE_SIZE].get() };
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(key)
    }
}

/// The driver's state: [`poll`], the producer, owns `decoder` and pushes to `keys`;
/// [`next_key`], the consumer, pops.
struct Keyboard {
    decoder: UnsafeCell<Decoder>,
    keys: KeyQueue,
}

// SAFETY: only `poll` touches `decoder` or pushes, only `next_key` pops, and neither runs
// from two contexts at once: today there is one context (one CPU, interrupts off, no IDT);
// in KFS-4 the code enabling interrupts must make IRQ1 `poll`'s only caller and the kmain
// loop `next_key`'s. So the decoder has one user and the queue one producer and one
// consumer: a slot belongs to the producer from the consumer's Release store of `head`
// that frees it to the producer's Release store of `tail` that publishes it, and to the
// consumer from there on; each side Acquire-loads the other's index before touching one.
unsafe impl Sync for Keyboard {}

static KEYBOARD: Keyboard = Keyboard {
    decoder: UnsafeCell::new(Decoder::new(&US_QWERTY)),
    keys: KeyQueue::new(),
};

/// The producer: reads a waiting byte from the PS/2 controller, if any, and pushes the key
/// it completes. Takes no lock and prints nothing, so IRQ1 can call it (KFS-4); a key that
/// finds the queue full is dropped. Never blocks. Its one caller is the kmain loop until
/// KFS-4, IRQ1 after (see `Keyboard`).
pub fn poll() {
    // SAFETY: 0x64 is the PS/2 controller's status port; reading it has no side effect.
    let status = unsafe { inb(STATUS_PORT) };
    if status & OUTPUT_FULL == 0 {
        return;
    }
    // SAFETY: the status says a byte is waiting on the PS/2 data port; reading it consumes it.
    let byte = unsafe { inb(DATA_PORT) };
    // Mouse packets share the data port; they are no scancodes.
    if status & FROM_AUX != 0 {
        return;
    }
    // SAFETY: `poll` is the decoder's only user and never runs in two contexts at once
    // (see `Keyboard`), so this is the only reference to it.
    let decoder = unsafe { &mut *KEYBOARD.decoder.get() };
    if let Some(key) = decoder.feed(byte) {
        KEYBOARD.keys.push(key);
    }
}

/// The oldest key [`poll`] queued, or `None` if there is none. Never blocks.
pub fn next_key() -> Option<Key> {
    KEYBOARD.keys.pop()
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

#[test_case]
fn the_queue_is_fifo() {
    let queue = KeyQueue::new();
    for c in ['a', 'b', 'c'] {
        assert!(queue.push(Key::Char(c)));
    }
    assert_eq!(queue.pop(), Some(Key::Char('a')));
    assert_eq!(queue.pop(), Some(Key::Char('b')));
    assert_eq!(queue.pop(), Some(Key::Char('c')));
}

#[test_case]
fn an_empty_queue_pops_none() {
    let queue = KeyQueue::new();
    assert_eq!(queue.pop(), None);
    queue.push(Key::Enter);
    queue.pop();
    assert_eq!(queue.pop(), None);
}

#[test_case]
fn a_full_queue_drops_the_new_key() {
    let queue = KeyQueue::new();
    for n in 0..QUEUE_SIZE as u8 {
        assert!(queue.push(Key::Function(n)));
    }
    assert!(!queue.push(Key::Enter));
    for n in 0..QUEUE_SIZE as u8 {
        assert_eq!(queue.pop(), Some(Key::Function(n)));
    }
    assert_eq!(queue.pop(), None);
}

#[test_case]
fn the_queue_wraps_around_its_slots() {
    let queue = KeyQueue::new();
    // Three keys in flight while 40 go through, so both indexes pass the end several times.
    for n in 0..3 {
        queue.push(Key::Function(n));
    }
    for n in 3..43 {
        assert!(queue.push(Key::Function(n)));
        assert_eq!(queue.pop(), Some(Key::Function(n - 3)));
    }
    for n in 40..43 {
        assert_eq!(queue.pop(), Some(Key::Function(n)));
    }
    assert_eq!(queue.pop(), None);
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
