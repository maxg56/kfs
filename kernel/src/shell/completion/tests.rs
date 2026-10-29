use super::*;

#[test_case]
fn tab_completes_a_unique_name_with_a_space() {
    assert_eq!(
        complete("he", 2, ["help", "halt"].into_iter()),
        Some(("lp", true))
    );
    assert_eq!(
        complete("help", 4, ["help", "halt"].into_iter()),
        Some(("", true))
    );
}

#[test_case]
fn tab_completes_up_to_the_longest_common_prefix() {
    let names = ["gdt", "gdtr", "help"];
    assert_eq!(complete("g", 1, names.into_iter()), Some(("dt", false)));
    assert_eq!(complete("gdt", 3, names.into_iter()), Some(("", false)));
    assert_eq!(complete("", 0, names.into_iter()), Some(("", false)));
}

#[test_case]
fn tab_does_nothing_without_a_match_or_outside_the_first_word() {
    let names = ["help", "halt"];
    assert_eq!(complete("x", 1, names.into_iter()), None);
    assert_eq!(complete("help h", 6, names.into_iter()), None);
    assert_eq!(complete("hlp", 1, names.into_iter()), None);
    assert_eq!(complete("h lp", 1, names.into_iter()), Some(("", false)));
}
