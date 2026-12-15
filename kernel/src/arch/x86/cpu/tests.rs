use super::*;
use crate::arch::x86::pic;

/// The 16 IRQs of the two PICs.
const IRQS: u8 = 16;

/// Runs `f` with every IRQ masked at the PICs, then restores their masks and leaves
/// interrupts off, so an IRQ the PICs hold can't reach a test that ran `sti`.
pub fn with_irqs_masked(f: impl FnOnce()) {
    let masks = [pic::mask_register(false), pic::mask_register(true)];
    let was_masked = |irq: u8| masks[usize::from(irq / 8)] & 1 << (irq % 8) != 0;
    (0..IRQS).for_each(pic::mask);
    f();
    disable_interrupts();
    for irq in (0..IRQS).filter(|&irq| !was_masked(irq)) {
        pic::unmask(irq);
    }
}

#[test_case]
fn interrupts_enabled_follows_cli_and_sti() {
    with_irqs_masked(|| {
        enable_interrupts();
        assert!(interrupts_enabled());
        disable_interrupts();
        assert!(!interrupts_enabled());
    });
}

#[test_case]
fn without_interrupts_runs_with_if_clear_and_restores_it_set() {
    with_irqs_masked(|| {
        enable_interrupts();
        let inside = without_interrupts(interrupts_enabled);
        assert!(!inside);
        assert!(interrupts_enabled());
    });
}

#[test_case]
fn without_interrupts_restores_it_clear() {
    with_irqs_masked(|| {
        disable_interrupts();
        let inside = without_interrupts(interrupts_enabled);
        assert!(!inside);
        assert!(!interrupts_enabled());
    });
}

#[test_case]
fn nested_without_interrupts_enable_only_at_the_outermost_exit() {
    with_irqs_masked(|| {
        enable_interrupts();
        without_interrupts(|| {
            without_interrupts(|| {});
            assert!(!interrupts_enabled());
        });
        assert!(interrupts_enabled());
    });
}

#[test_case]
fn without_interrupts_returns_the_closures_value() {
    assert_eq!(without_interrupts(|| 7), 7);
}

#[test_case]
fn wait_for_interrupt_unless_skips_hlt_when_there_is_work_and_leaves_interrupts_on() {
    with_irqs_masked(|| {
        enable_interrupts();
        let mut asked_with_interrupts_on = true;
        wait_for_interrupt_unless(|| {
            asked_with_interrupts_on = interrupts_enabled();
            true
        });
        assert!(!asked_with_interrupts_on);
        assert!(interrupts_enabled());
    });
}
