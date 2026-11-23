use core::fmt::{Arguments, Write as _};

use super::super::run;
use crate::memory::{Contiguous, Heap, kfree, kmalloc, stats, vfree, vmalloc};
use crate::testing::Buffer;

/// A known zone in the Kernel image.
static ZONE: [u8; 16] = *b"KFS dump zone \x01\xff";

/// The output of the command line `line`.
fn output(line: Arguments) -> Buffer<4096> {
    let mut text = Buffer::<64>::default();
    let _ = text.write_fmt(line);
    let mut out = Buffer::default();
    run(text.as_str(), &mut out);
    out
}

#[test_case]
fn mem_lists_the_regions_then_the_frames() {
    let out = output(format_args!("mem"));
    let mut lines = out.as_str().lines();
    assert!(
        lines
            .clone()
            .any(|l| l.starts_with("0x00100000-") && l.ends_with("type 1 usable"))
    );
    assert!(lines.clone().any(|l| l.ends_with("reserved")));
    let total = stats().total;
    let mut want = Buffer::<32>::default();
    let _ = write!(want, "Frames: {total} total, ");
    assert!(lines.next_back().unwrap().starts_with(want.as_str()));
}

#[test_case]
fn page_shows_the_physical_address_flags_and_space_or_not_mapped() {
    let vga = output(format_args!("page 0xb8000"));
    assert!(
        vga.as_str()
            .starts_with("0x000b8000 (identity): phys 0x000b8000 PW-")
    );
    let addr = ZONE.as_ptr() as u32;
    let mut want = Buffer::<64>::default();
    let _ = write!(
        want,
        "{addr:#010x} (Kernel space): phys {:#010x} P--",
        addr - 0xC000_0000
    );
    assert!(
        output(format_args!("page {addr}"))
            .as_str()
            .starts_with(want.as_str())
    );
    let guard = output(format_args!("page 0x200000"));
    assert_eq!(guard.as_str(), "0x00200000 (guard): not mapped\n");
    let user = output(format_args!("page 0x500000"));
    assert_eq!(user.as_str(), "0x00500000 (User space): not mapped\n");
    let recursive = output(format_args!("page 0xffc00000"));
    assert!(
        recursive
            .as_str()
            .starts_with("0xffc00000 (recursive): phys ")
    );
}

#[test_case]
fn heap_lists_the_blocks_then_the_end_of_each_heap() {
    for (arg, alloc, free) in [
        ("k", kmalloc as fn(_) -> _, kfree as fn(_)),
        ("v", vmalloc, vfree),
    ] {
        let ptr = alloc(40).unwrap();
        let mut want = Buffer::<32>::default();
        let _ = writeln!(want, "{:#010x}       48 used", ptr.as_ptr() as u32);
        let out = output(format_args!("heap {arg}"));
        assert!(out.as_str().contains(want.as_str()), "{arg}");
        assert!(
            out.as_str()
                .lines()
                .next_back()
                .unwrap()
                .starts_with("heap end 0x")
        );
        free(ptr);
    }
    let (default, kernel) = (output(format_args!("heap")), output(format_args!("heap k")));
    assert_eq!(default.as_str(), kernel.as_str());
}

static FRESH: Heap<Contiguous> = Heap::new();

#[test_case]
fn heap_says_when_a_heap_never_grew() {
    let mut out = Buffer::<64>::default();
    super::list(&FRESH, &mut out);
    assert_eq!(out.as_str(), "heap never grew\n");
}

#[test_case]
fn dump_shows_hex_and_ascii_16_bytes_per_line() {
    let addr = ZONE.as_ptr() as u32;
    let mut want = Buffer::<96>::default();
    let hex = "4b 46 53 20 64 75 6d 70 20 7a 6f 6e 65 20 01 ff";
    let _ = writeln!(want, "{addr:#010x}: {hex} KFS dump zone ..");
    assert_eq!(
        output(format_args!("dump {addr} 16")).as_str(),
        want.as_str()
    );
    assert_eq!(
        output(format_args!("dump {addr}")).as_str().lines().count(),
        8
    );
    let short = output(format_args!("dump {addr} 3"));
    let mut want = Buffer::<96>::default();
    let _ = writeln!(want, "{addr:#010x}: 4b 46 53{:39} KFS", "");
    assert_eq!(short.as_str(), want.as_str());
}

#[test_case]
fn dump_refuses_a_range_with_an_unmapped_page() {
    let guard = output(format_args!("dump 0x200000"));
    assert_eq!(guard.as_str(), "dump: 0x00200000+128 is not mapped\n");
    // Mapped at its start only: the second Page of the range is the guard.
    let edge = output(format_args!("dump 0xfffff 2"));
    assert_eq!(edge.as_str(), "dump: 0x000fffff+2 is not mapped\n");
    let wrap = output(format_args!("dump 0xfffffff0 32"));
    assert_eq!(wrap.as_str(), "dump: 0xfffffff0+32 is not mapped\n");
}

#[test_case]
fn bad_arguments_print_the_usage() {
    let lines = [
        ("mem 1", "mem"),
        ("page", "page <addr>"),
        ("page x", "page <addr>"),
        ("page 1 2", "page <addr>"),
        ("heap x", "heap [k|v]"),
        ("heap k v", "heap [k|v]"),
        ("dump", "dump <addr> [len]"),
        ("dump 0xb8000 0", "dump <addr> [len]"),
        ("dump 0xb8000 257", "dump <addr> [len]"),
        ("dump 0xb8000 4 5", "dump <addr> [len]"),
        ("dump zz", "dump <addr> [len]"),
    ];
    for (line, usage) in lines {
        let out = output(format_args!("{line}"));
        let mut want = Buffer::<32>::default();
        let _ = writeln!(want, "usage: {usage}");
        assert_eq!(out.as_str(), want.as_str(), "{line}");
    }
}
