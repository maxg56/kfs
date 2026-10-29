//! The entry point of keys: the `kmain` loop hands each key it takes from the key queue
//! to [`dispatch`].

use crate::drivers::keyboard::Key;
use crate::shell::Shell;
use crate::{stack, terminal};

/// Acts on a key press: F12 dumps and traces the Kernel stack, then the Shell shows its
/// prompt again; every other key goes to the Shell. Runs with no lock held, so what it
/// calls may print.
pub fn dispatch(shell: &mut Shell, key: Key) {
    match key {
        Key::Function(12) => {
            // On a fresh line, so the output fits the VGA buffer; a Terminal never fails a write.
            use core::fmt::Write as _;
            let mut out = terminal::Writer;
            let _ = out
                .write_str("\n")
                .and_then(|()| stack::dump(&mut out))
                .and_then(|()| stack::trace(&mut out));
            drop(out);
            shell.redraw();
        }
        _ => shell.key(key),
    }
}

#[cfg(test)]
mod tests;
