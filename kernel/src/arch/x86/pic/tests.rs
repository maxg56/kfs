use super::lines::*;
use super::*;
use crate::arch::x86::eflags;

/// EFLAGS' Interrupt Flag.
const IF: u32 = 1 << 9;

#[test_case]
fn an_irq_maps_to_its_pic_and_bit() {
    assert_eq!(
        Line::of(1),
        Line {
            command: 0x20,
            bit: 1
        }
    );
    assert_eq!(Line::of(1).data(), 0x21);
    assert_eq!(
        Line::of(12),
        Line {
            command: 0xA0,
            bit: 4
        }
    );
    assert_eq!(Line::of(12).data(), 0xA1);
    assert_eq!(
        Line::of(15),
        Line {
            command: 0xA0,
            bit: 7
        }
    );
}

#[test_case]
fn a_master_irq_gets_one_eoi_and_a_slave_irq_gets_two() {
    assert_eq!(eoi_ports(0), [Some(0x20), None]);
    assert_eq!(eoi_ports(7), [Some(0x20), None]);
    assert_eq!(eoi_ports(8), [Some(0xA0), Some(0x20)]);
    assert_eq!(eoi_ports(12), [Some(0xA0), Some(0x20)]);
}

#[test_case]
fn a_spurious_irq7_gets_no_eoi_and_a_spurious_irq15_only_the_masters() {
    assert_eq!(spurious_eoi_ports(7), [None, None]);
    assert_eq!(spurious_eoi_ports(15), [Some(0x20), None]);
}

#[test_case]
fn the_vectors_clear_the_exceptions_and_the_cascade_is_wired_both_ways() {
    assert_eq!((MASTER_OFFSET, SLAVE_OFFSET), (32, 40));
    assert_eq!(ICW3_MASTER, 0b100);
    assert_eq!(ICW3_SLAVE, 2);
}

#[test_case]
fn init_masks_everything_but_the_cascade_and_leaves_interrupts_off() {
    init();
    assert_eq!(mask_register(false), 0xFB);
    assert_eq!(mask_register(true), 0xFF);
    assert_eq!(eflags() & IF, 0);
}

#[test_case]
fn mask_and_unmask_flip_the_right_bit_of_the_right_pic() {
    init();
    unmask(1);
    assert_eq!(mask_register(false), 0xF9);
    assert_eq!(mask_register(true), 0xFF);
    unmask(12);
    assert_eq!(mask_register(false), 0xF9);
    assert_eq!(mask_register(true), 0xEF);
    mask(1);
    mask(12);
    assert_eq!(mask_register(false), 0xFB);
    assert_eq!(mask_register(true), 0xFF);
}

#[test_case]
fn only_irq7_and_irq15_can_be_spurious() {
    assert!((0..15).filter(|&irq| irq != 7).all(|irq| !is_spurious(irq)));
    // Nothing is in service, so the last line of each PIC reads as spurious.
    assert!(is_spurious(7));
    assert!(is_spurious(15));
}

#[test_case]
fn is_masked_follows_the_mask_register_of_either_pic() {
    init();
    assert!((0..16).all(|irq| is_masked(irq) == (irq != CASCADE_IRQ)));
    unmask(12);
    assert!(!is_masked(12) && is_masked(11));
    mask(12);
    assert!(is_masked(12));
}
