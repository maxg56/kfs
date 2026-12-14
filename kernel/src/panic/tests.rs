use crate::drivers::vga::{self, HEIGHT, WIDTH};
use crate::kprintln;
use crate::terminal::{self, last_printed_line, vga_bytes_of_row};
use crate::testing::ShouldPanic;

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

/// The panic screen's stack part: the trace's first line, then the dump's header, both
/// to be found in the copy the panic saved.
fn shows_the_saved_stack() {
    let row = (0..HEIGHT)
        .rev()
        .find(|&row| vga_bytes_of_row(row).starts_with(b"kernel panic: "))
        .expect("no panic on the VGA buffer");
    let hex = |bytes: &[u8]| u32::from_str_radix(core::str::from_utf8(bytes).unwrap(), 16).unwrap();
    // "#0 ret=0x........ ebp=0x........ name+0x..", the rest of the line being the name.
    let frame = vga_bytes_of_row(row + 4);
    let (ret, ebp) = (hex(&frame[9..17]), hex(&frame[24..32]) as usize);
    crate::stack::with_saved(|saved| {
        assert_eq!(saved.word_at(ebp + 4), Some(ret), "trace not from the copy");
        assert_eq!(saved.bounds(), crate::arch::x86::stack_bounds());
        let header = (row + 5..HEIGHT)
            .map(vga_bytes_of_row)
            .find(|line| line.starts_with(b"ESP 0x"))
            .expect("no stack dump");
        assert_eq!(hex(&header[6..14]) as usize, saved.esp());
        assert_eq!(hex(&header[22..30]) as usize, saved.ebp());
    });
}

#[test_case]
static THE_PANIC_SCREEN_SHOWS_THE_TRACE_AND_DUMP_OF_THE_SAVED_STACK: ShouldPanic = ShouldPanic {
    name: "kernel::panic::the_panic_screen_shows_the_trace_and_dump_of_the_saved_stack",
    test: || panic!("saved stack"),
    check: shows_the_saved_stack,
};
