use super::*;
use crate::arch::x86::idt::raise_irq;
use crate::arch::x86::port::outb;
use crate::interrupts::{self, InterruptFrame};

/// Scancode set 1 make code of the A key.
const A_MAKE: u8 = 0x1E;
/// Its break code: releases are never reported.
const A_BREAK: u8 = 0x9E;

fn press_a(_: &mut InterruptFrame) {
    feed(A_MAKE);
}

fn press_and_release_a(_: &mut InterruptFrame) {
    feed(A_MAKE);
    feed(A_BREAK);
}

fn drain() {
    while next_key().is_some() {}
}

#[test_case]
fn a_scancode_fed_from_the_irq1_callback_reaches_next_key() {
    drain();
    interrupts::register(1, press_a);
    raise_irq(1);
    interrupts::unregister(1);
    assert_eq!(next_key(), Some(Key::Char('a')));
    assert_eq!(next_key(), None);
}

#[test_case]
fn a_release_fed_from_the_callback_queues_nothing() {
    drain();
    interrupts::register(1, press_and_release_a);
    raise_irq(1);
    interrupts::unregister(1);
    assert_eq!(next_key(), Some(Key::Char('a')));
    assert_eq!(next_key(), None);
}

#[test_case]
fn more_keys_than_the_queue_holds_are_lost_without_blocking_the_handler() {
    drain();
    interrupts::register(1, press_a);
    for _ in 0..queue::QUEUE_SIZE + 4 {
        raise_irq(1);
    }
    interrupts::unregister(1);
    let mut queued = 0;
    while next_key().is_some() {
        queued += 1;
    }
    assert_eq!(queued, queue::QUEUE_SIZE);
}

#[test_case]
fn init_registers_the_irq1_callback() {
    drain();
    init();
    let before = interrupts::count(1);
    // The test machine has no key waiting on the controller: `poll` finds nothing.
    raise_irq(1);
    interrupts::unregister(1);
    assert_eq!(interrupts::count(1), before + 1);
    assert_eq!(next_key(), None);
}

#[test_case]
fn has_key_tells_whether_next_key_would_return_one() {
    drain();
    assert!(!has_key());
    feed(A_MAKE);
    assert!(has_key());
    drain();
    assert!(!has_key());
}

/// 8042 command: the next byte written to the data port lands in the output buffer, as if
/// the keyboard had sent it.
const WRITE_OUTPUT_BUFFER: u8 = 0xD2;
const INPUT_FULL: u8 = 1 << 1;

fn status() -> u8 {
    // SAFETY: reading the 8042 status has no side effect.
    unsafe { inb(STATUS_PORT) }
}

fn wait_input_empty() {
    for _ in 0..100_000 {
        if status() & INPUT_FULL == 0 {
            return;
        }
    }
    panic!("the 8042 never emptied its input buffer");
}

/// Leaves `byte` in the controller's output buffer, as a key hit before boot would.
fn plant_byte(byte: u8) {
    wait_input_empty();
    // SAFETY: 0xD2 is the 8042's "write output buffer" command; the byte that follows only
    // fills the buffer the Kernel is about to read, and nothing is sent to the keyboard.
    unsafe { outb(STATUS_PORT, WRITE_OUTPUT_BUFFER) };
    wait_input_empty();
    // SAFETY: as above.
    unsafe { outb(DATA_PORT, byte) };
}

#[test_case]
fn init_empties_a_byte_left_in_the_controller_so_irq1_can_fire_again() {
    // Edge-triggered IRQ1 stays high while the buffer is full: no new edge, no interrupt.
    drain();
    while status() & OUTPUT_FULL != 0 {
        // SAFETY: the status says a byte is waiting; reading it consumes it.
        unsafe { inb(DATA_PORT) };
    }
    plant_byte(A_MAKE);
    assert!(
        status() & OUTPUT_FULL != 0,
        "the planted byte never arrived"
    );
    init();
    interrupts::unregister(1);
    assert!(
        status() & OUTPUT_FULL == 0,
        "init left a byte in the output buffer"
    );
    assert_eq!(next_key(), None);
}

fn restore_us() {
    assert!(set_layout("us"));
}

#[test_case]
fn layout_fr_changes_the_decoding_of_the_next_scancode() {
    drain();
    assert_eq!(layout_name(), "us");
    feed(0x10);
    assert_eq!(next_key(), Some(Key::Char('q')));
    assert!(set_layout("fr"));
    assert_eq!(layout_name(), "fr");
    feed(0x10);
    feed(0xE0);
    feed(0x38);
    feed(0x0B);
    feed(0xE0);
    feed(0xB8);
    restore_us();
    assert_eq!(next_key(), Some(Key::Char('a')));
    assert_eq!(next_key(), Some(Key::Char('@')));
    feed(0x10);
    assert_eq!(next_key(), Some(Key::Char('q')));
}

#[test_case]
fn an_unknown_layout_changes_nothing() {
    assert!(!set_layout("de"));
    assert!(!set_layout(""));
    assert_eq!(layout_name(), "us");
}

#[test_case]
fn modifiers_held_during_a_layout_change_stay_right() {
    drain();
    // Shift and AltGr go down on US, then the layout changes under them.
    feed(0x2A);
    feed(0xE0);
    feed(0x38);
    assert!(set_layout("fr"));
    feed(0x02); // AltGr beats Shift, but 1 has no AltGr character
    feed(0xE0);
    feed(0xB8);
    feed(0x02); // Shift still held: 1
    feed(0xAA);
    feed(0x02); // released: &
    restore_us();
    assert_eq!(next_key(), Some(Key::Char('1')));
    assert_eq!(next_key(), Some(Key::Char('&')));
    assert_eq!(next_key(), None);
}
