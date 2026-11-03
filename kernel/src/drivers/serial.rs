use core::fmt;

use crate::arch::x86::port::{inb, outb};

const COM1: u16 = 0x3F8;

/// Line status register bit: the transmit buffer can take another byte.
const TRANSMIT_EMPTY: u8 = 0x20;

/// COM1. Holds no state of its own: any value writes to the same UART.
///
/// [`Serial::init`] must run before the first write; real 16550s don't start in a
/// usable state. Writes are not synchronised: fine while only the test harness
/// prints, to revisit when other code (e.g. a panic report over serial) does too.
pub struct Serial;

impl Serial {
    /// Programs COM1 for 38400 baud, 8N1, FIFOs on and interrupts off; run it before the first write.
    pub fn init() {
        // SAFETY: these are COM1's own registers, programmed with the standard 16550 sequence.
        unsafe {
            outb(COM1 + 1, 0x00); // no interrupts
            outb(COM1 + 3, 0x80); // expose the baud-rate divisor
            outb(COM1, 0x03); // divisor 3 = 38400 baud
            outb(COM1 + 1, 0x00);
            outb(COM1 + 3, 0x03); // 8N1, divisor hidden again
            outb(COM1 + 2, 0xC7); // FIFOs on and cleared
            outb(COM1 + 4, 0x03); // DTR + RTS
        }
    }

    fn write_byte(byte: u8) {
        // SAFETY: reading COM1's line status and writing its data register have no other effect.
        unsafe {
            while inb(COM1 + 5) & TRANSMIT_EMPTY == 0 {}
            outb(COM1, byte);
        }
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        s.bytes().for_each(Self::write_byte);
        Ok(())
    }
}

/// Formats like `print!` to COM1 through [`Serial`](crate::drivers::serial::Serial); write errors are ignored.
#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {{
        use core::fmt::Write as _;
        let _ = write!($crate::drivers::serial::Serial, $($arg)*);
    }};
}

/// Like [`serial_print!`] with a newline appended.
#[macro_export]
macro_rules! serial_println {
    () => { $crate::serial_print!("\n") };
    ($($arg:tt)*) => { $crate::serial_print!("{}\n", format_args!($($arg)*)) };
}
