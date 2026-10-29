//! A Terminal: a logical text surface with its own contents and cursor.

use core::fmt;

use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, Cell, Color, ColorCode, HEIGHT, WIDTH};
use crate::sync::SpinLock;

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

/// Lines PgUp and PgDn move the view by: one screen minus a line of overlap.
const PAGE: usize = HEIGHT - 1;

/// What a panic is printed in, whatever colour the Terminal was using.
pub const PANIC_COLOR: ColorCode = ColorCode::new(Color::Red, Color::Black);

/// A Terminal's contents, cursor and colour, kept apart from the VGA buffer it may be shown on.
pub struct Terminal {
    /// A ring of the last [`CAPACITY`] lines, oldest at `oldest`, newest (the cursor's) at `newest`.
    lines: [[Cell; WIDTH]; CAPACITY],
    /// Index in `lines` of the oldest line kept. Stored rather than derived from the line
    /// count, so the cursor may later move back to an earlier line.
    oldest: usize,
    /// Index in `lines` of the line the cursor is on.
    newest: usize,
    /// Colours given to the characters printed from now on.
    color: ColorCode,
    col: usize,
    /// The last character filled a line, so the cursor already moved to the next one;
    /// a `\n` right after it must not move it again.
    wrapped: bool,
    /// Per line of `lines`: it continues the previous one because that filled all
    /// columns, not because of `\n`, so Backspace may cross back onto it.
    continued: [bool; CAPACITY],
    /// How many lines the view is scrolled up from the newest one (0: the bottom). At most
    /// `max_view()`; the VGA buffer shows the lines that far back, and the cursor is hidden
    /// whenever this isn't 0.
    view: usize,
}

impl Terminal {
    pub const fn new() -> Self {
        Self {
            lines: [BLANK_LINE; CAPACITY],
            oldest: 0,
            newest: 0,
            color: ColorCode::DEFAULT,
            col: 0,
            wrapped: false,
            continued: [false; CAPACITY],
            view: 0,
        }
    }

    /// How far the view can scroll up: the kept lines above the ones that fill the VGA buffer.
    fn max_view(&self) -> usize {
        self.kept().saturating_sub(HEIGHT)
    }

    /// Scrolls the view up by a page, to the oldest line kept at most.
    pub fn page_up(&mut self) {
        self.view = (self.view + PAGE).min(self.max_view());
    }

    /// Scrolls the view down by a page, to the newest line at most.
    pub fn page_down(&mut self) {
        self.view = self.view.saturating_sub(PAGE);
    }

    /// How many lines are kept, the cursor's included.
    fn kept(&self) -> usize {
        (self.newest + CAPACITY - self.oldest) % CAPACITY + 1
    }

    /// Index in `lines` of the line on `row` of the VGA buffer: the bottom `HEIGHT`
    /// lines kept (`view` lines further back if scrolled), or all of them from the top
    /// while there are fewer.
    fn line_index(&self, row: usize) -> usize {
        let top = if self.kept() > HEIGHT {
            self.newest + CAPACITY - (HEIGHT - 1) - self.view
        } else {
            self.oldest
        };
        (top + row) % CAPACITY
    }

    /// Where the next character will be written, as (row, column) of the VGA buffer.
    pub fn cursor(&self) -> (usize, usize) {
        (self.kept().min(HEIGHT) - 1, self.col)
    }

    /// How many lines are kept, the cursor's included.
    #[cfg(test)]
    pub fn kept_lines(&self) -> usize {
        self.kept()
    }

    /// The first byte of the `n`th kept line, counting from the oldest.
    #[cfg(test)]
    pub fn kept_line_start(&self, n: usize) -> u8 {
        self.lines[(self.oldest + n) % CAPACITY][0].byte
    }

    #[cfg(test)]
    pub fn char_at(&self, row: usize, col: usize) -> u8 {
        self.lines[self.line_index(row)][col].byte
    }

    #[cfg(test)]
    pub fn color_at(&self, row: usize, col: usize) -> ColorCode {
        self.lines[self.line_index(row)][col].color
    }

    /// Sets the colours of everything printed from now on.
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    /// Writes `s` at the cursor, wrapping at the end of a line; `\n` starts a new line.
    pub fn print(&mut self, s: &str) {
        for c in s.chars() {
            self.write_byte(if c == '\n' { b'\n' } else { to_vga_byte(c) });
        }
    }

