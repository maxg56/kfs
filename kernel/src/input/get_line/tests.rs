use super::*;
use crate::drivers::vga::{HEIGHT, WIDTH, hardware_cursor, read_at};
use crate::terminal;

/// Feeds `keys` to `read_line` one by one, calling `probe` with the index of the key about
/// to be returned. Running out of keys fails the test instead of waiting for a keyboard.
fn run(
    prompt: &str,
    buf: &mut [u8],
    keys: impl IntoIterator<Item = Key>,
    probe: impl FnMut(usize),
) -> usize {
    terminal::echo(Key::Function(1));
    let mut keys = keys.into_iter();
    let mut probe = probe;
    let mut index = 0;
    read_line(
        prompt,
        buf,
        || {
            probe(index);
            index += 1;
            Some(
                keys.next()
                    .expect("get_line asked for more keys than the test gave"),
            )
        },
        |_| panic!("get_line waited although a key was available"),
    )
}

fn typed(text: &str, then: &[Key]) -> impl Iterator<Item = Key> {
    text.chars().map(Key::Char).chain(then.iter().copied())
}

fn row_starts_with(row: usize, text: &str) -> bool {
    text.bytes()
        .enumerate()
        .all(|(col, byte)| read_at(row, col).byte == byte)
}

fn checksum() -> usize {
    (0..HEIGHT)
        .flat_map(|row| (0..WIDTH).map(move |col| (row, col)))
        .fold(0usize, |sum, (row, col)| {
            sum.wrapping_mul(31)
                .wrapping_add(read_at(row, col).byte as usize)
        })
}

#[test_case]
fn a_b_backspace_c_enter_gives_ac() {
    let mut buf = [0; 16];
    let keys = [
        Key::Char('a'),
        Key::Char('b'),
        Key::Backspace,
        Key::Char('c'),
        Key::Enter,
    ];
    let len = run("p> ", &mut buf, keys, |_| {});
    assert_eq!(&buf[..len], b"ac");
}

#[test_case]
fn a_line_longer_than_the_buffer_is_refused_past_it() {
    let mut buf = [b'.'; 5];
    let len = run("p> ", &mut buf[..3], typed("abcdef", &[Key::Enter]), |_| {});
    assert_eq!(&buf, b"abc..");
    assert_eq!(len, 3);
}

#[test_case]
fn an_empty_line_and_an_empty_buffer_give_zero() {
    let mut buf = [0; 8];
    assert_eq!(run("p> ", &mut buf, [Key::Enter], |_| {}), 0);
    assert_eq!(run("p> ", &mut [], typed("abc", &[Key::Enter]), |_| {}), 0);
}

#[test_case]
fn the_cursor_keys_edit_inside_the_line() {
    let mut buf = [0; 16];
    let keys = typed(
        "ac",
        &[
            Key::Left,
            Key::Char('b'),
            Key::Home,
            Key::Char('<'),
            Key::End,
            Key::Char('>'),
            Key::Enter,
        ],
    );
    let len = run("p> ", &mut buf, keys, |_| {});
    assert_eq!(&buf[..len], b"<abc>");
    let len = run(
        "p> ",
        &mut buf,
        typed("xab", &[Key::Home, Key::Delete, Key::Enter]),
        |_| {},
    );
    assert_eq!(&buf[..len], b"ab");
}

#[test_case]
fn tab_and_the_history_and_scroll_keys_do_nothing() {
    let mut buf = [0; 16];
    let keys = [
        Key::Char('a'),
        Key::Tab,
        Key::Up,
        Key::Down,
        Key::PageUp,
        Key::PageDown,
        Key::Function(9),
        Key::Char('b'),
        Key::Enter,
    ];
    let len = run("p> ", &mut buf, keys, |_| {});
    assert_eq!(&buf[..len], b"ab");
}

#[test_case]
fn a_prompt_wider_than_the_row_is_cut_and_the_line_still_fits() {
    let long_prompt = core::str::from_utf8(&[b'x'; 100]).unwrap();
    let mut buf = [0; 200];
    let keys = (0..100).map(|_| Key::Char('a')).chain([Key::Enter]);
    let len = run(long_prompt, &mut buf, keys, |_| {});
    assert_eq!(len, WIDTH - 1 - PROMPT_MAX);
    // Control characters in a prompt are left out, not printed.
    assert_eq!(run("a\nb\tc", &mut buf, [Key::Enter], |_| {}), 0);
}

