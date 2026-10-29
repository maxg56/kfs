use super::*;
use crate::drivers::keyboard::Key;
use crate::drivers::vga::{Color, HEIGHT};
use crate::terminal::PLACEHOLDER;

#[test_case]
fn the_colour_persists_across_prints_and_lines() {
    let yellow_on_blue = ColorCode::new(Color::Yellow, Color::Blue);
    let mut terminal = Terminal::new();
    terminal.set_color(yellow_on_blue);
    terminal.print("a\n");
    terminal.print("b");
    assert_eq!(terminal.color_at(0, 0), yellow_on_blue);
    assert_eq!(terminal.color_at(1, 0), yellow_on_blue);
}

#[test_case]
fn printing_advances_the_cursor() {
    let mut terminal = Terminal::new();
    terminal.print("42");
    assert_eq!(terminal.char_at(0, 0), b'4');
    assert_eq!(terminal.char_at(0, 1), b'2');
    assert_eq!(terminal.cursor(), (0, 2));
}

#[test_case]
fn newline_moves_to_the_start_of_the_next_line() {
    let mut terminal = Terminal::new();
    terminal.print("ab\ncd");
    assert_eq!(terminal.char_at(1, 0), b'c');
    assert_eq!(terminal.char_at(0, 2), b' ');
    assert_eq!(terminal.cursor(), (1, 2));
}

#[test_case]
fn long_lines_wrap_at_column_80() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    assert_eq!(terminal.char_at(0, 79), b'9');
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.print("x");
    assert_eq!(terminal.char_at(1, 0), b'x');
}

#[test_case]
fn a_full_line_then_newline_leaves_no_blank_line() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    terminal.print("\nx");
    assert_eq!(terminal.char_at(1, 0), b'x');
    terminal.print("\n\n");
    assert_eq!(terminal.cursor(), (3, 0));
}

#[test_case]
fn printed_characters_take_the_current_colour() {
    let mut terminal = Terminal::new();
    terminal.print("a");
    let green = ColorCode::new(Color::Green, Color::Black);
    terminal.set_color(green);
    terminal.print("b");
    assert_eq!(terminal.color_at(0, 0), ColorCode::DEFAULT);
    assert_eq!(terminal.color_at(0, 1), green);
}

#[test_case]
fn echo_shows_control_characters_as_the_placeholder() {
    let mut terminal = Terminal::new();
    terminal.echo(Key::Char('\n'));
    terminal.echo(Key::Char('\u{1b}'));
    assert_eq!(terminal.char_at(0, 0), PLACEHOLDER);
    assert_eq!(terminal.char_at(0, 1), PLACEHOLDER);
    assert_eq!(terminal.cursor(), (0, 2));
}

#[test_case]
fn non_ascii_characters_show_as_one_placeholder() {
    let mut terminal = Terminal::new();
    terminal.print("é!");
    assert_eq!(terminal.char_at(0, 0), PLACEHOLDER);
    assert_eq!(terminal.char_at(0, 1), b'!');
    assert_eq!(terminal.cursor(), (0, 2));
}

#[test_case]
fn backspace_erases_the_previous_character() {
    let mut terminal = Terminal::new();
    terminal.print("abc");
    terminal.backspace();
    assert_eq!(terminal.char_at(0, 2), b' ');
    assert_eq!(terminal.cursor(), (0, 2));
    terminal.print("d");
    assert_eq!(terminal.char_at(0, 2), b'd');
}

#[test_case]
fn backspace_at_the_start_of_a_line_ended_by_enter_does_nothing() {
    let mut terminal = Terminal::new();
    terminal.print("ab\n");
    terminal.backspace();
    assert_eq!(terminal.cursor(), (1, 0));
    assert_eq!(terminal.char_at(0, 1), b'b');
}

// Apart from the test above: two 20 KB Terminals alive in one frame would strain the stack.
#[test_case]
fn backspace_on_an_empty_terminal_does_nothing() {
    let mut terminal = Terminal::new();
    terminal.backspace();
    assert_eq!(terminal.cursor(), (0, 0));
}

#[test_case]
fn backspace_crosses_an_automatic_wrap_and_erases_the_80th_character() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.backspace();
    assert_eq!(terminal.cursor(), (0, 79));
    assert_eq!(terminal.char_at(0, 79), b' ');
    assert_eq!(terminal.char_at(0, 78), b'8');
    // The line is open again: a newline now ends it normally.
    terminal.print("\n");
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.backspace();
    assert_eq!(terminal.cursor(), (1, 0));
}

#[test_case]
fn enter_right_after_a_full_line_ends_it_for_backspace() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    terminal.print("\n"); // absorbed: the cursor is already on the next line
    terminal.backspace();
    assert_eq!(terminal.cursor(), (1, 0));
    assert_eq!(terminal.char_at(0, 79), b'9');
}

#[test_case]
fn backspace_crosses_a_wrap_after_the_oldest_line_was_dropped() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, CAPACITY - 1);
    for _ in 0..8 {
        terminal.print("0123456789"); // the wrap drops the oldest kept line
    }
    let kept = terminal.kept_lines();
    terminal.backspace();
    assert_eq!(terminal.kept_lines(), kept - 1);
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 79));
}