    fn write_byte(&mut self, byte: u8) {
        let wrapped = core::mem::replace(&mut self.wrapped, false);
        if byte == b'\n' {
            if wrapped {
                // The cursor already moved on; this `\n` only ends the full line for good.
                self.continued[self.newest] = false;
            } else {
                self.new_line(false);
            }
            return;
        }
        self.lines[self.newest][self.col] = Cell {
            byte,
            color: self.color,
        };
        self.col += 1;
        if self.col == WIDTH {
            self.new_line(true);
            self.wrapped = true;
        }
    }

    /// A line of spaces in the current colour.
    fn blank_line(&self) -> [Cell; WIDTH] {
        [Cell {
            byte: b' ',
            color: self.color,
        }; WIDTH]
    }

    /// Moves to the start of a new line, blank in the current colour. Once `CAPACITY`
    /// lines are kept, the new line takes the place of the oldest, which is dropped.
    /// `continued` says the previous line filled all columns rather than ending with `\n`.
    fn new_line(&mut self, continued: bool) {
        self.newest = (self.newest + 1) % CAPACITY;
        if self.newest == self.oldest {
            self.oldest = (self.oldest + 1) % CAPACITY;
        }
        self.col = 0;
        self.lines[self.newest] = self.blank_line();
        self.continued[self.newest] = continued;
        if self.view > 0 {
            // Keep the same lines in view; old ones may have dropped out of the ring.
            self.view = (self.view + 1).min(self.max_view());
        }
    }

    /// Erases the character before the cursor. It may cross an automatic wrap back onto
    /// the full line above, never a line ended by `\n`; there it does nothing.
    pub fn backspace(&mut self) {
        if self.col == 0 {
            // Never move above the oldest line kept.
            if !self.continued[self.newest] || self.newest == self.oldest {
                return;
            }
            self.continued[self.newest] = false;
            self.newest = (self.newest + CAPACITY - 1) % CAPACITY;
            self.col = WIDTH;
        }
        self.wrapped = false;
        self.col -= 1;
        self.lines[self.newest][self.col] = Cell {
            byte: b' ',
            color: self.color,
        };
    }

    /// Blanks the Terminal in its current colour and puts the cursor and the view back
    /// at the top; the Scrollback is emptied too.
    pub fn clear(&mut self) {
        self.oldest = 0;
        self.newest = 0;
        self.col = 0;
        self.wrapped = false;
        self.view = 0;
        self.lines[0] = self.blank_line();
    }

    /// Reacts to a key as typing would: characters and Enter print, Backspace erases,
    /// PgUp and PgDn scroll the view. Other keys do nothing.
    pub fn echo(&mut self, key: Key) {
        // Typing first returns the view to the bottom.
        match key {
            Key::Char(c) => {
                self.view = 0;
                self.write_byte(to_vga_byte(c));
            }
            Key::Enter => {
                self.view = 0;
                self.write_byte(b'\n');
            }
            Key::Backspace => {
                self.view = 0;
                self.backspace();
            }
            Key::PageUp => self.page_up(),
            Key::PageDown => self.page_down(),
            _ => {}
        }
    }

    /// Writes `text` on the cursor's line from column `from_col`, blanks the rest of the
    /// line and puts the cursor `cursor` characters into `text`. The text must end before
    /// the last column, so nothing wraps; the view returns to the bottom.
    pub fn rewrite_input(&mut self, from_col: usize, text: &str, cursor: usize) {
        self.view = 0;
        self.wrapped = false;
        let mut text = text.chars();
        let color = self.color;
        for cell in &mut self.lines[self.newest][from_col.min(WIDTH)..] {
            let byte = text.next().map_or(b' ', to_vga_byte);
            *cell = Cell { byte, color };
        }
        self.col = (from_col + cursor).min(WIDTH - 1);
    }

