//! The Shell's `signal`: demo of the Signals and of the scheduled ones.
//!
//! `<n>` is the number of a `User` Signal, 0 to `signal::MAX_USER`: the Shell registers a
//! demo callback for it, which prints `signal received: User(n)` when the `kmain` loop
//! delivers it. That callback has no access to the [`Shell`](crate::shell::Shell), so it
//! only starts a fresh line, prints, and leaves a notice; `input::idle` then has its caller (the
//! loop, or `get_line` while `read` waits) rewrite the prompt and the line being typed under
//! the message. The half-typed prompt line above the message stays on screen: simple, and no
//! typed key is lost.

use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

use super::Usage;
use crate::drivers::pit;
use crate::shell::parse::parse_number;
use crate::signal::{self, MAX_DELAY, MAX_USER, Signal};
use crate::{kprintln, terminal};

/// Set by the demo callback, cleared by [`take_notice`].
static PRINTED: AtomicBool = AtomicBool::new(false);

/// Whether the demo callback printed since the last call: the line being typed is then redrawn.
pub fn take_notice() -> bool {
    PRINTED.swap(false, Ordering::AcqRel)
}

/// The demo callback: runs from the `kmain` loop with no lock held, so it may print.
fn received(sig: Signal) {
    terminal::fresh_line();
    kprintln!("signal received: {sig:?}");
    PRINTED.store(true, Ordering::Release);
}

/// `User(n)` for the word `n`, a decimal or hexadecimal number up to `MAX_USER`.
fn user(word: &str) -> Result<Signal, Usage> {
    match parse_number(word) {
        Some(n) if n <= u32::from(MAX_USER) => Ok(Signal::User(n as u8)),
        _ => Err(Usage),
    }
}

/// `signal list`, `signal raise <n>` or `signal in <ticks> <n>`: lists the scheduled Signals,
/// raises `User(n)` now, or schedules it `ticks` Ticks from now (0 to `MAX_DELAY`, about 248
/// days). The next `kmain` loop turn delivers it to the demo callback.
///
/// # Errors
///
/// [`Usage`] for any other form, an `n` past `MAX_USER` or `ticks` past `MAX_DELAY`.
pub fn signal(args: &str, out: &mut dyn fmt::Write) -> Result<(), Usage> {
    let mut words = args.split_ascii_whitespace();
    let words = [words.next(), words.next(), words.next(), words.next()];
    match words {
        [Some("list"), None, ..] => list(out),
        [Some("raise"), Some(n), None, None] => {
            let sig = user(n)?;
            signal::register(sig, received);
            signal::raise(sig);
        }
        [Some("in"), Some(ticks), Some(n), None] => {
            let ticks = parse_number(ticks)
                .filter(|&t| t <= MAX_DELAY)
                .ok_or(Usage)?;
            let sig = user(n)?;
            signal::register(sig, received);
            let _ = match signal::schedule(sig, ticks) {
                Some(_) => writeln!(out, "{sig:?} in {ticks} Ticks"),
                None => writeln!(out, "no free timer"),
            };
        }
        _ => return Err(Usage),
    }
    Ok(())
}

fn list(out: &mut dyn fmt::Write) {
    let now = pit::ticks();
    let _ = writeln!(out, "ticks={now}");
    let mut armed = 0;
    signal::list(|timer| {
        armed += 1;
        let _ = write!(
            out,
            "{:?} due={} (in {})",
            timer.sig,
            timer.due,
            timer.due.wrapping_sub(now)
        );
        let _ = match timer.period {
            0 => writeln!(out, " once"),
            period => writeln!(out, " every {period}"),
        };
    });
    if armed == 0 {
        let _ = writeln!(out, "no timer");
    }
}

#[cfg(test)]
mod tests;
