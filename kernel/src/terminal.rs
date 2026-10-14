//! A Terminal: a logical text surface with its own contents and cursor.

use core::fmt;

use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, Cell, Color, ColorCode, HEIGHT, WIDTH};
use crate::sync::SpinLock;

/// Code page 437's `■`, shown for anything outside printable ASCII.
const PLACEHOLDER: u8 = 0xFE;

const BLANK_LINE: [Cell; WIDTH] = [Cell::BLANK; WIDTH];

/// What a panic is printed in, whatever colour the Terminal was using.
pub const PANIC_COLOR: ColorCode = ColorCode::new(Color::Red, Color::Black);

/// A Terminal's contents, cursor and colour, kept apart from the VGA buffer it may be shown on.
pub struct Terminal {
    cells: [[Cell; WIDTH]; HEIGHT],
    /// Colours given to the characters printed from now on.
    color: ColorCode,
    row: usize,
    col: usize,
    /// The last character filled a line, so the cursor already moved to the next one;
    /// a `\n` right after it must not move it again.
    wrapped: bool,
    /// Per line: it continues the previous one because that filled all columns (not because of `\n`).
    continued: [bool; HEIGHT],
}

impl Terminal {
    pub const fn new() -> Self {
        Self { cells: [BLANK_LINE; HEIGHT], color: ColorCode::DEFAULT, row: 0, col: 0, wrapped: false, continued: [false; HEIGHT] }
    }

    /// Where the next character will be written, as (row, column).
    pub fn cursor(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    #[cfg(test)]
    pub fn char_at(&self, row: usize, col: usize) -> u8 {
        self.cells[row][col].byte
    }

    #[cfg(test)]
    pub fn color_at(&self, row: usize, col: usize) -> ColorCode {
        self.cells[row][col].color
    }

    /// Sets the colours of everything printed from now on.
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    /// Writes `s` at the cursor, wrapping at the end of a line; `\n` starts a new line.
    pub fn print(&mut self, s: &str) {
        for c in s.chars() {
            match c {
                ' '..='~' | '\n' => self.write_byte(c as u8),
                _ => self.write_byte(PLACEHOLDER),
            }
        }
    }

    fn write_byte(&mut self, byte: u8) {
        let wrapped = core::mem::replace(&mut self.wrapped, false);
        if byte == b'\n' {
            if !wrapped {
                self.new_line(false);
            }
            return;
        }
        self.cells[self.row][self.col] = Cell { byte, color: self.color };
        self.col += 1;
        if self.col == WIDTH {
            self.new_line(true);
            self.wrapped = true;
        }
    }

    /// Moves to the start of the next line, blanking it. Past the last line this
    /// starts over at the top, until scrolling (#6) replaces it.
    fn new_line(&mut self, continued: bool) {
        self.row = (self.row + 1) % HEIGHT;
        self.col = 0;
        self.continued[self.row] = continued;
        self.cells[self.row] = BLANK_LINE;
    }

    /// Erases the character before the cursor. It may cross an automatic wrap back onto
    /// the full line above, never a line ended by `\n`; there it does nothing.
    pub fn backspace(&mut self) {
        if self.col == 0 {
            if !self.continued[self.row] {
                return;
            }
            self.continued[self.row] = false;
            self.row = (self.row + HEIGHT - 1) % HEIGHT;
            self.col = WIDTH;
        }
        self.wrapped = false;
        self.col -= 1;
        self.cells[self.row][self.col] = Cell::BLANK;
    }

    /// Reacts to a key as typing would: characters and Enter print, Backspace erases.
    /// Other keys do nothing yet.
    pub fn echo(&mut self, key: Key) {
        match key {
            Key::Char(c) => self.write_byte(if c.is_ascii() { c as u8 } else { PLACEHOLDER }),
            Key::Enter => self.write_byte(b'\n'),
            Key::Backspace => self.backspace(),
            Key::PageUp | Key::PageDown | Key::Function(_) => {}
        }
    }

    /// Draws the whole Terminal onto the VGA buffer and puts the hardware cursor at its cursor.
    fn show(&self) {
        for (row, line) in self.cells.iter().enumerate() {
            vga::write_at(row, 0, line);
        }
        vga::move_cursor(self.row, self.col);
    }
}

impl fmt::Write for Terminal {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.print(s);
        Ok(())
    }
}

