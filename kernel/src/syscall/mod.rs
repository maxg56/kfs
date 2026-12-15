//! System calls on `int 0x80` (ADR 0015): the dispatcher the IDT's gate `0x80` ends in.
//!
//! The Linux i386 convention: the number in EAX, the arguments in EBX, ECX, EDX, ESI and
//! EDI, the result in EAX (`-errno` on failure). A syscall runs inside the interrupt, so
//! it follows the lock rule: no lock, no print. `write` queues its bytes and [`drain`]
//! prints them from normal code.

mod queue;

use core::sync::atomic::{AtomicBool, Ordering};

use queue::OutQueue;

use crate::arch::x86::idt::InterruptFrame;
use crate::arch::x86::paging::read_mapped;
use crate::kprint;

/// `write(fd, ptr, len)`: the number of bytes queued for the Active Terminal.
pub const WRITE: u32 = 0;
/// `getpid()`: always 1, the Kernel; there are no processes.
pub const GETPID: u32 = 1;

/// Bad file descriptor.
pub const EBADF: u32 = 9;
/// Try again: the output queue is full.
pub const EAGAIN: u32 = 11;
/// Bad address: part of the range is not mapped.
pub const EFAULT: u32 = 14;
/// No such syscall.
pub const ENOSYS: u32 = 38;

/// What `write` has queued and `drain` has not printed yet.
const OUT_CAPACITY: usize = 1024;
static OUT: OutQueue<OUT_CAPACITY> = OutQueue::new();
/// Bytes copied at a time between the caller's memory and the queue, on the handler's stack.
const CHUNK: usize = 64;

/// `-errno` as the register value the caller reads.
const fn fail(errno: u32) -> u32 {
    errno.wrapping_neg()
}

/// What the gate `0x80` stub does: runs the syscall in EAX with the arguments in the
/// other registers and writes the result into the frame's EAX. Takes no lock, prints nothing.
pub fn dispatch(frame: &mut InterruptFrame) {
    let r = &mut frame.regs;
    r.eax = match r.eax {
        WRITE => write(r.ebx, r.ecx, r.edx),
        GETPID => 1,
        _ => fail(ENOSYS),
    };
}

/// `write`: copies `len` bytes at `ptr` into the output queue, for fd 1 (standard output)
/// and fd 2 (standard error), both the Active Terminal. Returns what fit, so possibly less
/// than `len`, or `-EAGAIN` if nothing did.
///
/// The pointer is not trusted: `read_mapped` refuses a range with any unmapped Page
/// (`-EFAULT`) instead of faulting. There is no ring 3 yet, so it does not check that
/// the Pages are User space; the process code (KFS-5) must add that.
fn write(fd: u32, ptr: u32, len: u32) -> u32 {
    if !matches!(fd, 1 | 2) {
        return fail(EBADF);
    }
    let mut done = 0u32;
    let mut chunk = [0u8; CHUNK];
    while done < len {
        let n = (len - done).min(CHUNK as u32) as usize;
        let buf = &mut chunk[..n];
        // `ptr + done` cannot wrap: `read_mapped` would have refused the previous chunk.
        if !read_mapped(ptr.wrapping_add(done), buf) {
            return if done > 0 { done } else { fail(EFAULT) };
        }
        let queued = OUT.push(buf);
        done += queued as u32;
        if queued < n {
            return if done > 0 { done } else { fail(EAGAIN) };
        }
    }
    done
}

/// Prints what `write` queued onto the Active Terminal. Call it from normal code, with no
/// lock held; bytes that are not printable ASCII or a newline show as `?`.
pub fn drain() {
    // The queue has one consumer: a second `drain` that interrupts the first would see
    // the same bytes.
    static DRAINING: AtomicBool = AtomicBool::new(false);
    if DRAINING.swap(true, Ordering::Acquire) {
        return;
    }
    let mut bytes = [0u8; CHUNK];
    loop {
        let n = OUT.pop(&mut bytes);
        if n == 0 {
            break;
        }
        for byte in &mut bytes[..n] {
            if !(matches!(*byte, b' '..=b'~' | b'\n')) {
                *byte = b'?';
            }
        }
        // Only ASCII is left, so this holds.
        if let Ok(text) = core::str::from_utf8(&bytes[..n]) {
            kprint!("{text}");
        }
    }
    DRAINING.store(false, Ordering::Release);
}

/// Whether `write` queued bytes [`drain`] has not printed: what the `kmain` loop checks, with
/// interrupts off, before it sleeps.
pub fn output_pending() -> bool {
    !OUT.is_empty()
}

/// Runs syscall `number` with `args` through `int 0x80`, as a caller in ring 0 (the tests)
/// would, and returns EAX.
#[cfg(test)]
pub fn call(number: u32, args: [u32; 5]) -> u32 {
    crate::arch::x86::idt::int80(number, args)
}

#[cfg(test)]
mod tests;
