//! The hardware cursor, through the CRT controller's registers.

use super::{HEIGHT, WIDTH};
use crate::arch::x86::port::{inb, outb};

/// CRT controller: write a register index to `CRTC_INDEX`, then read or write it at `CRTC_DATA`.
const CRTC_INDEX: u16 = 0x3D4;
const CRTC_DATA: u16 = 0x3D5;
pub(super) const CURSOR_START: u8 = 0x0A;
/// Bit of `CURSOR_START` that hides the cursor.
const CURSOR_DISABLE: u8 = 0x20;
pub(super) const CURSOR_END: u8 = 0x0B;
const CURSOR_HIGH: u8 = 0x0E;
const CURSOR_LOW: u8 = 0x0F;

pub(super) fn crtc_read(register: u8) -> u8 {
    // SAFETY: the CRT controller's ports are always present in text mode; reading a
    // register only selects it.
    unsafe {
        outb(CRTC_INDEX, register);
        inb(CRTC_DATA)
    }
}

/// # Safety
/// The register and value must leave text mode usable (e.g. cursor registers only).
pub(super) unsafe fn crtc_write(register: u8, value: u8) {
    // SAFETY: forwarded from the caller.
    unsafe {
        outb(CRTC_INDEX, register);
        outb(CRTC_DATA, value);
    }
}

/// Moves the hardware cursor to (`row`, `col`).
pub fn move_cursor(row: usize, col: usize) {
    assert!(row < HEIGHT && col < WIDTH);
    let position = (row * WIDTH + col) as u16;
    // SAFETY: the cursor location registers only move the cursor.
    unsafe {
        crtc_write(CURSOR_LOW, position as u8);
        crtc_write(CURSOR_HIGH, (position >> 8) as u8);
    }
}

/// Shows or hides the hardware cursor, wherever it is.
pub fn set_cursor_visible(visible: bool) {
    let start = crtc_read(CURSOR_START);
    let start = if visible {
        start & !CURSOR_DISABLE
    } else {
        start | CURSOR_DISABLE
    };
    // SAFETY: only the cursor disable bit changes; the other bits are kept.
    unsafe { crtc_write(CURSOR_START, start) };
}

/// Whether the hardware cursor is shown.
#[cfg(test)]
pub fn cursor_visible() -> bool {
    crtc_read(CURSOR_START) & CURSOR_DISABLE == 0
}

/// Where the hardware cursor is, as (row, column).
#[cfg(test)]
pub fn hardware_cursor() -> (usize, usize) {
    let position = (crtc_read(CURSOR_HIGH) as usize) << 8 | crtc_read(CURSOR_LOW) as usize;
    (position / WIDTH, position % WIDTH)
}

#[cfg(test)]
mod tests;
