//! The PIT (8253/8254) on IRQ0: channel 0 in mode 3 raises an IRQ [`HZ`] times a second and
//! its callback counts them as Ticks. The divisor and the command byte are plain, tested
//! values; only the port writes are `unsafe`.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::arch::x86::port::outb;
use crate::interrupts::{self, InterruptFrame};

/// Ticks per second.
pub const HZ: u32 = 100;
/// The PIT's input clock in Hz (a fifth of the 14.318 MHz NTSC crystal, 1193181.67 rounded).
const INPUT_HZ: u32 = 1_193_182;
/// The IRQ channel 0 raises.
const IRQ: u8 = 0;
/// Channel 0's data port: the divisor goes here, low byte then high byte.
const CHANNEL0: u16 = 0x40;
/// The command port.
const COMMAND_PORT: u16 = 0x43;
/// Command: channel 0 (bits 7-6 = 00), low byte then high byte (5-4 = 11), mode 3 square
/// wave (3-1 = 011), binary counting (0 = 0).
const COMMAND: u8 = 0b0011_0110;

/// Ticks since [`init`]; only the IRQ0 callback writes it.
static TICKS: AtomicU32 = AtomicU32::new(0);
/// How often the Signal hook ran, to see it in tests.
#[cfg(test)]
static HOOK_CALLS: AtomicU32 = AtomicU32::new(0);

/// The counter's reload value for `hz` interrupts a second: the input clock divided by it,
/// clamped to what 16 bits hold. 0 stands for 65536 (the slowest, about 18 Hz).
fn divisor(hz: u32) -> u16 {
    if hz == 0 {
        return 0;
    }
    match INPUT_HZ / hz {
        0 => 1,
        d => u16::try_from(d).unwrap_or(0),
    }
}

/// The Tick count so far: it wraps after 2^32 Ticks (about 497 days at 100 Hz).
#[cfg_attr(not(test), allow(dead_code))] // the scheduled Signals (KFS-4) read it
pub fn ticks() -> u32 {
    TICKS.load(Ordering::Relaxed)
}

/// Programs channel 0 for [`HZ`] and registers the IRQ0 callback, which unmasks the IRQ.
/// Interrupts stay as they were: the Ticks start once they are on.
pub fn init() {
    let [low, high] = divisor(HZ).to_le_bytes();
    // SAFETY: ports 0x43 and 0x40 are the PIT's, which every PC has; this is the documented
    // sequence (command, then the divisor's two bytes) and the IRQ is masked until the
    // callback exists.
    unsafe {
        outb(COMMAND_PORT, COMMAND);
        outb(CHANNEL0, low);
        outb(CHANNEL0, high);
    }
    interrupts::register(IRQ, on_irq);
}

/// IRQ0's callback: counts the Tick, then runs the Signal hook. No lock, no print.
fn on_irq(_: &mut InterruptFrame) {
    TICKS.fetch_add(1, Ordering::Relaxed);
    on_tick();
}

/// Where the scheduled Signals come due on each Tick; empty until they exist. Runs inside
/// the interrupt, so it follows the same lock rule.
fn on_tick() {
    #[cfg(test)]
    HOOK_CALLS.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests;
