//! The attribute controller, set so bright backgrounds are colours, not blink.

use crate::arch::x86::port::{inb, outb};

/// Attribute controller: one port takes an index then a value, alternately; reading
/// `INPUT_STATUS` resets it to expect an index.
const ATTRIBUTE: u16 = 0x3C0;
const ATTRIBUTE_READ: u16 = 0x3C1;
const INPUT_STATUS: u16 = 0x3DA;
/// Mode control register, with bit 5 set so display output stays on while we hold the index.
const MODE_CONTROL: u8 = 0x10 | 0x20;
/// Mode control bit that turns a background's bright bit into "blink" instead.
pub(super) const BLINK: u8 = 0x08;

/// Reads the attribute controller's mode control register, leaving it expecting an index again.
pub(super) fn read_mode_control() -> u8 {
    // SAFETY: the standard attribute controller ports; reading 0x3DA only resets its
    // index/value flip-flop. Writing the value back leaves it expecting an index again.
    unsafe {
        inb(INPUT_STATUS);
        outb(ATTRIBUTE, MODE_CONTROL);
        let mode = inb(ATTRIBUTE_READ);
        outb(ATTRIBUTE, mode);
        mode
    }
}

/// # Safety
/// `mode` must be the current mode control value with only harmless bits changed.
pub(super) unsafe fn write_mode_control(mode: u8) {
    // SAFETY: as in `read_mode_control`; the caller vouches for `mode`.
    unsafe {
        inb(INPUT_STATUS);
        outb(ATTRIBUTE, MODE_CONTROL);
        outb(ATTRIBUTE, mode);
    }
}

#[cfg(test)]
mod tests;
