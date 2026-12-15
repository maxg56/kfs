use core::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::arch::x86::idt::raise_irq;
use crate::arch::x86::{wait_for_interrupt_unless, with_irqs_masked};
use crate::interrupts::{self, InterruptFrame};

/// Each test has its own User Signal and counter, since a callback takes no state.
static HITS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
/// Which Signal each delivery was for, in order.
static ORDER: AtomicU32 = AtomicU32::new(0);

fn hits(n: u8) -> u32 {
    HITS[usize::from(n)].load(Ordering::Relaxed)
}

fn count(sig: Signal) {
    if let Signal::User(n) = sig {
        HITS[usize::from(n)].fetch_add(1, Ordering::Relaxed);
        ORDER.store(
            ORDER.load(Ordering::Relaxed) * 10 + u32::from(n),
            Ordering::Relaxed,
        );
    }
}

/// Starts from nothing pending, whatever an earlier test left.
fn clean() {
    deliver();
}

#[test_case]
fn numbers_are_distinct_and_below_32() {
    let all = [
        Signal::Tick,
        Signal::Key,
        Signal::User(0),
        Signal::User(MAX_USER),
    ];
    for (i, a) in all.iter().enumerate() {
        assert!(a.number() < 32);
        for b in &all[i + 1..] {
            assert_ne!(a.number(), b.number());
        }
    }
}

#[test_case]
fn a_raise_then_deliver_calls_the_callback_once() {
    clean();
    register(Signal::User(0), count);
    raise(Signal::User(0));
    assert_eq!(hits(0), 0);
    deliver();
    assert_eq!(hits(0), 1);
    deliver();
    assert_eq!(hits(0), 1);
    unregister(Signal::User(0));
}

#[test_case]
fn two_raises_before_deliver_call_the_callback_once() {
    clean();
    register(Signal::User(1), count);
    raise(Signal::User(1));
    raise(Signal::User(1));
    deliver();
    assert_eq!(hits(1), 1);
    unregister(Signal::User(1));
}

#[test_case]
fn a_signal_without_a_callback_is_ignored_and_forgotten() {
    clean();
    raise(Signal::User(2));
    deliver();
    register(Signal::User(2), count);
    deliver();
    assert_eq!(hits(2), 0);
    unregister(Signal::User(2));
}

#[test_case]
fn an_unregistered_signal_is_not_delivered() {
    clean();
    register(Signal::User(3), count);
    unregister(Signal::User(3));
    raise(Signal::User(3));
    deliver();
    assert_eq!(hits(3), 0);
}

#[test_case]
fn callbacks_run_in_signal_number_order() {
    clean();
    ORDER.store(0, Ordering::Relaxed);
    register(Signal::User(4), count);
    register(Signal::User(5), count);
    raise(Signal::User(5));
    raise(Signal::User(4));
    deliver();
    assert_eq!(ORDER.load(Ordering::Relaxed), 45);
    unregister(Signal::User(4));
    unregister(Signal::User(5));
}

fn raise_from_irq(_: &mut InterruptFrame) {
    raise(Signal::User(6));
}

#[test_case]
fn a_raise_from_an_irq_callback_is_delivered_by_the_next_deliver() {
    clean();
    register(Signal::User(6), count);
    interrupts::register(5, raise_from_irq);
    raise_irq(5);
    assert_eq!(hits(6), 0);
    deliver();
    assert_eq!(hits(6), 1);
    interrupts::unregister(5);
    unregister(Signal::User(6));
}

fn chain(_: Signal) {
    HITS[7].fetch_add(1, Ordering::Relaxed);
    raise(Signal::User(7));
}

#[test_case]
fn a_callback_raising_a_signal_sees_it_at_the_next_deliver_without_looping() {
    clean();
    register(Signal::User(7), chain);
    raise(Signal::User(7));
    deliver();
    assert_eq!(hits(7), 1);
    deliver();
    assert_eq!(hits(7), 2);
    unregister(Signal::User(7));
    clean();
}

fn swap_in_callback(_: Signal) {
    // Registering from a callback must not deadlock: no lock is held during the call.
    register(Signal::User(0), count);
    unregister(Signal::User(0));
}

#[test_case]
fn a_callback_can_register_since_no_lock_is_held_during_the_call() {
    clean();
    register(Signal::Key, swap_in_callback);
    raise(Signal::Key);
    deliver();
    unregister(Signal::Key);
}

#[test_case]
fn a_raised_signal_is_pending_until_delivered() {
    clean();
    assert!(!pending());
    raise(Signal::User(8));
    assert!(pending());
    deliver();
    assert!(!pending());
}

#[test_case]
fn a_pending_signal_keeps_the_loop_from_sleeping() {
    clean();
    raise(Signal::User(8));
    // Every IRQ is masked: if this slept, nothing would wake it and the test would time out.
    with_irqs_masked(|| wait_for_interrupt_unless(crate::input::work_pending));
    clean();
}
