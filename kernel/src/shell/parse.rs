//! Splits a Shell line into a command name and its arguments. The arguments are the
//! words between spaces (`split_ascii_whitespace`): no quoting, no allocation.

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

/// A decimal (`31`) or hexadecimal (`0x1f`, `0X1F`) number; `None` if empty, signed,
/// not a number or too large for a `u32`.
pub fn parse_number(word: &str) -> Option<u32> {
    let (digits, radix) = match word.strip_prefix("0x").or_else(|| word.strip_prefix("0X")) {
        Some(hex) => (hex, 16),
        None => (word, 10),
    };
    if digits.starts_with('+') {
        return None; // `from_str_radix` would take it
    }
    u32::from_str_radix(digits, radix).ok()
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

#[test_case]
fn a_number_is_decimal_or_hexadecimal() {
    assert_eq!(parse_number("31"), Some(31));
    assert_eq!(parse_number("0"), Some(0));
    assert_eq!(parse_number("0x1f"), Some(31));
    assert_eq!(parse_number("0X1F"), Some(31));
    assert_eq!(parse_number("4294967295"), Some(u32::MAX));
    assert_eq!(parse_number("0xffffffff"), Some(u32::MAX));
}

#[test_case]
fn a_number_is_never_empty_signed_or_too_large() {
    for word in [
        "",
        "0x",
        "+1",
        "-1",
        "0x+1",
        "0x-1",
        "4294967296",
        "0x100000000",
        "1f",
        "0x1g",
        "x1",
    ] {
        assert_eq!(parse_number(word), None, "{word}");
    }
}
