use super::*;

/// An info structure with `flags` and a map of `len` bytes at `addr`.
fn info(flags: u32, len: u32, addr: u32) -> [u8; INFO_SIZE as usize] {
    let mut info = [0; INFO_SIZE as usize];
    info[0..4].copy_from_slice(&flags.to_le_bytes());
    info[44..48].copy_from_slice(&len.to_le_bytes());
    info[48..52].copy_from_slice(&addr.to_le_bytes());
    info
}

/// Appends an entry of `size` (its own field excluded) to `buf` at `at`; returns the next offset.
fn entry(buf: &mut [u8], at: usize, size: u32, start: u64, len: u64, kind: u32) -> usize {
    buf[at..at + 4].copy_from_slice(&size.to_le_bytes());
    buf[at + 4..at + 12].copy_from_slice(&start.to_le_bytes());
    buf[at + 12..at + 20].copy_from_slice(&len.to_le_bytes());
    buf[at + 20..at + 24].copy_from_slice(&kind.to_le_bytes());
    at + 4 + size as usize
}

const ALL: u32 = FLAG_MEM | FLAG_MMAP;

fn parse_fake(info: &[u8], buffer: &[u8]) -> Result<MemoryMap, &'static str> {
    parse(0x9500, info, |at, len| {
        Some(walk(buffer.get(..len as usize)?, at..at + len))
    })
}

#[test_case]
fn a_map_without_its_flags_or_with_a_bad_buffer_is_refused() {
    let buffer = [0; 24];
    assert_eq!(
        parse_fake(&info(FLAG_MEM, 0, 0x9000), &buffer).err(),
        Some(NO_MAP)
    );
    assert_eq!(
        parse_fake(&info(FLAG_MMAP, 0, 0x9000), &buffer).err(),
        Some(NO_MAP)
    );
    // Not readable: past the fake buffer here; live, outside conventional memory, which
    // keeps it off the Kernel image (see `with_identity`'s tests).
    assert_eq!(
        parse_fake(&info(ALL, 48, 0x9000), &buffer).err(),
        Some(BAD_BUFFER)
    );
    assert!(parse_fake(&info(ALL, 0, 0x9000), &buffer).is_ok());
}

#[test_case]
fn an_entry_with_a_bad_size_refuses_the_map() {
    let mut buffer = [0; 48];
    for size in [0, ENTRY_MIN - 1, 45] {
        entry(&mut buffer, 0, size, 0, 0x1000, AVAILABLE);
        assert_eq!(
            parse_fake(&info(ALL, 48, 0x9000), &buffer).err(),
            Some(BAD_ENTRY)
        );
    }
    // A buffer ending inside an entry's `size` field.
    let next = entry(&mut buffer, 0, ENTRY_MIN, 0, 0x1000, AVAILABLE);
    assert_eq!(
        parse_fake(&info(ALL, next as u32 + 2, 0x9000), &buffer).err(),
        Some(BAD_ENTRY)
    );
}

#[test_case]
fn the_walk_keeps_every_region_below_4_gib() {
    let mut buffer = [0; 172];
    let mut at = entry(&mut buffer, 0, ENTRY_MIN, 0, 0x9_FC00, AVAILABLE);
    // A larger entry (24 bytes, like some BIOSes give): the walk follows its size.
    at = entry(&mut buffer, at, 24, 0x9_FC00, 0x400, 2);
    at = entry(&mut buffer, at, ENTRY_MIN, 0x10_0000, 0x7EE_0000, AVAILABLE);
    at = entry(&mut buffer, at, ENTRY_MIN, 0x10_0800, 0x1000, 2); // overlaps, kept as is
    at = entry(&mut buffer, at, ENTRY_MIN, 0xFFFF_F000, 0x2000, AVAILABLE); // clipped
    at = entry(&mut buffer, at, ENTRY_MIN, 0x1_0000_0000, 0x1000, AVAILABLE); // dropped
    at = entry(&mut buffer, at, ENTRY_MIN, 0x20_0000, 0, AVAILABLE); // empty, dropped
    let map = parse_fake(&info(ALL, at as u32, 0x9000), &buffer).unwrap();
    let region = |start, end, kind| Region { start, end, kind };
    assert_eq!(
        map.regions(),
        [
            region(0, 0x9_FC00, AVAILABLE),
            region(0x9_FC00, 0xA_0000, 2),
            region(0x10_0000, 0x7FE_0000, AVAILABLE),
            region(0x10_0800, 0x10_1800, 2),
            region(0xFFFF_F000, LIMIT, AVAILABLE),
        ]
    );
    assert!(!map.regions()[1].usable());
    assert_eq!(
        (map.info, map.buffer),
        (0x9500..0x9500 + INFO_SIZE, 0x9000..0x9000 + at as u32)
    );
}

#[test_case]
fn the_loaders_map_is_read() {
    let map = crate::memory::map();
    assert!(
        map.regions()
            .iter()
            .any(|r| r.usable() && r.start == 0x10_0000)
    );
    assert!(map.buffer.end <= crate::arch::x86::CONVENTIONAL_END);
}

#[test_case]
fn a_huge_entry_size_is_refused_not_overflowed() {
    let mut buffer = [0; 24];
    entry(&mut buffer, 0, ENTRY_MIN, 0, 0x1000, AVAILABLE);
    buffer[0..4].copy_from_slice(&0xFFFF_FFFCu32.to_le_bytes());
    assert_eq!(
        parse_fake(&info(ALL, 24, 0x9000), &buffer).err(),
        Some(BAD_ENTRY)
    );
}

#[test_case]
fn a_reserved_region_past_the_kept_ones_refuses_the_map() {
    const ENTRY: usize = 24;
    let mut buffer = [0; (MAX_REGIONS + 1) * ENTRY];
    let fill = |buffer: &mut [u8], last_kind| {
        for i in 0..=MAX_REGIONS {
            let kind = if i == MAX_REGIONS {
                last_kind
            } else {
                AVAILABLE
            };
            entry(
                buffer,
                i * ENTRY,
                ENTRY_MIN,
                i as u64 * 0x1000,
                0x1000,
                kind,
            );
        }
    };
    let len = buffer.len() as u32;
    // An extra usable region is dropped: its memory just stays unused.
    fill(&mut buffer, AVAILABLE);
    let map = parse_fake(&info(ALL, len, 0x9000), &buffer).unwrap();
    assert_eq!(map.regions().len(), MAX_REGIONS);
    // An extra reserved one can't be: it may cover a kept usable region.
    fill(&mut buffer, 2);
    assert_eq!(
        parse_fake(&info(ALL, len, 0x9000), &buffer).err(),
        Some(TOO_MANY)
    );
}

#[test_case]
fn an_info_structure_outside_conventional_memory_is_refused() {
    let image = crate::arch::x86::kernel_image();
    for at in [0, 0xA_0000, image.start, u32::MAX - 4] {
        assert!(read(at).is_err(), "{at:#x}");
    }
}
