//! Formatted output to the Active Terminal: `Writer`, `kprint!` and `kprintln!`, and the
//! panic message.

use core::fmt;

use super::PANIC_COLOR;
use super::lines::Terminal;
use super::terminals::TERMINALS;

impl fmt::Write for Terminal {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.print(s);
        Ok(())
    }
}

/// Backs [`kprint!`]: writes to the Active Terminal, then shows it on the VGA buffer.
#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use fmt::Write as _;
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    let _ = terminal.write_fmt(args);
    terminal.show();
}

/// Writes to the Active Terminal, taking the Terminals' lock for each `write_str` only:
/// whatever produces the text runs without the lock held, so it may print or lock
/// anything itself. The VGA buffer shows the result when the `Writer` is dropped, so a
/// long output is drawn once rather than once per piece: drop it before waiting for
/// input, and never while holding the lock (that would spin forever).
pub struct Writer;

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        TERMINALS.lock().active().print(s);
        Ok(())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        TERMINALS.lock().active().show();
    }
}

/// Makes Terminal 1 the Active Terminal, so a panic is always found in the same place,
/// and prints `args` in red on a line of its own of it, even if the lock is held.
/// Then shows it on the VGA buffer.
///
/// # Safety
///
/// Whatever holds the lock, if anything, must never resume (e.g. the CPU halts next).
pub unsafe fn print_panic(args: fmt::Arguments) {
    use fmt::Write as _;
    // SAFETY: by the caller's contract, the holder never touches the Terminals again.
    unsafe { TERMINALS.force_unlock() };
    let mut terminals = TERMINALS.lock();
    terminals.active = 0;
    let terminal = terminals.active();
    let color = core::mem::replace(&mut terminal.color, PANIC_COLOR);
    if terminal.cursor().1 != 0 {
        terminal.print("\n");
    }
    let _ = terminal.write_fmt(args);
    terminal.color = color; // so the line after the message is blank in the Terminal's own colours
    terminal.print("\n");
    terminal.view = 0; // a Terminal left scrolled up would keep the message out of view
    terminal.show();
}

/// Prints to the Active Terminal, like `print!`.
#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => { $crate::terminal::_print(format_args!($($arg)*)) };
}

/// Prints a line to the Active Terminal, like `println!`.
#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => { $crate::kprint!("{}\n", format_args!($($arg)*)) };
}

#[cfg(test)]
mod tests;
