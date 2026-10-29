use super::*;
use crate::terminal::lines::print_numbered_lines;
use crate::terminal::{PLACEHOLDER, SCROLLBACK};

/// The byte at the top row of the view, for the scrolling tests.
fn top(terminal: &Terminal) -> u8 {
    terminal.char_at(0, 0)
}

#[test_case]
fn page_up_shows_older_lines_a_page_at_a_time() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    let bottom = top(&terminal);
    terminal.page_up();
    assert_eq!(top(&terminal), bottom - 24);
    terminal.page_up();
    assert_eq!(top(&terminal), bottom - 36); // only 36 lines above the screen: clamped
}

#[test_case]
fn page_up_stops_at_the_oldest_line_kept() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 200);
    for _ in 0..10 {
        terminal.page_up();
    }
    assert_eq!(top(&terminal), terminal.kept_line_start(0));
    assert_eq!(terminal.view, SCROLLBACK);
}

#[test_case]
fn page_up_does_nothing_while_everything_fits() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 10);
    terminal.page_up();
    assert_eq!(top(&terminal), 11);
    assert_eq!(terminal.view, 0);
}

#[test_case]
fn page_down_moves_back_to_the_newest_output() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 100);
    let bottom = top(&terminal);
    terminal.page_up();
    terminal.page_up();
    terminal.page_down();
    assert_eq!(top(&terminal), bottom - 24);
    terminal.page_down();
    assert_eq!(top(&terminal), bottom);
    terminal.page_down();
    assert_eq!(top(&terminal), bottom);
}

#[test_case]
fn output_while_scrolled_up_keeps_the_same_lines_in_view() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    terminal.page_up();
    let shown = top(&terminal);
    print_numbered_lines(&mut terminal, 3);
    assert_eq!(top(&terminal), shown);
    terminal.page_down();
    terminal.page_down();
    assert_eq!(terminal.view, 0);
}

#[test_case]
fn output_at_the_scrollback_limit_clamps_the_view() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 200);
    for _ in 0..10 {
        terminal.page_up();
    }
    print_numbered_lines(&mut terminal, 5);
    assert_eq!(terminal.view, SCROLLBACK);
    assert_eq!(top(&terminal), terminal.kept_line_start(0));
}

#[test_case]
fn typing_returns_the_view_to_the_bottom_before_echoing() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    for key in [Key::Char('a'), Key::Enter, Key::Backspace] {
        terminal.echo(Key::PageUp);
        assert_ne!(terminal.view, 0);
        terminal.echo(key);
        assert_eq!(terminal.view, 0);
    }
    terminal.echo(Key::PageUp);
    terminal.echo(Key::Char('z'));
    assert_eq!(terminal.char_at(HEIGHT - 1, 0), b'z');
}

#[test_case]
fn page_keys_scroll_the_view_when_echoed() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    terminal.echo(Key::PageUp);
    assert_eq!(terminal.view, 24);
    terminal.echo(Key::PageDown);
    assert_eq!(terminal.view, 0);
}

#[test_case]
fn the_hardware_cursor_is_hidden_while_its_line_is_off_the_vga_buffer() {
    let mut terminal = Terminal::new();
    print_numbered_lines(&mut terminal, 60);
    terminal.show();
    assert!(vga::cursor_visible());
    terminal.echo(Key::PageUp);
    terminal.show();
    assert!(!vga::cursor_visible());
    assert_eq!(vga::read_at(0, 0).byte, top(&terminal));
    terminal.echo(Key::PageDown);
    terminal.show();
    assert!(vga::cursor_visible());
    assert_eq!(vga::hardware_cursor(), (HEIGHT - 1, 0));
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