/// The Active Terminal; this lock is the only way to reach it.
///
/// The lock isn't reentrant: printing while it is held spins forever. A panic inside
/// `_print` still prints, because [`print_panic`] force-unlocks it.
static TERMINAL: SpinLock<Terminal> = SpinLock::new(Terminal::new());

/// Sets up the VGA buffer and shows the Active Terminal on it, replacing whatever
/// the BIOS and GRUB left there.
pub fn init() {
    vga::init();
    TERMINAL.lock().show();
}

/// Sets the colours of everything printed on the Active Terminal from now on.
#[cfg_attr(not(test), allow(dead_code))] // until the Shell or kmain picks colours
pub fn set_color(color: ColorCode) {
    TERMINAL.lock().set_color(color);
}

/// Echoes a key press onto the Active Terminal, then shows it on the VGA buffer.
pub fn echo(key: Key) {
    let mut terminal = TERMINAL.lock();
    terminal.echo(key);
    terminal.show();
}

/// Backs [`kprint!`]: writes to the Active Terminal, then shows it on the VGA buffer.
#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use fmt::Write as _;
    let mut terminal = TERMINAL.lock();
    let _ = terminal.write_fmt(args);
    terminal.show();
}

/// Prints `args` in red on a line of its own of the Active Terminal, even if its
/// lock is held, then shows it on the VGA buffer.
///
/// # Safety
///
/// Whatever holds the lock, if anything, must never resume (e.g. the CPU halts next).
pub unsafe fn print_panic(args: fmt::Arguments) {
    use fmt::Write as _;
    // SAFETY: by the caller's contract, the holder never touches the Terminal again.
    unsafe { TERMINAL.force_unlock() };
    let mut terminal = TERMINAL.lock();
    let color = core::mem::replace(&mut terminal.color, PANIC_COLOR);
    if terminal.cursor().1 != 0 {
        terminal.print("\n");
    }
    let _ = terminal.write_fmt(args);
    terminal.print("\n");
    terminal.color = color;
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

/// The VGA buffer line just above the Active Terminal's cursor.
#[cfg(test)]
pub fn last_printed_line() -> [Cell; WIDTH] {
    let (row, _) = TERMINAL.lock().cursor();
    let printed = (row + HEIGHT - 1) % HEIGHT;
    core::array::from_fn(|col| vga::read_at(printed, col))
}

/// Runs `f` while the Active Terminal's lock is held.
#[cfg(test)]
pub fn with_lock_held(f: fn()) {
    let _terminal = TERMINAL.lock();
    f();
}

#[test_case]
fn the_colour_persists_across_prints_and_lines() {
    let yellow_on_blue = ColorCode::new(Color::Yellow, Color::Blue);
    let mut terminal = Terminal::new();
    terminal.set_color(yellow_on_blue);
    terminal.print("a\n");
    terminal.print("b");
    assert_eq!(terminal.color_at(0, 0), yellow_on_blue);
    assert_eq!(terminal.color_at(1, 0), yellow_on_blue);
}

#[test_case]
fn set_color_applies_to_what_the_active_terminal_prints_next() {
    let white_on_red = ColorCode::new(Color::White, Color::Red);
    kprintln!();
    set_color(white_on_red);
    kprintln!("hot");
    set_color(ColorCode::DEFAULT);
    kprintln!("cold");
    let (row, _) = TERMINAL.lock().cursor();
    let hot = vga::read_at((row + HEIGHT - 2) % HEIGHT, 0);
    let cold = vga::read_at((row + HEIGHT - 1) % HEIGHT, 0);
    assert_eq!(hot, Cell { byte: b'h', color: white_on_red });
    assert_eq!(cold, Cell { byte: b'c', color: ColorCode::DEFAULT });
}

#[test_case]
fn the_hardware_cursor_follows_every_print() {
    kprintln!();
    let (row, _) = TERMINAL.lock().cursor();
    kprint!("abc");
    assert_eq!(vga::hardware_cursor(), (row, 3));
    kprintln!();
    assert_eq!(vga::hardware_cursor(), ((row + 1) % HEIGHT, 0));
}

#[test_case]
fn kprintln_formats_onto_the_vga_buffer() {
    kprintln!(); // start on a fresh line, whatever earlier output left
    kprintln!("{} {:x}", 42, 255);
    let shown = last_printed_line().map(|cell| cell.byte);
    assert_eq!(&shown[..6], b"42 ff ");
}

#[test_case]
fn init_replaces_what_was_on_the_vga_buffer() {
    kprintln!();
    let (row, _) = TERMINAL.lock().cursor(); // a line `new_line` just blanked
    vga::write_at(row, 0, &[Cell { byte: b'G', color: ColorCode::new(Color::Black, Color::White) }]);
    init();
    assert_eq!(vga::read_at(row, 0), Cell::BLANK);
}

#[test_case]
fn printing_advances_the_cursor() {
    let mut terminal = Terminal::new();
    terminal.print("42");
    assert_eq!(terminal.char_at(0, 0), b'4');
    assert_eq!(terminal.char_at(0, 1), b'2');
    assert_eq!(terminal.cursor(), (0, 2));
}

#[test_case]
fn newline_moves_to_the_start_of_the_next_line() {
    let mut terminal = Terminal::new();
    terminal.print("ab\ncd");
    assert_eq!(terminal.char_at(1, 0), b'c');
    assert_eq!(terminal.char_at(0, 2), b' ');
    assert_eq!(terminal.cursor(), (1, 2));
}

#[test_case]
fn long_lines_wrap_at_column_80() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    assert_eq!(terminal.char_at(0, 79), b'9');
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.print("x");
    assert_eq!(terminal.char_at(1, 0), b'x');
}

