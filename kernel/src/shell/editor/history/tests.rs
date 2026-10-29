use super::*;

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
