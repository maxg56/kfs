//! `get_line`: waits for keys and returns the line typed, on Enter.

use core::fmt::Write as _;

use super::{dump_stack, idle};
use crate::drivers::keyboard::{self, Key};
use crate::drivers::vga::WIDTH;
use crate::shell::editor::{Edit, LINE_MAX, LineEditor};
use crate::terminal::{self, Writer};

/// Characters of the prompt that get shown: the rest is cut, so a long prompt leaves room
/// for a line of at least `WIDTH - 1 - PROMPT_MAX` characters.
const PROMPT_MAX: usize = 40;

/// Shows `prompt` on a fresh line of the Active Terminal, then waits for keys and edits a
/// line (Backspace, Delete, Left, Right, Home, End) until Enter; copies the line into `buf`
/// and returns its length. The Enter's newline is printed; the line is not NUL-terminated.
///
/// The line is at most `buf.len()`, [`LINE_MAX`] and what fits the row after the prompt
/// (leaving the last column free) characters: past that, typing is ignored. An empty line
/// gives 0, so does an empty `buf`. Only the first [`PROMPT_MAX`] printable ASCII characters
/// of the prompt are shown. Tab, Up, Down, PgUp, PgDn and the other function keys do
/// nothing, since there is no completion, no history and no Shell here.
///
/// While it waits it does what the `kmain` loop does (`input::idle`): the Signals are
/// delivered, the `write` output is drained, and the CPU sleeps with the race-free check.
/// After the `signal` command's callback prints, the prompt and the line are drawn again below
/// its message, as after F12; if another Terminal is active then, the message shows there and
/// nothing is redrawn. Output from any other callback lands at the cursor, over the line.
///
/// F1-F4 switch the Active Terminal and F12 dumps the stack, as in `dispatch`. The line
/// belongs to the Terminal that was active at the call: while another is active the line
/// is not drawn there, keys that edit it (Enter included) are ignored, and switching back
/// redraws it. After F12 on that Terminal the prompt and the line are drawn again below the
/// dump. F12 on another Terminal dumps there, without a redraw (that Terminal's Shell is
/// waiting for this call).
///
/// Call it only from the `kmain` loop's context, that is from a Shell command run by
/// `dispatch`: that is what keeps the `kmain` loop the only consumer of the key queue (see
/// the `Keyboard` static). Never from an interrupt callback, which would run beside the
/// loop's own `next_key`, nor from a Signal callback, which `idle` runs and could so call
/// `get_line` inside `get_line`. No lock is held while it waits or prints.
pub fn get_line(prompt: &str, buf: &mut [u8]) -> usize {
    read_line(prompt, buf, keyboard::next_key, |redraw| idle(redraw))
}

/// [`get_line`] with its keys from `next_key` and its waiting done by `idle`, which is
/// called each time `next_key` gives `None`, before the next try, with what redraws the line
/// after a message covered it.
pub(super) fn read_line(
    prompt: &str,
    buf: &mut [u8],
    mut next_key: impl FnMut() -> Option<Key>,
    mut idle: impl FnMut(&dyn Fn()),
) -> usize {
    let mut shown = [0u8; PROMPT_MAX];
    let mut shown_len = 0;
    for c in prompt
        .bytes()
        .filter(|c| matches!(c, b' '..=b'~'))
        .take(PROMPT_MAX)
    {
        shown[shown_len] = c;
        shown_len += 1;
    }
    let prompt = core::str::from_utf8(&shown[..shown_len]).unwrap_or_default();
    let capacity = buf.len().min(LINE_MAX).min(WIDTH - 1 - prompt.len());
    let origin = terminal::active();
    let mut editor = LineEditor::new();

    redraw(&editor, prompt);
    loop {
        let Some(key) = next_key() else {
            idle(&|| {
                if terminal::active() == origin {
                    redraw(&editor, prompt);
                }
            });
            continue;
        };
        match key {
            Key::Function(n) => {
                if n == 12 {
                    dump_stack();
                    if terminal::active() == origin {
                        redraw(&editor, prompt);
                    }
                } else {
                    terminal::echo(key);
                    if terminal::active() == origin {
                        show(&editor, prompt);
                    }
                }
            }
            _ if terminal::active() != origin => {}
            Key::Char(_) if editor.as_str().len() >= capacity => {}
            Key::Char(_)
            | Key::Backspace
            | Key::Delete
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End
            | Key::Enter => match editor.key(key) {
                Edit::Ignored => {}
                Edit::Changed => show(&editor, prompt),
                Edit::Line(line) => {
                    terminal::echo(Key::Enter);
                    buf[..line.len()].copy_from_slice(line.as_bytes());
                    return line.len();
                }
            },
            _ => {}
        }
    }
}

/// Draws the prompt and the line on a fresh line.
fn redraw(editor: &LineEditor, prompt: &str) {
    terminal::fresh_line(); // the input is rewritten from the prompt's end
    let _ = Writer.write_str(prompt);
    show(editor, prompt);
}

fn show(editor: &LineEditor, prompt: &str) {
    terminal::rewrite_input(prompt.len(), editor.as_str(), editor.cursor());
}

#[cfg(test)]
mod tests;
