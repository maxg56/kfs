use super::*;
use crate::drivers::keyboard::Key;
use crate::drivers::vga::{self, HEIGHT, WIDTH};
use crate::terminal::{active, echo, vga_bytes_of_row};
use crate::{kprint, kprintln};

#[test_case]
fn function_keys_switch_the_active_terminal_and_restore_it_exactly() {
    echo(Key::Function(1));
    kprintln!("one");
    let cursor1 = TERMINALS.lock().active().cursor();
    let shown1: [[u8; WIDTH]; HEIGHT] = core::array::from_fn(vga_bytes_of_row);

    echo(Key::Function(2));
    assert_eq!(active(), 1);
    assert_ne!(&vga_bytes_of_row(cursor1.0 - 1)[..3], b"one");
    kprint!("\ntwo"); // at the start of a line, whatever earlier tests left on Terminal 2
    let cursor2 = TERMINALS.lock().active().cursor();
    assert_eq!(&vga_bytes_of_row(cursor2.0)[..3], b"two");
    assert_eq!(vga::hardware_cursor(), cursor2);

    echo(Key::Function(1));
    assert_eq!(active(), 0);
    let shown_again: [[u8; WIDTH]; HEIGHT] = core::array::from_fn(vga_bytes_of_row);
    assert!(shown1 == shown_again);
    assert_eq!(vga::hardware_cursor(), cursor1);
}

#[test_case]
fn output_and_input_reach_only_the_active_terminal() {
    echo(Key::Function(3));
    echo(Key::Char('q'));
    kprint!("w");
    {
        let terminals = TERMINALS.lock();
        let active = terminals.active;
        for (i, terminal) in terminals.all.iter().enumerate() {
            let (row, col) = terminal.cursor();
            let typed = col >= 2 && terminal.char_at(row, col - 2) == b'q';
            assert_eq!(typed, i == active);
        }
    }
    echo(Key::Function(1));
}
