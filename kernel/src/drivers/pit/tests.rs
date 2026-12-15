use core::sync::atomic::Ordering;

use super::*;
use crate::arch::x86::idt::raise_irq;
use crate::arch::x86::{self, with_irqs_masked};
use crate::interrupts;

/// How many Ticks a test waits for: more than one, so a missing EOI shows.
const WANTED: u32 = 3;

#[test_case]
fn the_divisor_for_100_hz_is_11931() {
    assert_eq!(HZ, 100);
    assert_eq!(divisor(HZ), 11931);
}

#[test_case]
fn the_divisor_is_clamped_to_what_the_counter_holds() {
    // 0 means 65536 to the PIT, so the slowest rate asks for it.
    assert_eq!(divisor(1), 0);
    assert_eq!(divisor(0), 0);
    assert_eq!(divisor(u32::MAX), 1);
}

#[test_case]
fn the_command_selects_channel_0_lo_hi_mode_3_binary() {
    assert_eq!(COMMAND, 0b0011_0110);
}

#[test_case]
fn a_raised_irq0_adds_one_tick_and_runs_the_hook() {
    with_irqs_masked(|| {
        init();
        let (ticks, hooks) = (ticks(), HOOK_CALLS.load(Ordering::Relaxed));
        raise_irq(0);
        assert_eq!(super::ticks(), ticks + 1);
        assert_eq!(HOOK_CALLS.load(Ordering::Relaxed), hooks + 1);
        interrupts::unregister(0);
    });
}

#[test_case]
fn ticks_keep_advancing_over_several_real_interrupts() {
    with_irqs_masked(|| {
        init();
        let start = ticks();
        let done = || ticks() - start >= WANTED;
        // Only the count matters, never how long it takes: a lost EOI stops it at one.
        while !done() {
            x86::wait_for_interrupt_unless(done);
        }
        x86::disable_interrupts();
        interrupts::unregister(0);
    });
}