#[test_case]
fn waiting_calls_idle_until_a_key_comes() {
    terminal::echo(Key::Function(1));
    let (mut calls, mut waits) = (0, 0);
    let mut buf = [0; 4];
    let len = read_line(
        "p> ",
        &mut buf,
        || {
            calls += 1;
            [None, None, Some(Key::Char('z')), Some(Key::Enter)][calls - 1]
        },
        |_| waits += 1,
    );
    assert_eq!((len, buf[0], waits), (1, b'z', 2));
}

#[test_case]
fn switching_terminals_leaves_the_other_terminal_alone_and_comes_back() {
    let (mut other, mut back) = (0, 0);
    let keys = typed(
        "ab",
        &[
            Key::Function(2),
            Key::Char('x'),
            Key::Enter,
            Key::Function(1),
            Key::Char('c'),
            Key::Enter,
        ],
    );
    let mut buf = [0; 16];
    let len = run("p> ", &mut buf, keys, |i| match i {
        3 => {
            assert_eq!(terminal::active(), 1);
            other = checksum(); // Terminal 2 as the switch left it
        }
        5 => assert_eq!(checksum(), other, "the line was drawn on Terminal 2"),
        6 => {
            assert_eq!(terminal::active(), 0);
            let (row, col) = hardware_cursor();
            assert!(
                row_starts_with(row, "p> ab"),
                "the line is not back on Terminal 1"
            );
            assert_eq!(col, 5);
            back = 1;
        }
        _ => {}
    });
    assert_eq!((&buf[..len], back), (&b"abc"[..], 1)); // the Enter and the "x" typed on Terminal 2 did nothing
}

#[test_case]
fn f12_dumps_then_redraws_the_prompt_and_the_line_below() {
    let mut seen = false;
    let mut buf = [0; 16];
    let len = run(
        "p> ",
        &mut buf,
        typed("ab", &[Key::Function(12), Key::Enter]),
        |i| {
            if i == 3 {
                let (row, col) = hardware_cursor();
                assert!(row_starts_with(row, "p> ab"));
                assert_eq!(col, 5);
                seen = (0..row).any(|r| row_starts_with(r, "ESP 0x"));
            }
        },
    );
    assert!(seen, "no stack dump above the redrawn line");
    assert_eq!(&buf[..len], b"ab");
}

#[test_case]
fn a_signal_message_while_waiting_redraws_the_prompt_and_the_line_below() {
    use crate::input::catch_up;
    use crate::input::tests::{before_cursor, raise_a_printing_signal};
    terminal::echo(Key::Function(1));
    let mut keys = [
        Some(Key::Char('a')),
        Some(Key::Char('b')),
        Some(Key::Left),
        None,
    ]
    .into_iter();
    let mut buf = [0; 16];
    let mut seen = alloc::string::String::new();
    read_line(
        "p> ",
        &mut buf,
        || keys.next().unwrap_or(Some(Key::Enter)),
        |redraw| {
            raise_a_printing_signal();
            catch_up(redraw);
            seen = before_cursor();
            let (row, _) = hardware_cursor();
            assert!(row_starts_with(row - 1, "signal received: User(1)"));
            assert!(row_starts_with(row, "p> ab"), "the line is not back");
        },
    );
    assert_eq!(seen, "p> a"); // the cursor is back under the "b"
    assert_eq!(&buf[..2], b"ab");
}

#[test_case]
fn a_signal_message_on_another_terminal_does_not_draw_the_line_there() {
    use crate::input::catch_up;
    use crate::input::tests::{before_cursor, raise_a_printing_signal};
    terminal::echo(Key::Function(1));
    let mut keys = [
        Some(Key::Char('a')),
        Some(Key::Function(2)),
        None,
        Some(Key::Function(1)),
    ]
    .into_iter();
    let mut buf = [0; 16];
    let mut seen = None;
    let len = read_line(
        "p> ",
        &mut buf,
        || keys.next().unwrap_or(Some(Key::Enter)),
        |redraw| {
            raise_a_printing_signal();
            catch_up(redraw);
            seen = Some(before_cursor());
        },
    );
    assert_eq!(seen.as_deref(), Some(""));
    assert_eq!(&buf[..len], b"a");
}
