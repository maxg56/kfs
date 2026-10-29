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