    /// Draws the Terminal's view onto the VGA buffer and puts the hardware cursor at its
    /// cursor, or hides it while the view has scrolled the cursor's line off.
    fn show(&self) {
        let kept = self.kept().min(HEIGHT);
        for row in 0..HEIGHT {
            let line = if row < kept {
                &self.lines[self.line_index(row)]
            } else {
                &BLANK_LINE
            };
            vga::write_at(row, 0, line);
        }
        let (row, col) = self.cursor();
        vga::move_cursor(row, col);
        vga::set_cursor_visible(self.view == 0);
    }
}

impl fmt::Write for Terminal {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.print(s);
        Ok(())
    }
}

/// How many Terminals exist; F1 to `COUNT` select them.
pub const COUNT: usize = 4;

/// Every Terminal and which one is the Active Terminal.
struct Terminals {
    all: [Terminal; COUNT],
    /// Index in `all` of the Active Terminal.
    active: usize,
}

impl Terminals {
    const fn new() -> Self {
        Self {
            all: [const { Terminal::new() }; COUNT],
            active: 0,
        }
    }

    fn active(&mut self) -> &mut Terminal {
        &mut self.all[self.active]
    }

    /// Makes Terminal `index` the Active Terminal and shows it on the VGA buffer.
    fn switch_to(&mut self, index: usize) {
        self.active = index;
        self.all[index].show();
    }
}

/// All Terminals and the Active Terminal's index, behind a single lock.
///
/// One lock for the lot rather than one per Terminal: every operation either touches
/// only the Active Terminal or changes which one that is, and a switch must not
/// interleave with a print (the print would land on one Terminal and be shown as
/// another). The lock is the only way to reach any Terminal.
///
/// The lock isn't reentrant: printing while it is held spins forever. A panic inside
/// `_print` still prints, because [`print_panic`] force-unlocks it.
static TERMINALS: SpinLock<Terminals> = SpinLock::new(Terminals::new());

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

/// Index of the Active Terminal, from 0.
#[cfg(test)]
pub fn active() -> usize {
    TERMINALS.lock().active
}

/// Clears the Active Terminal (see [`Terminal::clear`]) and shows it on the VGA buffer.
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
pub fn rewrite_input(from_col: usize, text: &str, cursor: usize) {
    let mut terminals = TERMINALS.lock();
    let terminal = terminals.active();
    terminal.rewrite_input(from_col, text, cursor);
    terminal.show();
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
    let (row, _) = TERMINALS.lock().active().cursor();
    let hot = vga::read_at(row - 2, 0);
    let cold = vga::read_at(row - 1, 0);
    assert_eq!(
        hot,
        Cell {
            byte: b'h',
            color: white_on_red
        }
    );
    assert_eq!(
        cold,
        Cell {
            byte: b'c',
            color: ColorCode::DEFAULT
        }
    );
}

#[test_case]
fn the_hardware_cursor_follows_every_print() {
    kprintln!();
    let (row, _) = TERMINALS.lock().active().cursor();
    kprint!("abc");
    assert_eq!(vga::hardware_cursor(), (row, 3));
    kprintln!();
    assert_eq!(vga::hardware_cursor(), ((row + 1).min(HEIGHT - 1), 0));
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
    let (row, _) = TERMINALS.lock().active().cursor(); // a line `new_line` just blanked
    vga::write_at(
        row,
        0,
        &[Cell {
            byte: b'G',
            color: ColorCode::new(Color::Black, Color::White),
        }],
    );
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
fn echo_shows_control_characters_as_the_placeholder() {
    let mut terminal = Terminal::new();
    terminal.echo(Key::Char('\n'));
    terminal.echo(Key::Char('\u{1b}'));
    assert_eq!(terminal.char_at(0, 0), PLACEHOLDER);
    assert_eq!(terminal.char_at(0, 1), PLACEHOLDER);
    assert_eq!(terminal.cursor(), (0, 2));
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
}

// Apart from the test above: two 20 KB Terminals alive in one frame would strain the stack.
#[test_case]
fn backspace_on_an_empty_terminal_does_nothing() {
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
fn enter_right_after_a_full_line_ends_it_for_backspace() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    terminal.print("\n"); // absorbed: the cursor is already on the next line
    terminal.backspace();
    assert_eq!(terminal.cursor(), (1, 0));
    assert_eq!(terminal.char_at(0, 79), b'9');
}

#[test_case]
fn backspace_crosses_a_wrap_after_the_oldest_line_was_dropped() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, CAPACITY - 1);
    for _ in 0..8 {
        terminal.print("0123456789"); // the wrap drops the oldest kept line
    }
    let kept = terminal.kept_lines();
    terminal.backspace();
    assert_eq!(terminal.kept_lines(), kept - 1);
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 79));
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

