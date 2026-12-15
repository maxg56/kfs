//! The keyboard is an IRQ1 producer and a `kmain` loop consumer around a lock-free
//! [`KeyQueue`]. [`init`] registers the IRQ1 callback, which calls [`poll`]: it reads the
//! controller and [`feed`]s the byte to the decoder, which pushes the key it completes.
//! The loop takes keys with [`next_key`] and never sees a port.

use core::cell::UnsafeCell;

use crate::arch::x86::port::inb;
use crate::arch::x86::without_interrupts;
use crate::interrupts::{self, InterruptFrame};

mod decoder;
mod layout;
mod queue;

pub use decoder::Decoder;
pub use layout::Layout;
#[cfg(test)]
pub use layout::{FR_AZERTY, US_QWERTY};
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

// SAFETY: only `feed` touches `decoder` or pushes, only `next_key` and `has_key` pop or read
// the queue's head, and they run in two fixed contexts that never share a role. IRQ1 is
// `poll`'s only caller (through its callback, `on_irq`), and `poll` is `feed`'s only caller
// outside tests; an interrupt gate clears IF, so IRQ1 can't interrupt itself, and the one
// CPU runs one callback at a time. `next_key` and `has_key` are called only from the `kmain`
// loop's context, one call at a time: the loop itself (`next_key` there, `has_key` from
// `input::idle`'s sleep check) and `input::get_line`, which runs inside a Shell command
// that `dispatch` called after `next_key` returned, so it never overlaps the loop's own
// call. No interrupt callback calls them. (A Signal callback runs inside `idle`, between two
// calls; `get_line`'s doc forbids it there, and even then the calls would nest, not overlap.)
// So the decoder has one user and the queue one producer and one consumer: a slot
// belongs to the producer from the consumer's Release store of `head` that frees it to the
// producer's Release store of `tail` that publishes it, and to the consumer from there on;
// each side Acquire-loads the other's index before touching one. The consumer is itself
// interrupted by the producer, which is fine: the indexes are atomics and the producer
// never touches what the consumer is reading. The one thing the loop changes for the
// decoder, the layout (`set_layout`), is an atomic index the decoder loads for each scancode;
// no write ever reaches the decoder from the loop.
unsafe impl Sync for Keyboard {}

static KEYBOARD: Keyboard = Keyboard {
    decoder: UnsafeCell::new(Decoder::following_active()),
    keys: KeyQueue::new(),
};

/// Reads before `init` gives up emptying the output buffer: more than any real backlog.
const FLUSH_LIMIT: usize = 16;

/// Makes IRQ1 the producer: empties the controller's output buffer, then registers
/// [`on_irq`] and unmasks the line. Call it once, before interrupts are enabled.
///
/// IRQ1 is edge-triggered: a byte already waiting (a key hit during boot, a release from
/// the GRUB menu) keeps the line high, and `pic::init` reset the PIC's edge detection, so
/// no edge would ever come and the keyboard would stay dead. The flush runs with
/// interrupts off and before the unmask: a byte arriving after it raises an edge the
/// masked PIC latches, and the unmask delivers it.
pub fn init() {
    without_interrupts(|| {
        for _ in 0..FLUSH_LIMIT {
            // SAFETY: reading the 8042 status has no side effect.
            if unsafe { inb(STATUS_PORT) } & OUTPUT_FULL == 0 {
                break;
            }
            // SAFETY: the status says a byte is waiting on the data port; reading it
            // consumes it, and the Kernel has no consumer of it yet.
            unsafe { inb(DATA_PORT) };
        }
        interrupts::register(1, on_irq);
    });
}

/// The IRQ1 callback. Takes no lock and prints nothing.
fn on_irq(_: &mut InterruptFrame) {
    poll();
}

/// Reads a waiting byte from the PS/2 controller, if any, and [`feed`]s it. Takes no lock
/// and prints nothing; never blocks. Its one caller is the IRQ1 callback (see `Keyboard`).
fn poll() {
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
    feed(byte);
}

/// Decodes one scancode byte and pushes the key it completes; a key that finds the queue
/// full is dropped. The part of [`poll`] that needs no port, so tests drive it from a
/// callback fired by `int 0x21`. Takes no lock and prints nothing.
fn feed(byte: u8) {
    // SAFETY: `feed` runs in one context at a time, IRQ1's (see `Keyboard`), so this is the
    // only reference to the decoder.
    let decoder = unsafe { &mut *KEYBOARD.decoder.get() };
    if let Some(key) = decoder.feed(byte) {
        KEYBOARD.keys.push(key);
    }
}

/// Makes the layout called `name` (`us` or `fr`) the one the decoder types through, from the
/// next scancode on, and returns `false` for any other name. Only an atomic index changes:
/// the IRQ1 context loads it for each scancode and the decoder is never written from here.
pub fn set_layout(name: &str) -> bool {
    layout::set_active(name)
}

/// The short name (`us` or `fr`) of the layout the keyboard types through now.
pub fn layout_name() -> &'static str {
    layout::active().name
}

/// The oldest key the IRQ1 callback queued, or `None` if there is none. Never blocks.
/// Only the `kmain` loop's context calls it: the loop and `input::get_line`, never an interrupt callback.
pub fn next_key() -> Option<Key> {
    KEYBOARD.keys.pop()
}

/// Whether [`next_key`] would return a key now: what the loop checks, with interrupts off,
/// before it waits. Only the `kmain` loop's context calls it (`input::work_pending`).
pub fn has_key() -> bool {
    !KEYBOARD.keys.is_empty()
}

#[cfg(test)]
mod tests;
