use core::fmt::Write as _;

use super::*;
use crate::arch::x86::gdt::KERNEL_CODE;
use crate::arch::x86::idt::{self, raise_irq};
use crate::drivers::vga::HEIGHT;
use crate::testing::Buffer;

fn run(line: &str) -> Buffer<4096> {
    let mut out = Buffer::default();
    super::super::super::run(line, &mut out);
    out
}

/// The `count=` of the `irq` line of `irq`.
fn count_of(irq: u8) -> u32 {
    let out = run("irq");
    let mut prefix = Buffer::<8>::default();
    let _ = write!(prefix, "IRQ{irq} ");
    let line = out
        .as_str()
        .lines()
        .find(|l| l.starts_with(prefix.as_str()));
    line.and_then(|l| l.rsplit("count=").next()?.parse().ok())
        .unwrap()
}

fn present_gates() -> usize {
    (0..=255).filter(|&v| idt::gate(v).is_some()).count()
}

#[test_case]
fn idt_shows_the_idtr_then_the_present_gates_then_counts_the_absent_ones() {
    let out = run("idt");
    let mut lines = out.as_str().lines();
    let idtr = lines.next().unwrap();
    assert!(idtr.starts_with("IDTR base=0x") && idtr.ends_with(" limit=0x07ff"));
    let first = lines.next().unwrap();
    assert!(first.starts_with("0 #DE 0x"));
    assert!(first.ends_with(" sel=0x08 interrupt DPL=0"));
    // As many gates as fit under the IDTR, then what is left, then the absent ones.
    let listed = present_gates().min(MAX_GATES);
    let mut rest = lines.skip(listed - 1);
    if present_gates() > MAX_GATES {
        let mut more = Buffer::<32>::default();
        let _ = write!(more, "... {} more gates", present_gates() - MAX_GATES);
        assert_eq!(rest.next(), Some(more.as_str()));
    }
    let mut absent = Buffer::<32>::default();
    let _ = write!(absent, "{} absent gates", 256 - present_gates());
    assert_eq!(rest.next(), Some(absent.as_str()));
    assert_eq!(rest.next(), None);
    assert!(out.as_str().lines().count() < HEIGHT);
}

#[test_case]
fn idt_with_a_vector_shows_the_idtr_and_that_gate_decoded() {
    for line in ["idt 33", "idt 0x21"] {
        let out = run(line);
        let mut lines = out.as_str().lines();
        assert!(lines.next().unwrap().starts_with("IDTR base=0x"));
        let gate = lines.next().unwrap();
        let mut selector = Buffer::<32>::default();
        let _ = write!(selector, " sel={KERNEL_CODE:#04x} interrupt DPL=0");
        assert!(gate.starts_with("33 IRQ1 0x"), "{gate}");
        assert!(gate.ends_with(selector.as_str()), "{gate}");
        assert_eq!(lines.next(), None);
    }
}

#[test_case]
fn idt_names_the_handler_by_its_symbol() {
    let out = run("idt 14");
    let gate = out.as_str().lines().nth(1).unwrap();
    assert!(gate.starts_with("14 #PF page fault 0x"), "{gate}");
    // A stub is no function of its own, but the Symbol table still names what holds it.
    let symbol = gate.split(' ').nth(5).unwrap();
    assert!(symbol.contains('+') || symbol == "?", "{gate}");
}

#[test_case]
fn idt_names_the_syscall_gate_and_its_dpl() {
    let out = run("idt 0x80");
    let line = out.as_str().lines().nth(1).unwrap();
    assert!(line.starts_with("128 syscall "), "{line}");
    assert!(line.ends_with("interrupt DPL=3"), "{line}");
}

#[test_case]
fn idt_says_so_for_an_absent_gate_and_refuses_a_bad_vector() {
    assert!(
        run("idt 255")
            .as_str()
            .ends_with("idt: no gate at vector 255\n")
    );
    for line in ["idt x", "idt 256", "idt -1", "idt 1 2"] {
        assert_eq!(run(line).as_str(), "usage: idt [vector]\n", "{line}");
    }
}

#[test_case]
fn irq_lists_the_sixteen_irqs_with_their_state() {
    let out = run("irq");
    assert_eq!(out.as_str().lines().count(), 16);
    assert!(out.as_str().lines().all(|l| l.starts_with("IRQ")));
    // The cascade is the one open IRQ with no callback; the others start masked.
    assert!(
        run("irq")
            .as_str()
            .lines()
            .nth(2)
            .unwrap()
            .contains("unmasked callback=no")
    );
    assert_eq!(run("irq x").as_str(), "usage: irq\n");
}

#[test_case]
fn irq_shows_a_registered_callback_and_unmasked_state() {
    fn nothing(_: &mut crate::interrupts::InterruptFrame) {}
    let line12 = || {
        let out = run("irq");
        let mut line = Buffer::<80>::default();
        let _ = line.write_str(out.as_str().lines().nth(12).unwrap());
        line
    };
    assert!(line12().as_str().contains(" masked callback=no"));
    crate::interrupts::register(12, nothing);
    assert!(line12().as_str().contains(" unmasked callback=yes"));
    crate::interrupts::unregister(12);
    assert!(line12().as_str().contains(" masked callback=no"));
}

#[test_case]
fn irq_counts_grow_after_a_software_interrupt_on_the_vector() {
    let before = count_of(1);
    raise_irq(1);
    assert_eq!(count_of(1), before + 1);
}
