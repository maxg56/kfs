mod get_line;

use crate::drivers::keyboard::{self, Key};
use crate::shell::{self, Shell};
use crate::{arch, signal, stack, syscall, terminal};

pub use get_line::get_line;

/// Acts on a key press: F12 dumps and traces the Kernel stack, then the Shell shows its
/// prompt again; every other key goes to the Shell. Runs with no lock held, so what it
/// calls may print.
pub fn dispatch(shell: &mut Shell, key: Key) {
    match key {
        Key::Function(12) => {
            dump_stack();
            shell.redraw();
        }
        _ => shell.key(key),
    }
}

/// F12's output: the stack dump then the trace, on a fresh line so it fits the VGA buffer.
/// Runs with no lock held; a Terminal never fails a write.
fn dump_stack() {
    use core::fmt::Write as _;
    let mut out = terminal::Writer;
    let _ = out
        .write_str("\n")
        .and_then(|()| stack::dump(&mut out))
        .and_then(|()| stack::trace(&mut out));
}

/// What the `kmain` loop does when the key queue is empty, and what [`get_line()`] does while
/// it waits for a key: [`catch_up`], then sleep until the next interrupt unless something is
/// pending. The check and the sleep are one step (`sti; hlt`), so what an interrupt leaves
/// after the check isn't missed. Runs with no lock held, in the loop's context only (see
/// `get_line`).
pub fn idle(redraw: impl FnOnce()) {
    catch_up(redraw);
    arch::x86::wait_for_interrupt_unless(work_pending);
}

/// Delivers the pending Signals (after the keys, which may raise some; before the wait, which
/// a pending one skips), drains the `write` output (a command or a callback may have called
/// `write`), then calls `redraw` if the `signal` command's callback printed: its message left
/// the line being typed above it. `redraw` is the caller's, since only the caller knows whose
/// line that is: the Shell's in the `kmain` loop, its own in [`get_line()`].
fn catch_up(redraw: impl FnOnce()) {
    signal::deliver();
    syscall::drain();
    if shell::signal_printed() {
        redraw();
    }
}

/// Whether the `kmain` loop still has something to do: it runs with interrupts off, right
/// before the loop would sleep, so whatever an interrupt left for the loop must show here.
pub fn work_pending() -> bool {
    keyboard::has_key() || signal::pending() || syscall::output_pending()
}

#[cfg(test)]
mod tests;
