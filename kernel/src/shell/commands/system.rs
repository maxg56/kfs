//! Commands acting on the Terminal or the machine.

use core::fmt;

use crate::arch::x86;
use crate::terminal;

/// Clears the Active Terminal.
pub fn clear(_: &str, _: &mut dyn fmt::Write) {
    terminal::clear();
}

/// Restarts the machine.
pub fn reboot(_: &str, _: &mut dyn fmt::Write) {
    x86::reboot()
}

/// Stops the CPU with interrupts off.
pub fn halt(_: &str, _: &mut dyn fmt::Write) {
    x86::halt_forever()
}

#[test_case]
fn clear_blanks_the_active_terminal() {
    use crate::drivers::vga::{WIDTH, hardware_cursor, read_at};
    crate::kprint!("stale");
    super::run("clear", &mut crate::testing::Buffer::<0>::default());
    assert!((0..WIDTH).all(|col| read_at(0, col).byte == b' '));
    assert_eq!(hardware_cursor(), (0, 0));
}
