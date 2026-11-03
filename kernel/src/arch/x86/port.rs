//! `outl` only serves the test harness so far; drop its `allow` once other Kernel code uses it.

use core::arch::asm;

/// # Safety
/// Writing to an arbitrary port can reconfigure hardware; the caller must know what lives there.
pub unsafe fn outb(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags))
    };
}

/// # Safety
/// Same as [`outb`].
#[cfg_attr(not(test), allow(dead_code))]
pub unsafe fn outl(port: u16, value: u32) {
    unsafe {
        asm!("out dx, eax", in("dx") port, in("eax") value, options(nomem, nostack, preserves_flags))
    };
}

/// # Safety
/// Reading some ports has side effects (e.g. acknowledging a device); the caller must know what lives there.
pub unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        asm!("in al, dx", out("al") value, in("dx") port, options(nomem, nostack, preserves_flags))
    };
    value
}
