use super::*;
use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, HEIGHT};
use crate::terminal::{active, echo, last_printed_line, vga_bytes_of_row};
use fmt::Write as _;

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
fn a_panic_would_show_on_terminal_1_even_from_another() {
    echo(Key::Function(3));
    // SAFETY: nothing holds the lock; this test is the only user of the Terminals.
    drop(unsafe { PanicWriter::new(format_args!("boom")) });
    assert_eq!(active(), 0);
    let (row, _) = TERMINALS.lock().active().cursor();
    assert_eq!(&vga_bytes_of_row(row - 1)[..4], b"boom");
}

#[test_case]
fn a_panic_is_shown_even_if_terminal_1_was_scrolled_up() {
    for _ in 0..30 {
        kprintln!("filler");
    }
    echo(Key::PageUp);
    assert!(TERMINALS.lock().active().view > 0);
    // SAFETY: nothing holds the lock; this test is the only user of the Terminals.
    drop(unsafe { PanicWriter::new(format_args!("seen")) });
    assert_eq!(TERMINALS.lock().active().view, 0);
    assert_eq!(&last_printed_line().map(|cell| cell.byte)[..4], b"seen");
}

#[test_case]
fn a_kernel_error_is_shown_even_if_the_active_terminal_was_scrolled_up() {
    for _ in 0..30 {
        kprintln!("filler");
    }
    echo(Key::PageUp);
    print_error(format_args!("seen"));
    assert_eq!(TERMINALS.lock().active().view, 0);
    assert_eq!(
        &last_printed_line().map(|cell| cell.byte)[..18],
        b"kernel error: seen"
    );
}

#[test_case]
fn a_panic_keeps_its_message_on_the_vga_buffer() {
    // SAFETY: nothing holds the lock; this test is the only user of the Terminals.
    let mut out = unsafe { PanicWriter::new(format_args!("top")) };
    let written = (0..HEIGHT)
        .take_while(|i| writeln!(out, "line {i}").is_ok())
        .count();
    drop(out);
    // The message, then lines down to the cursor's row, the last one, left blank.
    assert_eq!(written, HEIGHT - 2);
    assert_eq!(&vga_bytes_of_row(0)[..3], b"top");
    assert_eq!(&vga_bytes_of_row(HEIGHT - 2)[..7], b"line 22");
}
