//! Synchronisation primitives. Shared mutable state lives behind these, never in a `static mut`.

use core::cell::UnsafeCell;
use core::marker::PhantomData;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

/// It doesn't disable interrupts: nothing runs in interrupt context yet (KFS-4).
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `locked` hands out at most one guard at a time, so only one context reaches `value`.
unsafe impl<T: Send> Sync for SpinLock<T> {}

impl<T> SpinLock<T> {
    /// A lock holding `value`; usable in a `static`.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// static COUNTER: SpinLock<u32> = SpinLock::new(0);
    ///
    /// *COUNTER.lock() += 1;
    /// ```
    pub const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Spins until the lock is free, then returns a guard that gives access to the value and
    /// releases the lock when dropped.
    ///
    /// Locking again while holding the guard on the same context never returns.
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

/// Access to a [`SpinLock`]'s value for as long as it lives; dropping it unlocks.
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

#[cfg(test)]
mod tests;
