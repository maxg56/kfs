//! The pure decision "is this timer due", on the wrapping Tick counter.

/// The longest delay or period, in Ticks: `is_due` tells a due Tick from a future one by the
/// distance on the wrapping counter, so it can look ahead 2^31 - 1 Ticks, about 248 days at
/// 100 Hz.
pub const MAX_DELAY: u32 = i32::MAX as u32;

/// Whether a timer due at Tick `due` is due at Tick `now`: `now` is at `due` or up to
/// [`MAX_DELAY`] Ticks past it, counted on the wrapping `u32`. A delay of 0 is due at once,
/// one of [`MAX_DELAY`] is not due until its end.
pub fn is_due(now: u32, due: u32) -> bool {
    now.wrapping_sub(due) <= MAX_DELAY
}
