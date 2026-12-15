use super::*;
use crate::testing::Buffer;

#[test_case]
fn clear_blanks_the_active_terminal() {
    use crate::drivers::vga::{WIDTH, hardware_cursor, read_at};
    crate::kprint!("stale");
    super::super::run("clear", &mut Buffer::<0>::default());
    assert!((0..WIDTH).all(|col| read_at(0, col).byte == b' '));
    assert_eq!(hardware_cursor(), (0, 0));
}

#[test_case]
fn echo_prints_its_arguments_one_space_apart() {
    for (line, expected) in [("echo a  b   c", "a b c\n"), ("echo", "\n")] {
        let mut out = Buffer::<64>::default();
        super::super::run(line, &mut out);
        assert_eq!(out.as_str(), expected, "{line}");
    }
}

#[test_case]
fn color_applies_to_what_the_active_terminal_prints_next() {
    use crate::drivers::vga::Cell;
    for (line, expected) in [
        (
            "color yellow blue",
            ColorCode::new(Color::Yellow, Color::Blue),
        ),
        ("color 14 0x1", ColorCode::new(Color::Yellow, Color::Blue)),
        (
            "color light-red",
            ColorCode::new(Color::LightRed, Color::Black),
        ),
        (
            "color 0xf dark-grey",
            ColorCode::new(Color::White, Color::DarkGrey),
        ),
    ] {
        let mut out = Buffer::<0>::default();
        super::super::run(line, &mut out);
        crate::kprintln!("x");
        let printed = terminal::last_printed_line()[0];
        terminal::set_color(ColorCode::DEFAULT);
        let expected = Cell {
            byte: b'x',
            color: expected,
        };
        assert_eq!(printed, expected, "{line}");
    }
}

#[test_case]
fn color_refuses_unknown_colours_and_extra_arguments() {
    for line in [
        "color",
        "color 16",
        "color pink",
        "color yellow 0x10",
        "color yellow pink",
        "color -1",
        "color Yellow",
        "color 1 2 3",
    ] {
        let mut out = Buffer::<64>::default();
        super::super::run(line, &mut out);
        assert_eq!(out.as_str(), "usage: color <fg> [bg]\n", "{line}");
    }
    crate::kprintln!("x");
    assert_eq!(terminal::last_printed_line()[0].color, ColorCode::DEFAULT);
}

#[test_case]
fn read_prints_back_the_line_it_got() {
    let mut out = Buffer::<64>::default();
    print_line(&mut out, |buf| {
        buf[..2].copy_from_slice(b"ac");
        2
    });
    assert_eq!(out.as_str(), "you typed: ac\n");
    let mut out = Buffer::<64>::default();
    print_line(&mut out, |_| 0);
    assert_eq!(out.as_str(), "you typed: \n");
}

#[test_case]
fn read_takes_no_argument() {
    let mut out = Buffer::<64>::default();
    super::super::run("read now", &mut out);
    assert_eq!(out.as_str(), "usage: read\n");
}
