use super::super::Gate;
use super::*;

#[test_case]
fn an_interrupt_gate_decodes_from_fixed_bytes() {
    // Offset 0x12345678, selector 0x0008, attributes 0x8E: present, ring 0, 32-bit interrupt.
    let raw = u64::from_le_bytes([0x78, 0x56, 0x08, 0x00, 0x00, 0x8E, 0x34, 0x12]);
    let gate = decode(raw).unwrap();
    assert_eq!(gate.offset, 0x1234_5678);
    assert_eq!(gate.selector, 0x08);
    assert_eq!(gate.kind, GateKind::Interrupt);
    assert_eq!(gate.dpl, 0);
}

#[test_case]
fn the_attribute_byte_gives_the_type_and_the_dpl() {
    let with = |attributes: u8| decode(Gate::new(0xC010_0000, 0x1B, attributes).0).unwrap();
    assert_eq!(with(0x8F).kind, GateKind::Trap);
    assert_eq!(with(0x85).kind, GateKind::Task);
    assert_eq!(with(0x86).kind, GateKind::Other(6));
    assert_eq!((with(0xEE).kind, with(0xEE).dpl), (GateKind::Interrupt, 3));
    assert_eq!(with(0xAE).dpl, 1);
    assert_eq!(with(0xEE).selector, 0x1B);
}

#[test_case]
fn an_absent_gate_decodes_to_nothing_whatever_its_other_bits() {
    assert_eq!(decode(0), None);
    assert_eq!(decode(Gate::new(0xC010_0000, 0x08, 0x0E).0), None);
}

#[test_case]
fn a_vector_is_an_exception_an_irq_the_syscalls_or_none_of_them() {
    assert_eq!(classify(0), Vector::Exception("#DE divide error"));
    assert_eq!(classify(13), Vector::Exception("#GP general protection"));
    assert_eq!(classify(32), Vector::Irq(0));
    assert_eq!(classify(47), Vector::Irq(15));
    assert_eq!(classify(48), Vector::Other);
    assert_eq!(classify(0x80), Vector::Syscall);
}