#[test_case]
fn rewrite_input_replaces_the_rest_of_the_line_and_places_the_cursor() {
    let mut terminal = Terminal::new();
    terminal.print("> a long line typed before");
    terminal.rewrite_input(2, "abc", 1);
    assert_eq!(terminal.char_at(0, 1), b' ');
    assert_eq!(terminal.char_at(0, 2), b'a');
    assert_eq!(terminal.char_at(0, 4), b'c');
    assert_eq!(terminal.char_at(0, 5), b' ');
    assert_eq!(terminal.char_at(0, WIDTH - 1), b' ');
    assert_eq!(terminal.cursor(), (0, 3));
    terminal.print("\n"); // ends the line normally
    assert_eq!(terminal.cursor(), (1, 0));
}

#[test_case]
fn rewrite_input_returns_the_view_and_the_hardware_cursor_to_the_input() {
    for _ in 0..30 {
        kprintln!("filler");
    }
    echo(Key::PageUp);
    rewrite_input(0, "xyz", 3);
    let (row, col) = TERMINALS.lock().active().cursor();
    assert_eq!(vga::hardware_cursor(), (row, 3));
    assert_eq!(col, 3);
    assert!(vga::cursor_visible());
    assert_eq!(&vga_bytes_of_row(row)[..4], b"xyz ");
    kprintln!();
}

/// Prints `n` lines, line `i` starting with byte `i + 11` (never `\n`), for `n` up to 245.
#[cfg(test)]
fn print_numbered_lines(terminal: &mut Terminal, n: usize) {
    for i in 0..n {
        terminal.write_byte(i as u8 + 11);
        terminal.print("\n");
    }
}

#[test_case]
fn the_cursor_stops_at_the_last_row_and_the_newest_line_stays_visible() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, HEIGHT - 1);
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 0));
    assert_eq!(terminal.char_at(0, 0), 11);
    terminal.print("\n");
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 0));
    assert_eq!(terminal.char_at(HEIGHT - 2, 0), b' '); // the line the cursor was on
    assert_eq!(terminal.char_at(0, 0), 12); // the first line scrolled off
}

#[test_case]
fn a_new_line_after_scrolling_is_blank() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 40);
    assert_eq!(terminal.char_at(HEIGHT - 1, 0), b' ');
}

#[test_case]
fn clear_blanks_the_terminal_and_empties_the_scrollback() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 40);
    for _ in 0..WIDTH {
        terminal.print("x"); // ends on an automatic wrap
    }
    terminal.page_up();
    let yellow = ColorCode::new(Color::Yellow, Color::Black);
    terminal.set_color(yellow);
    terminal.clear();
    assert_eq!(terminal.cursor(), (0, 0));
    assert_eq!(terminal.kept_lines(), 1);
    assert_eq!(terminal.char_at(0, 0), b' ');
    assert_eq!(terminal.color_at(0, WIDTH - 1), yellow);
    terminal.print("\n"); // not swallowed as the end of the wrapped line
    assert_eq!(terminal.cursor(), (1, 0));
}

#[test_case]
fn a_new_line_takes_the_current_colour() {
    let blue = ColorCode::new(Color::White, Color::Blue);
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 30);
    terminal.set_color(blue);
    terminal.print("\n");
    assert_eq!(terminal.color_at(HEIGHT - 1, WIDTH - 1), blue);
}

#[test_case]
fn the_last_hundred_lines_above_the_screen_are_kept() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 200);
    assert_eq!(terminal.kept_lines(), CAPACITY);
    // 200 lines printed, the 76 oldest dropped: lines 76..=199 stay, then the cursor's.
    assert_eq!(terminal.kept_line_start(0), 76 + 11);
    assert_eq!(terminal.kept_line_start(CAPACITY - 2), 199 + 11);
}

