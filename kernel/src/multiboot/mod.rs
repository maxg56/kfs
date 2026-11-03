//! The Multiboot information the loader hands to `kmain`: its Memory map, checked, then
//! copied into a fixed-size [`MemoryMap`] so nothing reads the loader's structures later.

use core::ops::Range;

use crate::arch::x86;

/// Info flags: `mem_lower`/`mem_upper` are valid (bit 0), `mmap_length`/`mmap_addr` (bit 6).
const FLAG_MEM: u32 = 1 << 0;
const FLAG_MMAP: u32 = 1 << 6;
/// Bytes of the info structure read here, through `mmap_addr` (offset 48).
const INFO_SIZE: u32 = 52;
/// Smallest entry after its `size` field: base (8 bytes), length (8) and type (4).
const ENTRY_MIN: u32 = 20;
/// Entry type of usable RAM; every other type is reserved.
const AVAILABLE: u32 = 1;
/// 4 GiB: a 32-bit Kernel ignores memory from there.
const LIMIT: u64 = 1 << 32;
/// Regions kept; a later usable one is dropped (its memory stays unused).
pub const MAX_REGIONS: usize = 32;

const NO_MAP: &str = "kfs: the loader gave no memory map";
const BAD_BUFFER: &str =
    "kfs: the memory map buffer is outside the identity mapping or on the Kernel";
const BAD_ENTRY: &str = "kfs: the memory map has an invalid entry";
const TOO_MANY: &str = "kfs: the memory map has too many entries";

/// One entry of the Memory map, clipped to 4 GiB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// First byte of the region, as a physical address.
    pub start: u64,
    /// One past the last byte of the region, so `end - start` is its length.
    pub end: u64,
    /// The loader's type code for the region: 1 is usable RAM, anything else is not.
    pub kind: u32,
}

impl Region {
    /// Whether the region is RAM the Kernel may use (type 1).
    pub fn usable(&self) -> bool {
        self.kind == AVAILABLE
    }
}

/// The checked copy of the loader's Memory map, and where its structures were.
#[derive(Clone)]
pub struct MemoryMap {
    regions: [Region; MAX_REGIONS],
    len: usize,
    /// The physical bytes of the loader's info structure, kept out of the allocator.
    pub info: Range<u32>,
    /// The physical bytes of the loader's memory map buffer, kept out of the allocator.
    pub buffer: Range<u32>,
}

impl MemoryMap {
    /// A map with no regions and empty `info` and `buffer` ranges, for a static in .bss.
    pub const EMPTY: Self = Self {
        regions: [Region {
            start: 0,
            end: 0,
            kind: 0,
        }; MAX_REGIONS],
        len: 0,
        info: 0..0,
        buffer: 0..0,
    };

    /// A map holding `regions` and nothing else, for tests.
    #[cfg(test)]
    pub fn of(regions: &[Region]) -> Self {
        let mut map = Self::EMPTY;
        map.regions[..regions.len()].copy_from_slice(regions);
        map.len = regions.len();
        map
    }

    /// The regions the loader reported, in its order.
    pub fn regions(&self) -> &[Region] {
        &self.regions[..self.len]
    }
}

/// Reads and checks the Memory map of the info structure at the physical address `info`.
///
/// # Errors
///
/// A message if the info structure is outside conventional memory, if the loader gave no
/// memory map, if the map buffer is outside the identity mapping or on the Kernel, if an
/// entry is invalid, or if a reserved region comes past [`MAX_REGIONS`].
pub fn read(info: u32) -> Result<MemoryMap, &'static str> {
    x86::with_identity(info, INFO_SIZE, |bytes| {
        parse(info, bytes, |at, len| {
            x86::with_identity(at, len, |buffer| walk(buffer, at..at + len))
        })
    })
    .ok_or("kfs: the Multiboot info is outside conventional memory")?
}

/// Checks the info structure `info` (at `at`) and hands the buffer's bounds to `buffer`,
/// which walks it if it is readable: [`walk`] on the live memory, a slice in tests.
fn parse(
    at: u32,
    info: &[u8],
    buffer: impl FnOnce(u32, u32) -> Option<Result<MemoryMap, &'static str>>,
) -> Result<MemoryMap, &'static str> {
    let flags = word(info, 0);
    if flags & FLAG_MEM == 0 || flags & FLAG_MMAP == 0 {
        return Err(NO_MAP);
    }
    let (len, addr) = (word(info, 44), word(info, 48));
    let mut map = buffer(addr, len).ok_or(BAD_BUFFER)??;
    map.info = at..at + INFO_SIZE;
    Ok(map)
}

/// Copies the entries of the map buffer `bytes` (at `at`); an entry whose `size` is too
/// small or runs past the buffer refuses the whole map, and so does a reserved region
/// past [`MAX_REGIONS`] (it could cover a usable one).
fn walk(mut bytes: &[u8], at: Range<u32>) -> Result<MemoryMap, &'static str> {
    let mut map = MemoryMap {
        buffer: at,
        ..MemoryMap::EMPTY
    };
    while !bytes.is_empty() {
        let size = bytes.get(..4).ok_or(BAD_ENTRY).map(|_| word(bytes, 0))?;
        let entry = bytes[4..]
            .get(..size as usize)
            .filter(|_| size >= ENTRY_MIN)
            .ok_or(BAD_ENTRY)?;
        let start = u64::from(word(entry, 0)) | u64::from(word(entry, 4)) << 32;
        let length = u64::from(word(entry, 8)) | u64::from(word(entry, 12)) << 32;
        let region = Region {
            start,
            end: start.saturating_add(length).min(LIMIT),
            kind: word(entry, 16),
        };
        if region.start < region.end {
            match map.regions.get_mut(map.len) {
                Some(slot) => (*slot, map.len) = (region, map.len + 1),
                None if !region.usable() => return Err(TOO_MANY),
                None => {}
            }
        }
        bytes = &bytes[4 + entry.len()..];
    }
    Ok(map)
}

/// The little-endian `u32` at `offset`; callers have checked the bytes are there.
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[cfg(test)]
mod tests;