#[test_case]
fn typing_over_a_backspaced_wrap_wraps_again() {
    let mut terminal = Terminal::new();
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    terminal.backspace();
    terminal.print("z");
    assert_eq!(terminal.char_at(0, 79), b'z');
    assert_eq!(terminal.cursor(), (1, 0));
    terminal.backspace();
    assert_eq!(terminal.cursor(), (0, 79));
}

#[test_case]
fn echo_prints_characters_and_handles_enter_and_backspace() {
    let mut terminal = Terminal::new();
    terminal.echo(Key::Char('H'));
    terminal.echo(Key::Char('i'));
    terminal.echo(Key::Char('!'));
    terminal.echo(Key::Backspace);
    terminal.echo(Key::Enter);
    terminal.echo(Key::Char('x'));
    terminal.echo(Key::PageUp);
    terminal.echo(Key::Function(2));
    assert_eq!(terminal.char_at(0, 0), b'H');
    assert_eq!(terminal.char_at(0, 2), b' ');
    assert_eq!(terminal.char_at(1, 0), b'x');
    assert_eq!(terminal.cursor(), (1, 1));
}

#[test_case]
fn rewrite_input_replaces_the_rest_of_the_line_and_places_the_cursor() {
    let mut terminal = Terminal::new();
    terminal.print("> a long line typed before");
    terminal.rewrite_input(2, "abc", 1);
    assert_eq!(terminal.char_at(0, 1), b' ');
    assert_eq!(terminal.char_at(0, 2), b'a');
    assert_eq!(terminal.char_at(0, 4), b'c');
    assert_eq!(terminal.char_at(0, 5), b' ');
    assert_eq!(terminal.char_at(0, WIDTH - 1), b' ');
    assert_eq!(terminal.cursor(), (0, 3));
    terminal.print("\n"); // ends the line normally
    assert_eq!(terminal.cursor(), (1, 0));
}

#[test_case]
fn the_cursor_stops_at_the_last_row_and_the_newest_line_stays_visible() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, HEIGHT - 1);
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 0));
    assert_eq!(terminal.char_at(0, 0), 11);
    terminal.print("\n");
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 0));
    assert_eq!(terminal.char_at(HEIGHT - 2, 0), b' '); // the line the cursor was on
    assert_eq!(terminal.char_at(0, 0), 12); // the first line scrolled off
}

#[test_case]
fn a_new_line_after_scrolling_is_blank() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 40);
    assert_eq!(terminal.char_at(HEIGHT - 1, 0), b' ');
}

#[test_case]
fn clear_blanks_the_terminal_and_empties_the_scrollback() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 40);
    for _ in 0..WIDTH {
        terminal.print("x"); // ends on an automatic wrap
    }
    terminal.page_up();
    let yellow = ColorCode::new(Color::Yellow, Color::Black);
    terminal.set_color(yellow);
    terminal.clear();
    assert_eq!(terminal.cursor(), (0, 0));
    assert_eq!(terminal.kept_lines(), 1);
    assert_eq!(terminal.char_at(0, 0), b' ');
    assert_eq!(terminal.color_at(0, WIDTH - 1), yellow);
    terminal.print("\n"); // not swallowed as the end of the wrapped line
    assert_eq!(terminal.cursor(), (1, 0));
}

#[test_case]
fn a_new_line_takes_the_current_colour() {
    let blue = ColorCode::new(Color::White, Color::Blue);
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 30);
    terminal.set_color(blue);
    terminal.print("\n");
    assert_eq!(terminal.color_at(HEIGHT - 1, WIDTH - 1), blue);
}

#[test_case]
fn the_last_hundred_lines_above_the_screen_are_kept() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 200);
    assert_eq!(terminal.kept_lines(), CAPACITY);
    // 200 lines printed, the 76 oldest dropped: lines 76..=199 stay, then the cursor's.
    assert_eq!(terminal.kept_line_start(0), 76 + 11);
    assert_eq!(terminal.kept_line_start(CAPACITY - 2), 199 + 11);
}

#[test_case]
fn the_ring_wraps_around_repeatedly() {
    let mut terminal = Terminal::new();
    for _ in 0..5 {
        print_numbered_lines(&mut terminal, 200);
    }
    assert_eq!(terminal.kept_lines(), CAPACITY);
    assert_eq!(terminal.kept_line_start(0), 76 + 11);
    assert_eq!(terminal.char_at(HEIGHT - 2, 0), 199 + 11);
}

#[test_case]
fn lines_are_dropped_only_once_the_ring_is_full() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, CAPACITY - 1);
    assert_eq!(terminal.kept_lines(), CAPACITY);
    assert_eq!(terminal.kept_line_start(0), 11);
    print_numbered_lines(&mut terminal, 1);
    assert_eq!(terminal.kept_line_start(0), 12);
}

#[test_case]
fn wrapping_a_long_line_also_scrolls() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, HEIGHT - 1);
    for _ in 0..8 {
        terminal.print("0123456789");
    }
    assert_eq!(terminal.cursor(), (HEIGHT - 1, 0));
    assert_eq!(terminal.char_at(HEIGHT - 2, 79), b'9');
}