#[test_case]
fn a_full_line_then_newline_leaves_no_blank_line() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    terminal.print("\nx");
    assert_eq!(terminal.char_at(1, 0), b'x');
    terminal.print("\n\n");
    assert_eq!(terminal.cursor(), (3, 0));
}

#[test_case]
fn printed_characters_take_the_current_colour() {
    let mut terminal = Terminal::new();
    terminal.print("a");
    let green = ColorCode::new(Color::Green, Color::Black);
    terminal.set_color(green);
    terminal.print("b");
    assert_eq!(terminal.color_at(0, 0), ColorCode::DEFAULT);
    assert_eq!(terminal.color_at(0, 1), green);
}

#[test_case]
fn non_ascii_characters_show_as_one_placeholder() {
    let mut terminal = Terminal::new();
    terminal.print("é!");
    assert_eq!(terminal.char_at(0, 0), PLACEHOLDER);
    assert_eq!(terminal.char_at(0, 1), b'!');
    assert_eq!(terminal.cursor(), (0, 2));
}

#[test_case]
fn backspace_erases_the_previous_character() {
    let mut terminal = Terminal::new();
    terminal.print("abc");
    terminal.backspace();
    assert_eq!(terminal.char_at(0, 2), b' ');
    assert_eq!(terminal.cursor(), (0, 2));
    terminal.print("d");
    assert_eq!(terminal.char_at(0, 2), b'd');
}

#[test_case]
fn backspace_at_the_start_of_a_line_ended_by_enter_does_nothing() {
    let mut terminal = Terminal::new();
    terminal.print("ab\n");
    terminal.backspace();
    assert_eq!(terminal.cursor(), (1, 0));
    assert_eq!(terminal.char_at(0, 1), b'b');
    let mut terminal = Terminal::new();
    terminal.backspace();
    assert_eq!(terminal.cursor(), (0, 0));
}

#[test_case]
fn backspace_crosses_an_automatic_wrap_and_erases_the_80th_character() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.backspace();
    assert_eq!(terminal.cursor(), (0, 79));
    assert_eq!(terminal.char_at(0, 79), b' ');
    assert_eq!(terminal.char_at(0, 78), b'8');
    // The line is open again: a newline now ends it normally.
    terminal.print("\n");
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.backspace();
    assert_eq!(terminal.cursor(), (1, 0));
}

#[test_case]
fn typing_over_a_backspaced_wrap_wraps_again() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    terminal.backspace();
    terminal.print("z");
    assert_eq!(terminal.char_at(0, 79), b'z');
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.backspace();
    assert_eq!(terminal.cursor(), (0, 79));
}

#[test_case]
fn echo_prints_characters_and_handles_enter_and_backspace() {
    let mut terminal = Terminal::new();
    terminal.echo(Key::Char('H'));
    terminal.echo(Key::Char('i'));
    terminal.echo(Key::Char('!'));
    terminal.echo(Key::Backspace);
    terminal.echo(Key::Enter);
    terminal.echo(Key::Char('x'));
    terminal.echo(Key::PageUp);
    terminal.echo(Key::Function(2));
    assert_eq!(terminal.char_at(0, 0), b'H');
    assert_eq!(terminal.char_at(0, 2), b' ');
    assert_eq!(terminal.char_at(1, 0), b'x');
    assert_eq!(terminal.cursor(), (1, 1));
}
