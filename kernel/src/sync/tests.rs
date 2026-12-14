use super::*;

#[test_case]
fn a_dropped_guard_releases_the_lock() {
    let lock = SpinLock::new(0);
    *lock.lock() += 1;
    *lock.lock() += 1; // would spin forever if the first guard still held it
    assert_eq!(*lock.lock(), 2);
}

#[test_case]
fn force_unlock_frees_a_lock_whose_holder_is_gone() {
    let lock = SpinLock::new(0);
    core::mem::forget(lock.lock());
    // SAFETY: the forgotten guard can never be used or dropped.
    unsafe { lock.force_unlock() };
    *lock.lock() += 1; // would spin forever if the lock were still held
    assert_eq!(*lock.lock(), 1);
}

use crate::arch::x86::{disable_interrupts, enable_interrupts, interrupts_enabled};

/// Runs `f` with IF set to `interrupts` and the IRQs masked (see `with_irqs_masked`).
fn with_if(interrupts: bool, f: impl FnOnce()) {
    crate::arch::x86::with_irqs_masked(|| {
        if interrupts {
            enable_interrupts();
        } else {
            disable_interrupts();
        }
        f();
    });
}

#[test_case]
fn a_guard_clears_if_and_a_set_if_comes_back_on_drop() {
    with_if(true, || {
        let lock = SpinLock::new(0);
        let guard = lock.lock();
        assert!(!interrupts_enabled());
        drop(guard);
        assert!(interrupts_enabled());
    });
}

#[test_case]
fn a_clear_if_stays_clear_after_the_drop() {
    with_if(false, || {
        let lock = SpinLock::new(0);
        let guard = lock.lock();
        assert!(!interrupts_enabled());
        drop(guard);
        assert!(!interrupts_enabled());
    });
}

#[test_case]
fn nested_guards_set_if_only_after_the_second_drop() {
    with_if(true, || {
        let (a, b) = (SpinLock::new(0), SpinLock::new(0));
        let outer = a.lock();
        let inner = b.lock();
        assert!(!interrupts_enabled());
        drop(inner);
        assert!(!interrupts_enabled());
        drop(outer);
        assert!(interrupts_enabled());
    });
}

#[test_case]
fn force_unlock_leaves_if_clear() {
    with_if(true, || {
        let lock = SpinLock::new(0);
        core::mem::forget(lock.lock());
        // SAFETY: the forgotten guard can never be used or dropped.
        unsafe { lock.force_unlock() };
        assert!(!interrupts_enabled());
    });
}
