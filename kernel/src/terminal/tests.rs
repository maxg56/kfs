use super::*;
use crate::{kprint, kprintln};

#[test_case]
fn set_color_applies_to_what_the_active_terminal_prints_next() {
    let white_on_red = ColorCode::new(Color::White, Color::Red);
    kprintln!();
    set_color(white_on_red);
    kprintln!("hot");
    set_color(ColorCode::DEFAULT);
    kprintln!("cold");
    let (row, _) = TERMINALS.lock().active().cursor();
    let hot = vga::read_at(row - 2, 0);
    let cold = vga::read_at(row - 1, 0);
    assert_eq!(
        hot,
        Cell {
            byte: b'h',
            color: white_on_red
        }
    );
    assert_eq!(
        cold,
        Cell {
            byte: b'c',
            color: ColorCode::DEFAULT
        }
    );
}

#[test_case]
fn init_replaces_what_was_on_the_vga_buffer() {
    kprintln!();
    let (row, _) = TERMINALS.lock().active().cursor(); // a line `new_line` just blanked
    vga::write_at(
        row,
        0,
        &[Cell {
            byte: b'G',
            color: ColorCode::new(Color::Black, Color::White),
        }],
    );
    init();
    assert_eq!(vga::read_at(row, 0), Cell::BLANK);
}

#[test_case]
fn rewrite_input_returns_the_view_and_the_hardware_cursor_to_the_input() {
    for _ in 0..30 {
        kprintln!("filler");
    }
    echo(Key::PageUp);
    rewrite_input(0, "xyz", 3);
    let (row, col) = TERMINALS.lock().active().cursor();
    assert_eq!(vga::hardware_cursor(), (row, 3));
    assert_eq!(col, 3);
    assert!(vga::cursor_visible());
    assert_eq!(&vga_bytes_of_row(row)[..4], b"xyz ");
    kprintln!();
}

#[test_case]
fn each_terminal_keeps_its_own_colour() {
    let white_on_red = ColorCode::new(Color::White, Color::Red);
    echo(Key::Function(4));
    set_color(white_on_red);
    echo(Key::Function(1));
    set_color(ColorCode::DEFAULT);
    kprintln!("x");
    echo(Key::Function(4));
    kprintln!("\ny"); // on a line of its own, whatever earlier tests left on Terminal 4
    let (row, _) = TERMINALS.lock().active().cursor();
    assert_eq!(
        vga::read_at(row - 1, 0),
        Cell {
            byte: b'y',
            color: white_on_red
        }
    );
    echo(Key::Function(1));
    set_color(ColorCode::DEFAULT);
}

#[test_case]
fn unknown_function_keys_and_the_active_ones_own_key_do_nothing() {
    echo(Key::Function(1));
    kprint!("keep");
    let before = vga::hardware_cursor();
    echo(Key::Function(0));
    echo(Key::Function(COUNT as u8 + 1));
    echo(Key::Function(255));
    echo(Key::Function(1));
    assert_eq!(active(), 0);
    assert_eq!(vga::hardware_cursor(), before);
    assert_eq!(&vga_bytes_of_row(before.0)[before.1 - 4..before.1], b"keep");
}
