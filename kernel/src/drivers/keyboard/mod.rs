//! [`poll`] is the producer: it reads the controller, decodes and pushes into a lock-free
//! [`KeyQueue`]. Everything else takes keys with [`next_key`] and never sees a port, so
//! an IRQ1 callback can call [`poll`] instead of the `kmain` loop without touching callers.

use core::cell::UnsafeCell;

use crate::arch::x86::port::inb;

mod decoder;
mod layout;
mod queue;

pub use decoder::Decoder;
pub use layout::{Layout, US_QWERTY};
pub use queue::KeyQueue;

/// PS/2 controller status port; bit 0 says the output buffer holds a byte.
const STATUS_PORT: u16 = 0x64;
const DATA_PORT: u16 = 0x60;
const OUTPUT_FULL: u8 = 1;
/// Status bit: the waiting byte comes from the auxiliary device (a PS/2 mouse), not the keyboard.
const FROM_AUX: u8 = 0x20;

/// A key press, with the layout and Shift already applied. Releases are never reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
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

struct Keyboard {
    decoder: UnsafeCell<Decoder>,
    keys: KeyQueue,
}

// SAFETY: only `poll` touches `decoder` or pushes, only `next_key` pops, and neither runs
// from two contexts at once: today there is one context (one CPU; interrupts are on but IRQ1
// stays masked and has no callback, so only the kmain loop calls `poll` and `next_key`);
// the code that registers an IRQ1 callback must make it `poll`'s only caller (and drop the
// loop's call) and leave the kmain loop `next_key`'s. So the decoder has one user and the queue one producer and one
// consumer: a slot belongs to the producer from the consumer's Release store of `head`
// that frees it to the producer's Release store of `tail` that publishes it, and to the
// consumer from there on; each side Acquire-loads the other's index before touching one.
unsafe impl Sync for Keyboard {}

static KEYBOARD: Keyboard = Keyboard {
    decoder: UnsafeCell::new(Decoder::new(&US_QWERTY)),
    keys: KeyQueue::new(),
};

/// The producer: reads a waiting byte from the PS/2 controller, if any, and pushes the key
/// it completes. Takes no lock and prints nothing, so an IRQ1 callback can call it; a key
/// that finds the queue full is dropped. Never blocks. Its one caller is the kmain loop until
/// the keyboard moves to IRQ1, that callback after (see `Keyboard`).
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
