//! Synchronisation primitives. Shared mutable state lives behind these, never in a `static mut`.

use core::cell::UnsafeCell;
use core::marker::PhantomData;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

/// A mutual-exclusion lock that busy-waits until it is free.
///
/// It doesn't disable interrupts: nothing runs in interrupt context yet (KFS-4).
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `locked` hands out at most one guard at a time, so only one context reaches `value`.
unsafe impl<T: Send> Sync for SpinLock<T> {}

impl<T> SpinLock<T> {
    /// An unlocked lock around `value`.
    pub const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Waits until the lock is free, then holds it until the guard is dropped.
    pub fn lock(&self) -> SpinLockGuard<'_, T> {
        while self
            .locked
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            // Wait with plain loads: retrying the exchange would keep taking the
            // cache line exclusively and slow down the holder.
            while self.locked.load(Ordering::Relaxed) {
                core::hint::spin_loop();
            }
        }
        SpinLockGuard {
            lock: self,
            _not_auto: PhantomData,
        }
    }

    /// Releases the lock whoever holds it, for a holder that will never run again.
    ///
    /// # Safety
    ///
    /// The current guard, if any, must never be used or dropped again: either would
    /// reach `value` alongside the next holder.
    pub unsafe fn force_unlock(&self) {
        self.locked.store(false, Ordering::Release);
    }
}

/// Proof that the lock is held; gives access to the value and releases the lock when dropped.
pub struct SpinLockGuard<'a, T> {
    lock: &'a SpinLock<T>,
    /// Opts out of the automatic `Send`/`Sync`, which would only require `T: Send`.
    _not_auto: PhantomData<*const ()>,
}

// SAFETY: sharing the guard shares `&T`, which is only safe across contexts when `T: Sync`.
unsafe impl<T: Sync> Sync for SpinLockGuard<'_, T> {}

impl<T> Deref for SpinLockGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: the guard holds the lock, so no other reference to `value` exists.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for SpinLockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as in `deref`, and `&mut self` makes this the only borrow of the guard.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinLockGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Ordering::Release);
    }
}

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
