use crate::drivers::keyboard;
use crate::testing::Buffer;

fn run(line: &str) -> Buffer<128> {
    let mut out = Buffer::default();
    super::super::run(line, &mut out);
    out
}

#[test_case]
fn layout_without_an_argument_prints_the_active_one() {
    assert_eq!(run("layout").as_str(), "layout: us\n");
}

#[test_case]
fn layout_fr_then_us_switches_and_prints_the_new_layout() {
    assert_eq!(run("layout fr").as_str(), "layout: fr\n");
    assert_eq!(run("layout").as_str(), "layout: fr\n");
    assert_eq!(run("layout us").as_str(), "layout: us\n");
    assert_eq!(run("layout").as_str(), "layout: us\n");
}

#[test_case]
fn layout_with_a_bad_argument_prints_the_usage_and_keeps_the_layout() {
    for line in ["layout de", "layout fr us", "layout FR", "layout 1"] {
        assert_eq!(run(line).as_str(), "usage: layout [us|fr]\n", "{line}");
    }
    assert_eq!(keyboard::layout_name(), "us");
}
