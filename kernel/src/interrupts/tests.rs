use core::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::arch::x86::idt::raise_irq;
use crate::arch::x86::{self, pic, with_irqs_masked};

/// What a callback saw or did, since a callback takes no state.
static CALLS: AtomicU32 = AtomicU32::new(0);
static VECTOR: AtomicU32 = AtomicU32::new(0);
/// Return addresses of the frames walked from a callback, outermost last.
static RETS: [AtomicU32; WALK] = [const { AtomicU32::new(0) }; WALK];

const WALK: usize = 8;

fn masked(irq: u8) -> bool {
    pic::mask_register(irq >= 8) & 1 << (irq % 8) != 0
}

fn note_call(frame: &mut InterruptFrame) {
    CALLS.fetch_add(1, Ordering::Relaxed);
    VECTOR.store(frame.vector, Ordering::Relaxed);
}

#[test_case]
fn register_unmasks_the_irq_and_unregister_masks_it() {
    for irq in [5, 12] {
        assert!(masked(irq));
        register(irq, note_call);
        assert!(!masked(irq));
        unregister(irq);
        assert!(masked(irq));
    }
}

#[test_case]
fn a_registered_callback_runs_on_its_software_interrupt_and_sees_its_frame() {
    register(5, note_call);
    let (calls, count) = (CALLS.load(Ordering::Relaxed), count(5));
    raise_irq(5);
    assert_eq!(CALLS.load(Ordering::Relaxed), calls + 1);
    assert_eq!(VECTOR.load(Ordering::Relaxed), 0x25);
    assert_eq!(super::count(5), count + 1);
    unregister(5);
}

#[test_case]
fn an_unregistered_irq_is_masked_and_only_counted() {
    register(5, note_call);
    unregister(5);
    let (calls, count) = (CALLS.load(Ordering::Relaxed), count(5));
    raise_irq(5);
    assert_eq!(CALLS.load(Ordering::Relaxed), calls);
    assert_eq!(super::count(5), count + 1);
    assert!(masked(5));
}

#[test_case]
fn a_slave_irq_without_a_callback_returns_after_its_eoi() {
    let before = count(12);
    raise_irq(12);
    assert_eq!(count(12), before + 1);
}

#[test_case]
fn a_spurious_irq_is_ignored_and_not_counted() {
    register(7, note_call);
    let (calls, count7, count15) = (CALLS.load(Ordering::Relaxed), count(7), count(15));
    // Nothing is in service, so the PICs' last lines read as spurious.
    raise_irq(7);
    raise_irq(15);
    assert_eq!(CALLS.load(Ordering::Relaxed), calls);
    assert_eq!((count(7), count(15)), (count7, count15));
    unregister(7);
}

/// Records the return addresses of the frames above the callback's own.
fn walk_stack(_: &mut InterruptFrame) {
    let mut ebp = x86::ebp();
    for ret in &RETS {
        let Some(next) = x86::stack_word(ebp) else {
            break;
        };
        ret.store(x86::stack_word(ebp + 4).unwrap_or(0), Ordering::Relaxed);
        ebp = next as usize;
    }
}

/// Raises IRQ 6 from a frame of its own; returns the address the interrupt resumes at
/// and the one this function returns to.
#[inline(never)]
fn interrupted() -> (u32, u32) {
    let ret = x86::stack_word(x86::ebp() + 4).unwrap();
    raise_irq(6);
    (x86::ebp() as u32, ret)
}

#[test_case]
fn a_stack_trace_from_a_callback_goes_on_into_the_interrupted_function() {
    for ret in &RETS {
        ret.store(0, Ordering::Relaxed);
    }
    register(6, walk_stack);
    let (_, caller) = interrupted();
    unregister(6);
    let rets: [u32; WALK] = core::array::from_fn(|i| RETS[i].load(Ordering::Relaxed));
    // The stub's frame returns into `interrupted`, whose own frame returns to its caller.
    let at = rets
        .iter()
        .position(|&ret| ret == caller)
        .expect("the interrupted function's caller is not in the trace");
    assert!(at >= 1, "{rets:x?}");
    let inside = rets[at - 1];
    let me = interrupted as *const () as u32;
    assert!((me..me + 0x100).contains(&inside), "{inside:#x} {rets:x?}");
}

#[test_case]
fn enable_sets_the_interrupt_flag() {
    with_irqs_masked(|| {
        x86::disable_interrupts();
        enable();
        assert!(x86::interrupts_enabled());
    });
}

#[test_case]
fn is_registered_follows_register_and_unregister() {
    assert!(!is_registered(9));
    register(9, note_call);
    assert!(is_registered(9) && !is_registered(10));
    unregister(9);
    assert!(!is_registered(9));
}