#[test_case]
fn the_ring_wraps_around_repeatedly() {
    let mut terminal = Terminal::new();
    for _ in 0..5 {
        print_numbered_lines(&mut terminal, 200);
    }
    assert_eq!(terminal.kept_lines(), CAPACITY);
    assert_eq!(terminal.kept_line_start(0), 76 + 11);
    assert_eq!(terminal.char_at(HEIGHT - 2, 0), 199 + 11);
}

#[test_case]
fn lines_are_dropped_only_once_the_ring_is_full() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, CAPACITY - 1);
    assert_eq!(terminal.kept_lines(), CAPACITY);
    assert_eq!(terminal.kept_line_start(0), 11);
    print_numbered_lines(&mut terminal, 1);
    assert_eq!(terminal.kept_line_start(0), 12);
}

#[test_case]
fn wrapping_a_long_line_also_scrolls() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, HEIGHT - 1);
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 0));
    assert_eq!(terminal.char_at(HEIGHT - 2, 79), b'9');
}

/// The VGA buffer's characters on `row`.
#[cfg(test)]
fn vga_bytes_of_row(row: usize) -> [u8; WIDTH] {
    core::array::from_fn(|col| vga::read_at(row, col).byte)
}

#[test_case]
fn function_keys_switch_the_active_terminal_and_restore_it_exactly() {
    echo(Key::Function(1));
    kprintln!("one");
    let cursor1 = TERMINALS.lock().active().cursor();
    let shown1: [[u8; WIDTH]; HEIGHT] = core::array::from_fn(vga_bytes_of_row);

    echo(Key::Function(2));
    assert_eq!(active(), 1);
    assert_ne!(&vga_bytes_of_row(cursor1.0 - 1)[..3], b"one");
    kprint!("\ntwo"); // at the start of a line, whatever earlier tests left on Terminal 2
    let cursor2 = TERMINALS.lock().active().cursor();
    assert_eq!(&vga_bytes_of_row(cursor2.0)[..3], b"two");
    assert_eq!(vga::hardware_cursor(), cursor2);

    echo(Key::Function(1));
    assert_eq!(active(), 0);
    let shown_again: [[u8; WIDTH]; HEIGHT] = core::array::from_fn(vga_bytes_of_row);
    assert!(shown1 == shown_again);
    assert_eq!(vga::hardware_cursor(), cursor1);
}

#[test_case]
fn output_and_input_reach_only_the_active_terminal() {
    echo(Key::Function(3));
    echo(Key::Char('q'));
    kprint!("w");
    {
        let terminals = TERMINALS.lock();
        let active = terminals.active;
        for (i, terminal) in terminals.all.iter().enumerate() {
            let (row, col) = terminal.cursor();
            let typed = col >= 2 && terminal.char_at(row, col - 2) == b'q';
            assert_eq!(typed, i == active);
        }
    }
    echo(Key::Function(1));
}

#[test_case]
fn each_terminal_keeps_its_own_colour() {
    let white_on_red = ColorCode::new(Color::White, Color::Red);
    echo(Key::Function(4));
    set_color(white_on_red);
    echo(Key::Function(1));
    set_color(ColorCode::DEFAULT);
    kprintln!("x");
    echo(Key::Function(4));
    kprintln!("\ny"); // on a line of its own, whatever earlier tests left on Terminal 4
    let (row, _) = TERMINALS.lock().active().cursor();
    assert_eq!(
        vga::read_at(row - 1, 0),
        Cell {
            byte: b'y',
            color: white_on_red
        }
    );
    echo(Key::Function(1));
    set_color(ColorCode::DEFAULT);
}

#[test_case]
fn unknown_function_keys_and_the_active_ones_own_key_do_nothing() {
    echo(Key::Function(1));
    kprint!("keep");
    let before = vga::hardware_cursor();
    echo(Key::Function(0));
    echo(Key::Function(COUNT as u8 + 1));
    echo(Key::Function(255));
    echo(Key::Function(1));
    assert_eq!(active(), 0);
    assert_eq!(vga::hardware_cursor(), before);
    assert_eq!(&vga_bytes_of_row(before.0)[before.1 - 4..before.1], b"keep");
}

