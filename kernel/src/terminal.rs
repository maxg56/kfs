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

#[cfg(test)]
mod tests;
