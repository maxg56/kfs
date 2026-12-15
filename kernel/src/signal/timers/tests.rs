use core::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::arch::x86::idt::raise_irq;
use crate::arch::x86::with_irqs_masked;
use crate::drivers::pit;
use crate::interrupts;
use crate::signal::{deliver, pending, register, unregister};

/// One counter per User Signal: these tests use User(10) and up, the Signal tests the rest.
static HITS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

fn user(n: u8) -> Signal {
    Signal::User(10 + n)
}

fn count(sig: Signal) {
    if let Signal::User(n) = sig {
        HITS[usize::from(n - 10)].fetch_add(1, Ordering::Relaxed);
    }
}

/// Registers the counter for `user(n)`, from a count of 0 and nothing pending.
fn watch(n: u8) {
    deliver();
    register(user(n), count);
    HITS[usize::from(n)].store(0, Ordering::Relaxed);
}

/// Delivers what is pending and says how many calls `user(n)` got since the last time.
fn delivered(n: u8) -> u32 {
    deliver();
    HITS[usize::from(n)].swap(0, Ordering::Relaxed)
}

#[test_case]
fn due_is_decided_on_fixed_ticks() {
    assert!(is_due(10, 10));
    assert!(is_due(11, 10));
    assert!(!is_due(9, 10));
    assert!(!is_due(0, 1));
}

#[test_case]
fn due_survives_the_wrap_of_the_tick_counter() {
    // Due just before the wrap: due from there on, wrap included.
    let due = u32::MAX - 1;
    assert!(!is_due(u32::MAX - 2, due));
    assert!(is_due(u32::MAX - 1, due));
    assert!(is_due(u32::MAX, due));
    assert!(is_due(0, due));
    assert!(is_due(5, due));
    // Due just after the wrap, asked just before it: not yet.
    assert!(!is_due(u32::MAX, 2));
    assert!(!is_due(1, 2));
    assert!(is_due(2, 2));
    assert!(is_due(u32::MAX, u32::MAX));
}

#[test_case]
fn the_longest_delay_is_not_due_at_once_and_is_due_when_it_ends() {
    for now in [0, 1000, u32::MAX, u32::MAX - 5] {
        let due = now.wrapping_add(MAX_DELAY);
        assert!(!is_due(now, due));
        assert!(!is_due(now.wrapping_add(MAX_DELAY - 1), due));
        assert!(is_due(now.wrapping_add(MAX_DELAY), due));
    }
}

#[test_case]
fn a_scheduled_signal_is_delivered_after_its_due_tick_and_not_before() {
    watch(0);
    let timers = Timers::new();
    let start = u32::MAX - 1; // the wrap falls inside the delay
    assert!(timers.schedule(start, user(0), 3).is_some());
    timers.fire_due(start);
    timers.fire_due(start.wrapping_add(2));
    assert!(!pending());
    timers.fire_due(start.wrapping_add(3));
    assert!(pending());
    assert_eq!(delivered(0), 1);
    unregister(user(0));
}

#[test_case]
fn a_one_shot_timer_fires_once_and_frees_its_slot() {
    watch(1);
    let timers = Timers::new();
    let id = timers.schedule(0, user(1), 2).unwrap();
    timers.fire_due(2);
    timers.fire_due(3);
    timers.fire_due(100);
    assert_eq!(delivered(1), 1);
    assert!(!timers.cancel(id));
    let mut armed = 0;
    timers.for_each(|_| armed += 1);
    assert_eq!(armed, 0);
    unregister(user(1));
}

#[test_case]
fn delay_0_fires_at_the_next_fire_due() {
    watch(2);
    let timers = Timers::new();
    assert!(timers.schedule(50, user(2), 0).is_some());
    timers.fire_due(50);
    assert_eq!(delivered(2), 1);
    unregister(user(2));
}

#[test_case]
fn a_periodic_timer_fires_again_and_cancel_stops_it() {
    watch(3);
    let timers = Timers::new();
    let id = timers.schedule_every(100, user(3), 10).unwrap();
    timers.fire_due(109);
    assert_eq!(delivered(3), 0);
    timers.fire_due(110);
    assert_eq!(delivered(3), 1);
    timers.fire_due(119);
    timers.fire_due(120);
    assert_eq!(delivered(3), 1);
    assert!(timers.cancel(id));
    timers.fire_due(130);
    timers.fire_due(1000);
    assert_eq!(delivered(3), 0);
    assert!(!timers.cancel(id));
    unregister(user(3));
}

#[test_case]
fn a_periodic_timer_does_not_drift_when_a_tick_is_late() {
    watch(4);
    let timers = Timers::new();
    timers.schedule_every(100, user(4), 10).unwrap();
    timers.fire_due(113); // 3 Ticks late: the next one is still due at 120, not 123
    assert_eq!(delivered(4), 1);
    timers.fire_due(119);
    assert_eq!(delivered(4), 0);
    timers.fire_due(120);
    assert_eq!(delivered(4), 1);
    // Across the wrap, still on the grid.
    let wrapping = Timers::new();
    let start = u32::MAX - 4;
    wrapping.schedule_every(start, user(4), 10).unwrap();
    wrapping.fire_due(start.wrapping_add(10));
    assert_eq!(delivered(4), 1);
    wrapping.fire_due(start.wrapping_add(19));
    assert_eq!(delivered(4), 0);
    wrapping.fire_due(start.wrapping_add(20));
    assert_eq!(delivered(4), 1);
    unregister(user(4));
}

