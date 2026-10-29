use super::*;

#[test_case]
fn bright_backgrounds_do_not_blink() {
    // kmain called `init` (through `terminal::init`) before the tests ran.
    assert_eq!(read_mode_control() & BLINK, 0);
}
