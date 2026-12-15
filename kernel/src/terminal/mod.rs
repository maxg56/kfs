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

/// Lines kept above the VGA buffer's `HEIGHT`, that PgUp can scroll back to.
pub const SCROLLBACK: usize = 100;

const CAPACITY: usize = HEIGHT + SCROLLBACK;

/// Colours of a panic message: red on black.
pub const PANIC_COLOR: ColorCode = ColorCode::new(Color::Red, Color::Black);

/// Colours of a Kernel error message: yellow on black.
pub const ERROR_COLOR: ColorCode = ColorCode::new(Color::Yellow, Color::Black);

/// Number of Terminals, reached with F1 to F4.
pub const COUNT: usize = 4;

/// Sets up the VGA buffer and shows the Active Terminal on it, replacing whatever
/// the BIOS and GRUB left there.
pub fn init() {
    vga::init();
    let mut terminals = TERMINALS.lock();
    let active = terminals.active;
    terminals.switch_to(active);
}

/// Sets the colours of what the Active Terminal prints next.
pub fn set_color(color: ColorCode) {
    TERMINALS.lock().active().set_color(color);
}

/// Empties the Active Terminal and shows it on the VGA buffer.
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

/// Starts a new line on the Active Terminal unless the cursor is already at the start of one.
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
/// Test helper: reads back from the VGA buffer the row just above the cursor, i.e. the last line printed.
pub fn last_printed_line() -> [Cell; WIDTH] {
    let (row, _) = TERMINALS.lock().active().cursor();
    let printed = row - 1; // callers have printed a line, so the cursor is below the first row
    core::array::from_fn(|col| vga::read_at(printed, col))
}

#[cfg(test)]
/// Test helper: runs `f` while holding the Terminals' lock, to test what happens when it is held.
pub fn with_lock_held(f: fn()) {
    let _terminals = TERMINALS.lock();
    f();
}

/// Index of the Active Terminal, between 0 and `COUNT - 1`.
pub fn active() -> usize {
    TERMINALS.lock().active
}

#[cfg(test)]
/// Test helper: the bytes on `row` of the VGA buffer, colours left out.
pub fn vga_bytes_of_row(row: usize) -> [u8; WIDTH] {
    core::array::from_fn(|col| vga::read_at(row, col).byte)
}

#[cfg(test)]
mod tests;
