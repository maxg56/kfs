use crate::drivers::vga::{self, HEIGHT, WIDTH};
use crate::kprintln;
use crate::terminal::{self, last_printed_line, vga_bytes_of_row};
use crate::testing::ShouldPanic;

/// The panic screen is on the VGA buffer, its message the lowest one: the message in
/// red, naming this file, then three rows of registers, then the stack trace.
fn shows_the_panic_screen(message: &[u8]) {
    let prefix = b"kernel panic: ";
    let row = (0..HEIGHT)
        .rev()
        .find(|&row| vga_bytes_of_row(row).starts_with(prefix))
        .expect("no panic on the VGA buffer");
    let text = &vga_bytes_of_row(row)[prefix.len()..];
    assert!(text.starts_with(message), "message missing");
    let location = &text[message.len()..];
    assert!(location.starts_with(b" at ") && location[4..].starts_with(file!().as_bytes()));
    let red = terminal::PANIC_COLOR;
    let mut cells = (0..WIDTH).map(|col| vga::read_at(row, col));
    assert!(cells.all(|cell| cell.color == red || cell.byte == b' '));
    assert_eq!(vga::read_at(row, 0).color, red);
    let control = vga_bytes_of_row(row + 3);
    assert!(control.starts_with(b"CR0=") && control[13..].starts_with(b"CR2="));
    assert!(control[26..].starts_with(b"CR3="));
    assert!(
        vga_bytes_of_row(row + 4).starts_with(b"#0 ret=0x"),
        "no stack trace"
    );
}

#[test_case]
static A_DELIBERATE_PANIC_SHOWS_THE_PANIC_SCREEN: ShouldPanic = ShouldPanic {
    name: "kernel::panic::a_deliberate_panic_shows_the_panic_screen",
    test: || panic!("deliberate panic {}", 42),
    check: || shows_the_panic_screen(b"deliberate panic 42"),
};

#[test_case]
static A_PANIC_HOLDING_THE_TERMINAL_LOCK_STILL_SHOWS: ShouldPanic = ShouldPanic {
    name: "kernel::panic::a_panic_holding_the_terminal_lock_still_shows",
    test: || terminal::with_lock_held(|| panic!("panic under the lock")),
    check: || shows_the_panic_screen(b"panic under the lock"),
};

#[test_case]
fn a_kernel_error_is_shown_and_execution_carries_on() {
    kernel_error!("bad free of {:#x}", 0x1234);
    let line = last_printed_line();
    assert!(
        line.map(|cell| cell.byte)
            .starts_with(b"kernel error: bad free of 0x1234 ")
    );
    assert_eq!(line[0].color, terminal::ERROR_COLOR);
    kprintln!("after");
    assert!(
        last_printed_line()
            .map(|cell| cell.byte)
            .starts_with(b"after ")
    );
}
