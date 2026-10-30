//! Formatted output to the Active Terminal: `Writer`, `kprint!` and `kprintln!`, Kernel
//! errors and the Kernel panic screen.

use core::fmt;

use super::lines::Terminal;
use super::terminals::TERMINALS;
use super::{CAPACITY, ERROR_COLOR, PANIC_COLOR};
use crate::drivers::vga::{ColorCode, HEIGHT};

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

/// Starts a line on `terminal` unless its cursor already starts one, prints `args` on
/// it in `color` and ends the line; the next one is blank in the Terminal's own colours.
/// Returns the index in `lines` of the line `args` starts on.
fn print_line_in(terminal: &mut Terminal, color: ColorCode, args: fmt::Arguments) -> usize {
    use fmt::Write as _;
    let color = core::mem::replace(&mut terminal.color, color);
    if terminal.cursor().1 != 0 {
        terminal.print("\n");
    }
    let start = terminal.newest;
    let _ = terminal.write_fmt(args);
    terminal.color = color;
    terminal.print("\n");
    start
}

/// Backs [`kernel_error!`]: prints `kernel error: <args>` in [`ERROR_COLOR`] on a line of
/// its own of the Active Terminal, then shows it on the VGA buffer.
///
/// [`kernel_error!`]: crate::kernel_error
pub fn print_error(args: fmt::Arguments) {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    print_line_in(terminal, ERROR_COLOR, format_args!("kernel error: {args}"));
    terminal.view = 0; // shown even if the Terminal was scrolled up
    terminal.show();
}

/// Writes a Kernel panic on Terminal 1: [`PanicWriter::new`] prints its message, and what
/// is then written follows in the Terminal's own colours. A write that would start on the
/// VGA buffer's last row counting from the message's fails, so the message stays in view
/// whatever follows (e.g. a long stack trace is cut short). The VGA buffer shows the
/// result when the `PanicWriter` is dropped.
pub struct PanicWriter {
    /// Index in `lines` of the message's first line.
    start: usize,
}

impl PanicWriter {
    /// Makes Terminal 1 the Active Terminal, so a panic is always found in the same place,
    /// and prints `message` in red on a line of its own of it, even if the lock is held.
    /// Then shows it on the VGA buffer, in case writing the rest panics.
    ///
    /// # Safety
    ///
    /// Whatever holds the lock, if anything, must never resume (e.g. the CPU halts next).
    pub unsafe fn new(message: fmt::Arguments) -> Self {
        // SAFETY: by the caller's contract, the holder never touches the Terminals again.
        unsafe { TERMINALS.force_unlock() };
        let mut terminals = TERMINALS.lock();
        terminals.active = 0;
        let terminal = terminals.active();
        let start = print_line_in(terminal, PANIC_COLOR, message);
        terminal.view = 0; // a Terminal left scrolled up would keep the message out of view
        terminal.show();
        Self { start }
    }
}

impl fmt::Write for PanicWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut terminals = TERMINALS.lock();
        let terminal = terminals.active();
        if (terminal.newest + CAPACITY - self.start) % CAPACITY >= HEIGHT - 1 {
            return Err(fmt::Error);
        }
        terminal.print(s);
        Ok(())
    }
}

impl Drop for PanicWriter {
    fn drop(&mut self) {
        TERMINALS.lock().active().show();
    }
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
