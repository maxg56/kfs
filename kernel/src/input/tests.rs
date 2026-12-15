use super::*;

#[test_case]
fn f12_prints_the_stack_dump_and_trace_then_the_prompt() {
    use crate::drivers::vga::{HEIGHT, hardware_cursor, read_at};
    dispatch(&mut Shell::new(), Key::Function(12)); // a deadlock would hang here until KFS_TEST_TIMEOUT
    let shown = |text: &[u8]| {
        (0..HEIGHT).any(|row| (0..text.len()).all(|col| read_at(row, col).byte == text[col]))
    };
    assert!(shown(b"ESP 0x"), "no dump header on the VGA buffer");
    assert!(shown(b"#0 ret=0x"), "no trace on the VGA buffer");
    let (row, col) = hardware_cursor();
    assert_eq!(col, 5);
    assert!((0..col).map(|col| read_at(row, col).byte).eq(*b"kfs> "));
}

#[test_case]
fn queued_keys_reach_the_shell_through_dispatch() {
    use crate::drivers::keyboard::KeyQueue;
    use crate::drivers::vga::{hardware_cursor, read_at};
    let queue = KeyQueue::new();
    let mut shell = Shell::new();
    for key in [Key::Function(2), Key::Enter] {
        queue.push(key);
    }
    for c in "clear".chars() {
        queue.push(Key::Char(c));
    }
    queue.push(Key::Enter);
    while let Some(key) = queue.pop() {
        dispatch(&mut shell, key);
    }
    // `clear` ran on Terminal 2: only a fresh prompt is left, at the top.
    assert_eq!(hardware_cursor(), (0, 5));
    assert!((0..5).map(|col| read_at(0, col).byte).eq(*b"kfs> "));
    dispatch(&mut shell, Key::Function(1));
}

/// The text left of the cursor on the VGA buffer.
pub(super) fn before_cursor() -> alloc::string::String {
    use crate::drivers::vga::{hardware_cursor, read_at};
    let (row, col) = hardware_cursor();
    (0..col).map(|c| read_at(row, c).byte as char).collect()
}

/// Has `signal raise 1` print its message at the next `catch_up`.
pub(super) fn raise_a_printing_signal() {
    use crate::testing::Buffer;
    shell::run("signal raise 1", &mut Buffer::<64>::default());
}

#[test_case]
fn a_signal_message_does_not_break_the_line_being_typed() {
    let mut shell = Shell::new();
    for key in [Key::Function(2), Key::Enter, Key::Char('e'), Key::Char('c')] {
        dispatch(&mut shell, key);
    }
    raise_a_printing_signal();
    catch_up(|| shell.redraw());
    assert_eq!(before_cursor(), "kfs> ec");
    catch_up(|| panic!("nothing printed since, yet a second redraw"));
    dispatch(&mut shell, Key::Function(1));
}