#[test_case]
fn a_panic_would_show_on_terminal_1_even_from_another() {
    echo(Key::Function(3));
    // SAFETY: nothing holds the lock; this test is the only user of the Terminals.
    unsafe { print_panic(format_args!("boom")) };
    assert_eq!(active(), 0);
    let (row, _) = TERMINALS.lock().active().cursor();
    assert_eq!(&vga_bytes_of_row(row - 1)[..4], b"boom");
}

/// The byte at the top row of the view, for the scrolling tests.
#[cfg(test)]
fn top(terminal: &Terminal) -> u8 {
    terminal.char_at(0, 0)
}

#[test_case]
fn page_up_shows_older_lines_a_page_at_a_time() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    let bottom = top(&terminal);
    terminal.page_up();
    assert_eq!(top(&terminal), bottom - 24);
    terminal.page_up();
    assert_eq!(top(&terminal), bottom - 36); // only 36 lines above the screen: clamped
}

#[test_case]
fn page_up_stops_at_the_oldest_line_kept() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 200);
    for _ in 0..10 {
        terminal.page_up();
    }
    assert_eq!(top(&terminal), terminal.kept_line_start(0));
    assert_eq!(terminal.view, SCROLLBACK);
}

#[test_case]
fn page_up_does_nothing_while_everything_fits() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 10);
    terminal.page_up();
    assert_eq!(top(&terminal), 11);
    assert_eq!(terminal.view, 0);
}

#[test_case]
fn page_down_moves_back_to_the_newest_output() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 100);
    let bottom = top(&terminal);
    terminal.page_up();
    terminal.page_up();
    terminal.page_down();
    assert_eq!(top(&terminal), bottom - 24);
    terminal.page_down();
    assert_eq!(top(&terminal), bottom);
    terminal.page_down();
    assert_eq!(top(&terminal), bottom);
}

#[test_case]
fn output_while_scrolled_up_keeps_the_same_lines_in_view() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    terminal.page_up();
    let shown = top(&terminal);
    print_numbered_lines(&mut terminal, 3);
    assert_eq!(top(&terminal), shown);
    terminal.page_down();
    terminal.page_down();
    assert_eq!(terminal.view, 0);
}

#[test_case]
fn output_at_the_scrollback_limit_clamps_the_view() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 200);
    for _ in 0..10 {
        terminal.page_up();
    }
    print_numbered_lines(&mut terminal, 5);
    assert_eq!(terminal.view, SCROLLBACK);
    assert_eq!(top(&terminal), terminal.kept_line_start(0));
}

#[test_case]
fn typing_returns_the_view_to_the_bottom_before_echoing() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    for key in [Key::Char('a'), Key::Enter, Key::Backspace] {
        terminal.echo(Key::PageUp);
        assert_ne!(terminal.view, 0);
        terminal.echo(key);
        assert_eq!(terminal.view, 0);
    }
    terminal.echo(Key::PageUp);
    terminal.echo(Key::Char('z'));
    assert_eq!(terminal.char_at(HEIGHT - 1, 0), b'z');
}

#[test_case]
fn page_keys_scroll_the_view_when_echoed() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    terminal.echo(Key::PageUp);
    assert_eq!(terminal.view, 24);
    terminal.echo(Key::PageDown);
    assert_eq!(terminal.view, 0);
}

#[test_case]
fn the_hardware_cursor_is_hidden_while_its_line_is_off_the_vga_buffer() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    terminal.show();
    assert!(vga::cursor_visible());
    terminal.echo(Key::PageUp);
    terminal.show();
    assert!(!vga::cursor_visible());
    assert_eq!(vga::read_at(0, 0).byte, top(&terminal));
    terminal.echo(Key::PageDown);
    terminal.show();
    assert!(vga::cursor_visible());
    assert_eq!(vga::hardware_cursor(), (HEIGHT - 1, 0));
}

#[test_case]
fn a_panic_is_shown_even_if_terminal_1_was_scrolled_up() {
    for _ in 0..30 {
        kprintln!("filler");
    }
    echo(Key::PageUp);
    assert!(TERMINALS.lock().active().view > 0);
    // SAFETY: nothing holds the lock; this test is the only user of the Terminals.
    unsafe { print_panic(format_args!("seen")) };
    assert_eq!(TERMINALS.lock().active().view, 0);
    assert_eq!(&last_printed_line().map(|cell| cell.byte)[..4], b"seen");
}
