//! Splits a Shell line into a command name and its arguments.

/// The command name and what follows it, both without surrounding spaces; `None` for
/// a blank line.
pub fn parse(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (name, args) = line.split_once(' ').unwrap_or((line, ""));
    Some((name, args.trim_start()))
}

#[test_case]
fn spaces_around_the_name_and_the_arguments_are_trimmed() {
    assert_eq!(parse("  gdt   4  2 "), Some(("gdt", "4  2")));
    assert_eq!(parse("help"), Some(("help", "")));
    assert_eq!(parse(" help  "), Some(("help", "")));
}

#[test_case]
fn a_blank_line_has_no_command() {
    assert_eq!(parse(""), None);
    assert_eq!(parse("    "), None);
}
