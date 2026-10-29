use super::*;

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
