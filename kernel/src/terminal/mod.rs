//! A Terminal: a logical text surface with its own contents and cursor.

mod lines;
mod scrollback;
mod terminals;
mod writer;

use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, Cell, Color, ColorCode, HEIGHT, WIDTH};

use terminals::TERMINALS;
pub use writer::{_print, PanicWriter, Writer, print_error};

/// Code page 437's `■`, shown for anything outside printable ASCII.
const PLACEHOLDER: u8 = 0xFE;

const BLANK_LINE: [Cell; WIDTH] = [Cell::BLANK; WIDTH];

/// The byte a printable character is stored as: itself if printable ASCII, else [`PLACEHOLDER`].
fn to_vga_byte(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        _ => PLACEHOLDER,
    }
}

/// Lines a Terminal keeps above the ones on the VGA buffer.
pub const SCROLLBACK: usize = 100;

/// Lines a Terminal keeps in all: the ones on the VGA buffer plus the Scrollback.
const CAPACITY: usize = HEIGHT + SCROLLBACK;

/// What a panic is printed in, whatever colour the Terminal was using.
pub const PANIC_COLOR: ColorCode = ColorCode::new(Color::Red, Color::Black);

/// What a Kernel error is printed in, whatever colour the Terminal was using.
pub const ERROR_COLOR: ColorCode = ColorCode::new(Color::Yellow, Color::Black);

/// How many Terminals exist; F1 to `COUNT` select them.
pub const COUNT: usize = 4;

/// Sets up the VGA buffer and shows the Active Terminal on it, replacing whatever
/// the BIOS and GRUB left there.
pub fn init() {
    vga::init();
    let mut terminals = TERMINALS.lock();
    let active = terminals.active;
    terminals.switch_to(active);
}

/// Sets the colours of everything printed on the Active Terminal from now on.
pub fn set_color(color: ColorCode) {
    TERMINALS.lock().active().set_color(color);
}

/// Clears the Active Terminal (see [`Terminal::clear`]) and shows it on the VGA buffer.
///
/// [`Terminal::clear`]: lines::Terminal::clear
pub fn clear() {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    terminal.clear();
    terminal.show();
}

/// Reacts to a key press: F1 to F`COUNT` make that Terminal the Active Terminal (the
/// others, and the Active Terminal's own key, do nothing); any other key is echoed
/// onto the Active Terminal, which is then shown on the VGA buffer. Returns the Active
/// Terminal's index afterwards.
pub fn echo(key: Key) -> usize {
    let mut terminals = TERMINALS.lock();
    if let Key::Function(n) = key {
        let n = usize::from(n);
        if (1..=COUNT).contains(&n) && n - 1 != terminals.active {
            terminals.switch_to(n - 1);
        }
    } else {
        let terminal = terminals.active();
        terminal.echo(key);
        terminal.show();
    }
    terminals.active
}

/// Starts a new line on the Active Terminal unless its cursor already starts one.
pub fn fresh_line() {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    if terminal.cursor().1 != 0 {
        terminal.print("\n");
        terminal.show();
    }
}

/// Rewrites the Active Terminal's input (see [`Terminal::rewrite_input`]) and shows it
/// on the VGA buffer, under one lock.
///
/// [`Terminal::rewrite_input`]: lines::Terminal::rewrite_input
pub fn rewrite_input(from_col: usize, text: &str, cursor: usize) {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    terminal.rewrite_input(from_col, text, cursor);
    terminal.show();
}

/// The VGA buffer line just above the Active Terminal's cursor.
#[cfg(test)]
pub fn last_printed_line() -> [Cell; WIDTH] {
    let (row, _) = TERMINALS.lock().active().cursor();
    let printed = row - 1; // callers have printed a line, so the cursor is below the first row
    core::array::from_fn(|col| vga::read_at(printed, col))
}

/// Runs `f` while the Terminals' lock is held.
#[cfg(test)]
pub fn with_lock_held(f: fn()) {
    let _terminals = TERMINALS.lock();
    f();
}

/// Index of the Active Terminal, from 0.
#[cfg(test)]
fn active() -> usize {
    TERMINALS.lock().active
}

/// The VGA buffer's characters on `row`.
#[cfg(test)]
pub fn vga_bytes_of_row(row: usize) -> [u8; WIDTH] {
    core::array::from_fn(|col| vga::read_at(row, col).byte)
}

#[cfg(test)]
mod tests;
