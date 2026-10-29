use crate::terminal;
use crate::testing::ShouldPanic;

/// The last line printed on the VGA buffer is the panic, in red, naming this file.
fn shows_in_red(message: &[u8]) {
    let line = terminal::last_printed_line();
    let text = line.map(|cell| cell.byte);
    let prefix = b"kernel panic at ";
    let location = file!().as_bytes();
    assert!(text.starts_with(prefix), "no panic on the last line");
    assert!(text[prefix.len()..].starts_with(location), "wrong location");
    assert!(
        text.windows(message.len()).any(|w| w == message),
        "message missing"
    );
    let red = terminal::PANIC_COLOR;
    assert!(
        line.iter()
            .all(|cell| cell.color == red || cell.byte == b' ')
    );
    assert_eq!(line[0].color, red);
}

#[test_case]
static A_DELIBERATE_PANIC_IS_SHOWN_IN_RED: ShouldPanic = ShouldPanic {
    name: "kernel::panic::a_deliberate_panic_is_shown_in_red",
    test: || panic!("deliberate panic {}", 42),
    check: || shows_in_red(b": deliberate panic 42"),
};

#[test_case]
static A_PANIC_HOLDING_THE_TERMINAL_LOCK_STILL_SHOWS: ShouldPanic = ShouldPanic {
    name: "kernel::panic::a_panic_holding_the_terminal_lock_still_shows",
    test: || terminal::with_lock_held(|| panic!("panic under the lock")),
    check: || shows_in_red(b": panic under the lock"),
};
