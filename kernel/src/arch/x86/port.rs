//! x86 port I/O.
//!
//! Only the test harness uses these so far; drop each `allow` once
//! the keyboard (#7) or the panic screen (#4) uses that function.

use core::arch::asm;

/// Writes a byte to an I/O port.
///
/// # Safety
/// Writing to an arbitrary port can reconfigure hardware; the caller must know what lives there.
#[cfg_attr(not(test), allow(dead_code))]
pub unsafe fn outb(port: u16, value: u8) {
    unsafe { asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags)) };
}

/// Writes a double word to an I/O port.
///
/// # Safety
/// Same as [`outb`].
#[cfg_attr(not(test), allow(dead_code))]
pub unsafe fn outl(port: u16, value: u32) {
    unsafe { asm!("out dx, eax", in("dx") port, in("eax") value, options(nomem, nostack, preserves_flags)) };
}

/// Reads a byte from an I/O port.
///
/// # Safety
/// Reading some ports has side effects (e.g. acknowledging a device); the caller must know what lives there.
#[cfg_attr(not(test), allow(dead_code))]
pub unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe { asm!("in al, dx", out("al") value, in("dx") port, options(nomem, nostack, preserves_flags)) };
    value
}
