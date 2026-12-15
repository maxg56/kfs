use core::arch::asm;

use super::queue::OutQueue;
use super::*;
use crate::arch::x86::{wait_for_interrupt_unless, with_irqs_masked};
use crate::terminal::{self, last_printed_line};

/// Kernel space no test maps.
const UNMAPPED: u32 = 0xD800_0000;

/// The text on the last printed line, up to its first blank.
fn last_line_starts_with(text: &[u8]) -> bool {
    last_printed_line().map(|cell| cell.byte).starts_with(text)
}

/// Empties the queue and the Active Terminal and prints a line, so the next printed line is easy to find.
fn fresh() {
    drain();
    terminal::clear();
    crate::kprintln!("marker");
}

fn write_str(fd: u32, text: &str) -> u32 {
    call(WRITE, [fd, text.as_ptr() as u32, text.len() as u32, 0, 0])
}

#[test_case]
fn an_unknown_syscall_returns_enosys_and_keeps_the_other_registers() {
    let values = [
        0x1111_1111,
        0x2222_2222,
        0x3333_3333,
        0x4444_4444,
        0x5555_5555,
    ];
    let [mut ebx, mut ecx, mut edx, mut edi, mut esi] = values;
    let eax: u32;
    // SAFETY: `int 0x80` goes to the syscall stub, which restores every register but EAX
    // and returns right after it. LLVM keeps ESI for itself, so it is swapped with a
    // register of ours around the `int`; no register is left for ESP, checked below.
    unsafe {
        asm!(
            "xchg esi, {esi}",
            "int 0x80",
            "xchg esi, {esi}",
            esi = inout(reg) esi,
            inout("eax") 0xFFFF_u32 => eax,
            inout("ebx") ebx,
            inout("ecx") ecx,
            inout("edx") edx,
            inout("edi") edi,
        )
    };
    assert_eq!(eax as i32, -(ENOSYS as i32));
    assert_eq!([ebx, ecx, edx, edi, esi], values);
}

#[test_case]
fn a_syscall_leaves_the_stack_as_it_was() {
    let moved: u32;
    // SAFETY: as above.
    unsafe {
        asm!(
            "mov {moved}, esp",
            "int 0x80",
            "sub {moved}, esp",
            moved = out(reg) moved,
            inout("eax") 0xFFFF_u32 => _,
        )
    };
    assert_eq!(moved, 0);
}

#[test_case]
fn the_enosys_code_is_minus_38() {
    assert_eq!(ENOSYS, 38);
    assert_eq!(call(1234, [0; 5]) as i32, -38);
}

#[test_case]
fn getpid_is_the_kernel() {
    assert_eq!(call(GETPID, [7, 7, 7, 7, 7]), 1);
}

#[test_case]
fn write_returns_the_byte_count_and_the_text_reaches_the_terminal_once_drained() {
    for fd in [1, 2] {
        fresh();
        assert_eq!(write_str(fd, "from a syscall\n"), 15);
        // Queued, not printed: the handler printed nothing.
        assert!(!last_line_starts_with(b"from a syscall"));
        drain();
        assert!(last_line_starts_with(b"from a syscall"));
    }
}

#[test_case]
fn write_refuses_another_fd_a_bad_pointer_and_takes_an_empty_write() {
    assert_eq!(write_str(0, "no") as i32, -(EBADF as i32));
    assert_eq!(write_str(3, "no") as i32, -(EBADF as i32));
    assert_eq!(call(WRITE, [1, UNMAPPED, 4, 0, 0]) as i32, -(EFAULT as i32));
    // A range that wraps past 4 GiB.
    assert_eq!(
        call(WRITE, [1, u32::MAX - 1, 8, 0, 0]) as i32,
        -(EFAULT as i32)
    );
    assert_eq!(call(WRITE, [1, UNMAPPED, 0, 0, 0]), 0);
    drain();
}

#[test_case]
fn write_stops_at_what_fits_and_says_again_when_nothing_does() {
    drain();
    let text = [b'x'; OUT_CAPACITY + 10];
    let written = call(WRITE, [1, text.as_ptr() as u32, text.len() as u32, 0, 0]);
    assert_eq!(written as usize, OUT_CAPACITY);
    assert_eq!(write_str(1, "more") as i32, -(EAGAIN as i32));
    fresh();
    assert_eq!(write_str(1, "ok\n"), 3);
    drain();
}

#[test_case]
fn non_ascii_bytes_print_as_question_marks() {
    fresh();
    let bytes = [b'a', 0xFF, 0x01, b'b', b'\n'];
    assert_eq!(call(WRITE, [1, bytes.as_ptr() as u32, 5, 0, 0]), 5);
    drain();
    assert_eq!(&last_printed_line().map(|c| c.byte)[..6], b"a??b  ");
}

#[test_case]
fn the_queue_keeps_order_across_the_wrap_and_refuses_what_does_not_fit() {
    let queue = OutQueue::<8>::new();
    assert_eq!(queue.push(b"abcdef"), 6);
    let mut out = [0; 4];
    assert_eq!(queue.pop(&mut out), 4);
    assert_eq!(&out, b"abcd");
    // Two bytes left and six free: "ghijkl" wraps, "mn" does not fit.
    assert_eq!(queue.push(b"ghijklmn"), 6);
    let mut out = [0; 8];
    assert_eq!(queue.pop(&mut out), 8);
    assert_eq!(&out, b"efghijkl");
    assert_eq!(queue.pop(&mut out), 0);
}

#[test_case]
fn queued_output_keeps_the_loop_from_sleeping_until_drained() {
    fresh();
    assert!(!output_pending());
    assert_eq!(write_str(1, "ok\n"), 3);
    assert!(output_pending());
    // Every IRQ is masked: if this slept, nothing would wake it and the test would time out.
    with_irqs_masked(|| wait_for_interrupt_unless(crate::input::work_pending));
    drain();
    assert!(!output_pending());
}
