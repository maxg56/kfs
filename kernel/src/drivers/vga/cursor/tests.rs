use super::*;

#[test_case]
fn move_cursor_sets_the_hardware_cursor() {
    move_cursor(24, 79);
    assert_eq!(hardware_cursor(), (24, 79));
    move_cursor(3, 7);
    assert_eq!(hardware_cursor(), (3, 7));
}

#[test_case]
fn the_hardware_cursor_can_be_hidden_and_shown() {
    set_cursor_visible(false);
    assert!(!cursor_visible());
    set_cursor_visible(true);
    assert!(cursor_visible());
}
