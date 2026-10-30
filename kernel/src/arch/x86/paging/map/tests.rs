use super::super::DIRECTORY;
use super::*;
use crate::arch::x86::paging::PRESENT;
use crate::memory::{alloc_frame, free_frame};

/// Kernel-space Pages no table maps yet at boot (directory entry 832).
const A: u32 = 0xD000_0000;
const B: u32 = A + 0x1000;
const C: u32 = A + 0x2000;

fn frame() -> u32 {
    alloc_frame().unwrap().start().0
}

fn give_back(frame: u32) {
    free_frame(crate::memory::Frame::at(crate::memory::PhysAddr(frame)).unwrap()).unwrap();
}

fn table() -> Option<u32> {
    alloc_frame().map(|f| f.start().0)
}

fn poke(addr: u32, value: u32) {
    // SAFETY: tests only poke Pages they just mapped writable onto Frames they own.
    unsafe { (addr as *mut u32).write_volatile(value) };
}

fn peek(addr: u32) -> u32 {
    // SAFETY: as in `poke`.
    unsafe { (addr as *const u32).read_volatile() }
}

#[test_case]
fn map_translate_unmap_round_trip_with_and_without_a_new_table() {
    // 0xC03F_F000 sits in the image's Page Table, past the image.
    for page in [A + 0x40_0000, 0xC03F_F000] {
        let f = frame();
        assert_eq!(map(page, f, WRITABLE, table), Ok(()));
        assert_eq!(
            translate(page + 0x123),
            Some((f + 0x123, PRESENT | WRITABLE))
        );
        assert_eq!(unmap(page), Ok(f));
        assert_eq!(translate(page), None);
        give_back(f);
    }
}

#[test_case]
fn one_frame_mapped_twice_shows_the_same_bytes() {
    let f = frame();
    map(A, f, WRITABLE, table).unwrap();
    map(B, f, WRITABLE, table).unwrap();
    poke(A + 8, 0xC0FF_EE00);
    assert_eq!(peek(B + 8), 0xC0FF_EE00);
    assert_eq!((unmap(A), unmap(B)), (Ok(f), Ok(f)));
    give_back(f);
}

#[test_case]
fn remapping_a_page_flushes_its_tlb_entry() {
    let (one, two) = (frame(), frame());
    map(B, one, WRITABLE, table).unwrap();
    map(C, two, WRITABLE, table).unwrap();
    poke(B, 1);
    poke(C, 2);
    map(A, one, 0, table).unwrap();
    assert_eq!(peek(A), 1);
    assert_eq!(unmap(A), Ok(one));
    map(A, two, 0, table).unwrap();
    assert_eq!(peek(A), 2);
    for page in [A, B, C] {
        unmap(page).unwrap();
    }
    give_back(one);
    give_back(two);
}

#[test_case]
fn bad_requests_are_refused() {
    let f = frame();
    map(A, f, WRITABLE, table).unwrap();
    assert_eq!(map(A, f, WRITABLE, table), Err(MapError::AlreadyMapped));
    assert_eq!(map(B + 4, f, 0, table), Err(MapError::Unaligned));
    assert_eq!(map(B, f + 4, 0, table), Err(MapError::Unaligned));
    assert_eq!(map(B, f, USER, table), Err(MapError::WrongSpace));
    assert_eq!(
        map(USER_SPACE.start, f, 0, table),
        Err(MapError::WrongSpace)
    );
    assert!(IDENTITY.contains(&0xB_8000));
    let image = kernel_image().start + KERNEL_VMA;
    for page in [
        0xB_8000,
        GUARD.start,
        image,
        RECURSIVE_SPACE.start,
        DIRECTORY,
    ] {
        assert_eq!(map(page, f, 0, table), Err(MapError::Reserved), "{page:#x}");
        assert_eq!(unmap(page), Err(MapError::Reserved), "{page:#x}");
    }
    assert_eq!(unmap(B), Err(MapError::NotMapped));
    assert_eq!(map(B, f, 0, || None), Ok(())); // the table exists: no Frame needed
    assert_eq!(map(A + 0x80_0000, f, 0, || None), Err(MapError::NoMemory));
    unmap(A).unwrap();
    unmap(B).unwrap();
    give_back(f);
}
