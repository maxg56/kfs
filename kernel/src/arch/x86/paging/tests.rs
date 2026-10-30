use super::*;
use crate::arch::x86::cr3;

static READ_ONLY: [u8; 4] = [1, 2, 3, 4];
static WRITABLE_STATIC: AtomicU32 = AtomicU32::new(1);

fn flags_of(addr: usize) -> u32 {
    lookup(addr as u32).expect("not mapped").flags()
}

#[test_case]
fn cr3_holds_the_kernels_directory_which_maps_itself() {
    let directory = directory().unwrap();
    assert_eq!(cr3(), directory);
    // The CPU sets Accessed (and Dirty, once a table is written through it) on the entry.
    let entry = directory_entry(DIRECTORY).unwrap();
    assert_eq!(
        Entry(entry.0 & !(ACCESSED | DIRTY)),
        Entry::new(directory, WRITABLE)
    );
    assert_eq!(lookup(DIRECTORY).unwrap().addr(), directory);
    assert!(init().is_err(), "a second init must be refused");
    assert_eq!(cr3(), directory);
    assert_eq!(split(0xC03F_F123), (768, 1023, 0x123));
}

#[test_case]
fn the_image_is_read_only_up_to_data_and_nothing_is_user() {
    assert_eq!(flags_of(crate::kmain as *const () as usize) & WRITABLE, 0);
    assert_eq!(flags_of(READ_ONLY.as_ptr() as usize) & WRITABLE, 0);
    assert_ne!(flags_of(WRITABLE_STATIC.as_ptr() as usize) & WRITABLE, 0);
    assert_ne!(flags_of(crate::arch::x86::esp()) & WRITABLE, 0);
    let image = kernel_image();
    assert_eq!(
        lookup(image.start + KERNEL_VMA).unwrap().addr(),
        image.start
    );
    for page in (0..(RECURSIVE as u32) << 22).step_by(4096) {
        if let Some(entry) = lookup(page) {
            assert_eq!(entry.flags() & USER, 0, "{page:#x}");
        }
    }
}

#[test_case]
fn only_the_first_mib_stays_identity_mapped() {
    for addr in [0x800, 0xB_8000, 0xF_F000] {
        assert_eq!(lookup(addr).unwrap().addr(), addr & !0xFFF, "{addr:#x}");
    }
    // Physical 0, which the Boot stub also mapped at KERNEL_VMA, is gone there.
    for addr in [0x10_0000, 0x20_0000, 0x3F_F000, KERNEL_VMA] {
        assert_eq!(lookup(addr), None, "{addr:#x}");
    }
}
