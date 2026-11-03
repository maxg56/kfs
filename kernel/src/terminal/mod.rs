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

fn to_vga_byte(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        _ => PLACEHOLDER,
    }
}

pub const SCROLLBACK: usize = 100;

const CAPACITY: usize = HEIGHT + SCROLLBACK;

pub const PANIC_COLOR: ColorCode = ColorCode::new(Color::Red, Color::Black);

pub const ERROR_COLOR: ColorCode = ColorCode::new(Color::Yellow, Color::Black);

pub const COUNT: usize = 4;

/// Sets up the VGA buffer and shows the Active Terminal on it, replacing whatever
/// the BIOS and GRUB left there.
pub fn init() {
    vga::init();
    let mut terminals = TERMINALS.lock();
    let active = terminals.active;
    terminals.switch_to(active);
}

pub fn set_color(color: ColorCode) {
    TERMINALS.lock().active().set_color(color);
}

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

pub fn fresh_line() {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    if terminal.cursor().1 != 0 {
        terminal.print("\n");
        terminal.show();
    }
}

/// Rewrites the Active Terminal's input and shows it on the VGA buffer, under one lock.
pub fn rewrite_input(from_col: usize, text: &str, cursor: usize) {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    terminal.rewrite_input(from_col, text, cursor);
    terminal.show();
}

#[cfg(test)]
pub fn last_printed_line() -> [Cell; WIDTH] {
    let (row, _) = TERMINALS.lock().active().cursor();
    let printed = row - 1; // callers have printed a line, so the cursor is below the first row
    core::array::from_fn(|col| vga::read_at(printed, col))
}

#[cfg(test)]
pub fn with_lock_held(f: fn()) {
    let _terminals = TERMINALS.lock();
    f();
}

#[cfg(test)]
fn active() -> usize {
    TERMINALS.lock().active
}

#[cfg(test)]
pub fn vga_bytes_of_row(row: usize) -> [u8; WIDTH] {
    core::array::from_fn(|col| vga::read_at(row, col).byte)
}

#[cfg(test)]
mod tests;
