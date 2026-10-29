use super::*;

fn type_keys(editor: &mut LineEditor, text: &str) {
    for c in text.chars() {
        assert_eq!(editor.key(Key::Char(c)), Edit::Changed);
    }
}

#[test_case]
fn the_line_editor_returns_the_typed_line_on_enter_then_starts_over() {
    let mut editor = LineEditor::new();
    type_keys(&mut editor, "help me");
    assert_eq!(editor.key(Key::Enter), Edit::Line("help me"));
    assert_eq!(editor.cursor(), 0);
    assert_eq!(editor.key(Key::Enter), Edit::Line(""));
}

#[test_case]
fn backspace_removes_the_last_character_but_never_past_the_start() {
    let mut editor = LineEditor::new();
    type_keys(&mut editor, "ab");
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    assert_eq!(editor.key(Key::Backspace), Edit::Ignored);
    type_keys(&mut editor, "c");
    assert_eq!(editor.key(Key::Enter), Edit::Line("c"));
}

#[test_case]
fn input_past_the_buffer_is_ignored() {
    let mut editor = LineEditor::new();
    for _ in 0..LINE_MAX {
        type_keys(&mut editor, "x");
    }
    assert_eq!(editor.key(Key::Char('y')), Edit::Ignored);
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    type_keys(&mut editor, "z");
    let Edit::Line(line) = editor.key(Key::Enter) else {
        panic!("Enter gave no line");
    };
    assert_eq!(line.len(), LINE_MAX);
    assert!(line.ends_with("xz"));
}

#[test_case]
fn non_editing_keys_and_non_ascii_characters_are_ignored() {
    let mut editor = LineEditor::new();
    for key in [
        Key::PageUp,
        Key::PageDown,
        Key::Up,
        Key::Down,
        Key::Tab,
        Key::Function(1),
        Key::Char('é'),
        Key::Char('\t'),
    ] {
        assert_eq!(editor.key(key), Edit::Ignored);
    }
    assert_eq!(editor.key(Key::Enter), Edit::Line(""));
}

#[test_case]
fn characters_insert_and_backspace_and_delete_erase_at_the_cursor() {
    let mut editor = LineEditor::new();
    type_keys(&mut editor, "hlp");
    editor.key(Key::Left);
    editor.key(Key::Left);
    type_keys(&mut editor, "e");
    assert_eq!((editor.as_str(), editor.cursor()), ("help", 2));
    assert_eq!(editor.key(Key::Delete), Edit::Changed);
    assert_eq!((editor.as_str(), editor.cursor()), ("hep", 2));
    assert_eq!(editor.key(Key::Backspace), Edit::Changed);
    assert_eq!((editor.as_str(), editor.cursor()), ("hp", 1));
    assert_eq!(editor.key(Key::End), Edit::Changed);
    assert_eq!(editor.key(Key::Delete), Edit::Ignored);
    assert_eq!(editor.key(Key::Enter), Edit::Line("hp"));
}

#[test_case]
fn the_cursor_stops_at_both_ends_of_the_line() {
    let mut editor = LineEditor::new();
    assert_eq!(editor.key(Key::Left), Edit::Ignored);
    assert_eq!(editor.key(Key::Home), Edit::Ignored);
    type_keys(&mut editor, "ab");
    assert_eq!(editor.key(Key::Right), Edit::Ignored);
    assert_eq!(editor.key(Key::End), Edit::Ignored);
    assert_eq!(editor.key(Key::Home), Edit::Changed);
    assert_eq!(editor.cursor(), 0);
    assert_eq!(editor.key(Key::Backspace), Edit::Ignored);
    assert_eq!(editor.key(Key::Right), Edit::Changed);
    assert_eq!(editor.cursor(), 1);
}

#[test_case]
fn a_full_line_refuses_an_insertion_in_the_middle() {
    let mut editor = LineEditor::new();
    for _ in 0..LINE_MAX {
        type_keys(&mut editor, "x");
    }
    editor.key(Key::Home);
    assert_eq!(editor.key(Key::Char('y')), Edit::Ignored);
    assert!(!editor.as_str().contains('y'));
}

#[test_case]
fn replace_and_insert_put_the_cursor_after_the_new_text() {
    let mut editor = LineEditor::new();
    editor.replace("gdt 1");
    assert_eq!((editor.as_str(), editor.cursor()), ("gdt 1", 5));
    editor.key(Key::Home);
    editor.insert("x ");
    assert_eq!((editor.as_str(), editor.cursor()), ("x gdt 1", 2));
}

fn history_of(lines: &[&str]) -> History {
    let mut history = History::new();
    for line in lines {
        history.push(line);
    }
    history
}

#[test_case]
fn up_recalls_older_lines_and_down_newer_ones_then_the_draft() {
    let mut history = history_of(&["one", "two"]);
    assert_eq!(history.newer(), None);
    assert_eq!(history.older("dra"), Some("two"));
    assert_eq!(history.older("two"), Some("one"));
    assert_eq!(history.older("one"), None);
    assert_eq!(history.newer(), Some("two"));
    assert_eq!(history.newer(), Some("dra"));
    assert_eq!(history.newer(), None);
}

#[test_case]
fn blank_lines_and_repeats_of_the_newest_are_not_kept() {
    let mut history = history_of(&["a", "", "   ", "a", "b", "a"]);
    assert_eq!(history.older(""), Some("a"));
    assert_eq!(history.older(""), Some("b"));
    assert_eq!(history.older(""), Some("a"));
    assert_eq!(history.older(""), None);
}

#[test_case]
fn only_the_last_eight_lines_are_kept() {
    let mut history = history_of(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    for expected in ["9", "8", "7", "6", "5", "4", "3", "2"] {
        assert_eq!(history.older(""), Some(expected));
    }
    assert_eq!(history.older(""), None);
}

#[test_case]
fn running_a_line_starts_the_recall_from_the_newest_again() {
    let mut history = history_of(&["one", "two"]);
    history.older("");
    history.older("");
    history.push("one");
    assert_eq!(history.older("new draft"), Some("one"));
    assert_eq!(history.newer(), Some("new draft"));
}
