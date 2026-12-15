//! The two 8259 PICs: remapped off the Exception vectors, every IRQ masked but the cascade.
//! The port numbers, bits and ICW bytes are plain functions and constants (tested without
//! hardware); only the few port writes are `unsafe`.
mod lines;

use lines::{Line, eoi_ports, spurious_eoi_ports};

use super::port::{inb, outb};

/// The master PIC's command port; its data (mask) port is the next one.
const MASTER_COMMAND: u16 = 0x20;
/// The slave PIC's command port; its data (mask) port is the next one.
const SLAVE_COMMAND: u16 = 0xA0;
/// An unused port: a write to it takes about a microsecond, the 8259 needs that between ICWs.
const IO_WAIT_PORT: u16 = 0x80;

/// ICW1: start the initialisation sequence (bit 4) and expect ICW4 (bit 0).
const ICW1_INIT_ICW4: u8 = 0x11;
/// ICW4: 8086 mode (bit 0), normal EOI, not buffered.
const ICW4_8086: u8 = 0x01;
/// The master's first vector: IRQs 0-7 land on 32-39, past the 32 Exceptions.
pub const MASTER_OFFSET: u8 = 32;
/// The slave's first vector: IRQs 8-15 land on 40-47.
pub const SLAVE_OFFSET: u8 = MASTER_OFFSET + 8;
/// The IRQ on which the slave is cascaded into the master.
pub const CASCADE_IRQ: u8 = 2;
/// ICW3 for the master: a bit mask of the lines that have a slave (here IRQ2).
const ICW3_MASTER: u8 = 1 << CASCADE_IRQ;
/// ICW3 for the slave: its cascade identity, the IRQ number of the master line it hangs on.
const ICW3_SLAVE: u8 = CASCADE_IRQ;
/// Every IRQ masked except the cascade, which the master needs to hear the slave.
const MASTER_MASK: u8 = !ICW3_MASTER;
const SLAVE_MASK: u8 = 0xFF;

/// The EOI command, written to a command port.
const EOI: u8 = 0x20;
/// OCW3: the next read of the command port returns the ISR (In-Service Register).
const READ_ISR: u8 = 0x0B;
/// The IRQ (7 on the master, 15 on the slave) a PIC raises when a line dropped before the
/// CPU acknowledged it: the last line of each PIC.
const SPURIOUS_LINE: u8 = 7;

fn write(port: u16, value: u8) {
    // SAFETY: the ports are the 8259 PICs' (and the unused wait port), which every PC has;
    // the writes are the documented init sequence, mask and EOI commands.
    unsafe { outb(port, value) };
}

fn read(port: u16) -> u8 {
    // SAFETY: a read of an 8259 register has no side effect beyond selecting what the next
    // read returns, which every reader here sets first.
    unsafe { inb(port) }
}

fn io_wait() {
    write(IO_WAIT_PORT, 0);
}

/// Writes one init byte to a data port, then waits.
fn icw(port: u16, value: u8) {
    write(port, value);
    io_wait();
}

/// Remaps the IRQs to vectors 32-47 and masks all but the cascade. Interrupts stay off.
pub fn init() {
    for (command, offset, wiring, mask) in [
        (MASTER_COMMAND, MASTER_OFFSET, ICW3_MASTER, MASTER_MASK),
        (SLAVE_COMMAND, SLAVE_OFFSET, ICW3_SLAVE, SLAVE_MASK),
    ] {
        icw(command, ICW1_INIT_ICW4);
        icw(command + 1, offset);
        icw(command + 1, wiring);
        icw(command + 1, ICW4_8086);
        write(command + 1, mask);
    }
}

/// The mask register of the master (`false`) or the slave (`true`): a set bit is a masked IRQ.
#[cfg_attr(not(test), allow(dead_code))] // read by the tests
pub fn mask_register(slave: bool) -> u8 {
    read(if slave { SLAVE_COMMAND } else { MASTER_COMMAND } + 1)
}

/// Whether `irq` (0-15) is masked at the PIC.
pub fn is_masked(irq: u8) -> bool {
    let line = Line::of(irq);
    read(line.data()) & 1 << line.bit != 0
}

/// Masks `irq` (0-15): the PIC no longer forwards it to the CPU.
pub fn mask(irq: u8) {
    let line = Line::of(irq);
    write(line.data(), read(line.data()) | 1 << line.bit);
}

/// Unmasks `irq` (0-15): the owner of the line asks for its interrupts.
pub fn unmask(irq: u8) {
    let line = Line::of(irq);
    write(line.data(), read(line.data()) & !(1 << line.bit));
}

fn send(ports: [Option<u16>; 2]) {
    for port in ports.into_iter().flatten() {
        write(port, EOI);
    }
}

/// Ends `irq`: an EOI to the slave if it is one of its IRQs (8-15), then to the master.
pub fn eoi(irq: u8) {
    send(eoi_ports(irq));
}

/// Whether `irq` is spurious. Only IRQ7 and IRQ15 can be: the PIC then raises its last
/// line while its ISR bit for it is clear.
pub fn is_spurious(irq: u8) -> bool {
    if irq % 8 != SPURIOUS_LINE || irq > 15 {
        return false;
    }
    let command = Line::of(irq).command;
    write(command, READ_ISR);
    read(command) & 1 << SPURIOUS_LINE == 0
}

/// Ends a spurious `irq`: nothing for IRQ7, an EOI to the master only for IRQ15.
pub fn eoi_spurious(irq: u8) {
    send(spurious_eoi_ports(irq));
}

#[cfg(test)]
mod tests;
