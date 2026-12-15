use super::*;
use crate::signal::{cancel, deliver, fire_due, list, schedule};
use crate::terminal::last_printed_line;
use crate::testing::Buffer;

const USAGE: &str = "usage: signal list | raise <n> | in <ticks> <n>\n";

fn run(line: &str) -> Buffer<512> {
    let mut out = Buffer::default();
    super::super::run(line, &mut out);
    out
}

/// Cancels every timer and drops the Signals' callbacks, so tests don't see each other's.
fn clean() {
    let mut ids = [None; 16];
    let mut n = 0;
    list(|timer| {
        ids[n] = Some(timer.id);
        n += 1;
    });
    ids.iter().flatten().for_each(|&id| _ = cancel(id));
    for n in 0..=MAX_USER {
        signal::unregister(Signal::User(n));
    }
    deliver();
    take_notice();
}

fn shown() -> bool {
    let line = last_printed_line().map(|cell| cell.byte);
    line.starts_with(b"signal received: User(1)")
}

#[test_case]
fn raise_delivers_the_signal_to_the_demo_callback_on_a_fresh_line() {
    clean();
    crate::kprint!("kfs> ");
    assert_eq!(run("signal raise 1").as_str(), "");
    assert!(!take_notice());
    deliver();
    assert!(shown());
    assert!(take_notice());
    assert!(!take_notice());
    clean();
}

#[test_case]
fn in_schedules_the_signal_and_list_shows_it() {
    clean();
    let now = pit::ticks();
    assert_eq!(run("signal in 100 1").as_str(), "User(1) in 100 Ticks\n");
    let listing = run("signal list");
    let mut lines = listing.as_str().lines();
    assert_eq!(lines.next(), Some(&*alloc::format!("ticks={now}")));
    let due = now.wrapping_add(100);
    assert_eq!(
        lines.next(),
        Some(&*alloc::format!("User(1) due={due} (in 100) once"))
    );
    assert_eq!(lines.next(), None);
    fire_due(now.wrapping_add(99));
    deliver();
    assert!(!take_notice());
    fire_due(due);
    deliver();
    assert!(shown());
    assert_eq!(run("signal list").as_str().lines().nth(1), Some("no timer"));
    clean();
}

#[test_case]
fn list_with_no_timer_says_so() {
    clean();
    let listing = run("signal list");
    assert!(listing.as_str().ends_with("no timer\n"));
}

#[test_case]
fn in_says_so_when_the_table_is_full() {
    clean();
    while schedule(Signal::User(9), 50).is_some() {}
    assert_eq!(run("signal in 5 1").as_str(), "no free timer\n");
    clean();
}

#[test_case]
fn bad_arguments_get_the_usage_and_change_nothing() {
    clean();
    for line in [
        "signal",
        "signal list x",
        "signal raise",
        "signal raise 1 2",
        "signal raise 30",
        "signal raise 255",
        "signal raise 4294967295",
        "signal raise 99999999999",
        "signal raise -1",
        "signal raise x",
        "signal in",
        "signal in 5",
        "signal in 5 30",
        "signal in x 1",
        "signal in 2147483648 1",
        "signal in 5 1 1",
        "signal now",
    ] {
        assert_eq!(run(line).as_str(), USAGE, "{line}");
    }
    assert!(!crate::signal::pending());
    assert!(run("signal list").as_str().ends_with("no timer\n"));
}

#[test_case]
fn the_largest_n_and_delay_are_accepted() {
    clean();
    assert_eq!(
        run("signal in 2147483647 29").as_str(),
        "User(29) in 2147483647 Ticks\n"
    );
    assert_eq!(run("signal in 0x10 0").as_str(), "User(0) in 16 Ticks\n");
    clean();
}