#[test_case]
fn a_cancelled_timer_never_fires() {
    watch(5);
    let timers = Timers::new();
    let id = timers.schedule(0, user(5), 5).unwrap();
    assert!(timers.cancel(id));
    timers.fire_due(5);
    timers.fire_due(50);
    assert_eq!(delivered(5), 0);
    unregister(user(5));
}

#[test_case]
fn cancel_after_the_timer_fired_says_so_and_leaves_the_raised_signal() {
    watch(6);
    let timers = Timers::new();
    let id = timers.schedule(0, user(6), 1).unwrap();
    timers.fire_due(1);
    assert!(!timers.cancel(id));
    assert_eq!(delivered(6), 1);
    unregister(user(6));
}

#[test_case]
fn a_full_table_gives_none_and_a_cancel_makes_room() {
    let timers = Timers::new();
    let ids: [Option<TimerId>; SLOTS] = core::array::from_fn(|_| timers.schedule(0, user(7), 5));
    assert!(ids.iter().all(Option::is_some));
    assert_eq!(timers.schedule(0, user(7), 5), None);
    assert_eq!(timers.schedule_every(0, user(7), 5), None);
    assert!(timers.cancel(ids[3].unwrap()));
    assert!(timers.schedule(0, user(7), 5).is_some());
    assert_eq!(timers.schedule(0, user(7), 5), None);
}

#[test_case]
fn an_old_id_does_not_cancel_the_timer_that_reuses_its_slot() {
    watch(0);
    let timers = Timers::new();
    let old = timers.schedule(0, user(0), 1).unwrap();
    timers.fire_due(1); // the one-shot ended; its slot is free again
    deliver();
    let new = timers.schedule(10, user(0), 5).unwrap();
    assert_eq!(new.slot, old.slot);
    assert_ne!(new.generation, old.generation);
    assert!(!timers.cancel(old));
    timers.fire_due(15);
    assert_eq!(delivered(0), 2);
    // The same after a cancel instead of an expiry.
    let a = timers.schedule(0, user(0), 5).unwrap();
    assert!(timers.cancel(a));
    let b = timers.schedule(0, user(0), 5).unwrap();
    assert_eq!(a.slot, b.slot);
    assert!(!timers.cancel(a));
    assert!(timers.cancel(b));
    unregister(user(0));
}

#[test_case]
fn a_half_written_slot_is_never_read() {
    watch(1);
    let timers = Timers::new();
    // What `schedule` leaves between claiming a slot and arming it: the fields are
    // garbage (here, due now) and the state is Writing.
    let slot = &timers.slots[0];
    slot.word.store(WRITING, Ordering::Release);
    slot.due.store(0, Ordering::Relaxed);
    slot.sig.store(user(1).number(), Ordering::Relaxed);
    timers.fire_due(1000);
    assert_eq!(delivered(1), 0);
    let mut armed = 0;
    timers.for_each(|_| armed += 1);
    assert_eq!(armed, 0);
    unregister(user(1));
}

#[test_case]
fn schedule_refuses_a_delay_or_period_it_cannot_decide() {
    let timers = Timers::new();
    assert!(timers.schedule(0, user(2), MAX_DELAY).is_some());
    assert_eq!(timers.schedule(0, user(2), MAX_DELAY + 1), None);
    assert_eq!(timers.schedule(0, user(2), u32::MAX), None);
    assert!(timers.schedule_every(0, user(2), MAX_DELAY).is_some());
    assert_eq!(timers.schedule_every(0, user(2), MAX_DELAY + 1), None);
    assert_eq!(timers.schedule_every(0, user(2), 0), None);
}

#[test_case]
fn for_each_lists_the_armed_timers() {
    let timers = Timers::new();
    let once = timers.schedule(100, user(3), 7).unwrap();
    let every = timers.schedule_every(100, user(4), 5).unwrap();
    let mut seen = [None; 2];
    let mut n = 0;
    timers.for_each(|info| {
        seen[n] = Some(info);
        n += 1;
    });
    assert_eq!(n, 2);
    let info = seen[0].unwrap();
    assert_eq!(
        (info.id, info.sig, info.due, info.period),
        (once, user(3), 107, 0)
    );
    let info = seen[1].unwrap();
    assert_eq!(
        (info.id, info.sig, info.due, info.period),
        (every, user(4), 105, 5)
    );
}

#[test_case]
fn the_irq0_callback_fires_the_global_timers() {
    watch(6);
    with_irqs_masked(|| {
        pit::init();
        let id = super::schedule_every(user(6), 2).unwrap();
        raise_irq(0);
        assert!(!pending());
        raise_irq(0);
        assert_eq!(delivered(6), 1);
        raise_irq(0);
        raise_irq(0);
        assert_eq!(delivered(6), 1);
        assert!(super::cancel(id));
        raise_irq(0);
        raise_irq(0);
        assert_eq!(delivered(6), 0);
        let id = super::schedule(user(6), 1).unwrap();
        raise_irq(0);
        assert_eq!(delivered(6), 1);
        assert!(!super::cancel(id));
        interrupts::unregister(0);
    });
    unregister(user(6));
}
