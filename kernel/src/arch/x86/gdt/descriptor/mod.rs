/// Largest limit (20 bits); with [`GRANULARITY_32`] it counts 4 KiB pages, so 4 GiB.
pub(super) const FLAT_LIMIT: u32 = 0xF_FFFF;

/// Access byte bits: P(7) DPL(6-5) S(4) then the type: E(3) DC(2) RW(1) A(0).
/// A (accessed) is left 0: the CPU sets it when a segment register loads the descriptor.
/// 1001_1010: present, ring 0, code/data segment, executable, non-conforming, readable.
pub(super) const KERNEL_CODE_ACCESS: u8 = 0x9A;
/// 1001_0010: present, ring 0, code/data segment, data, writable, grows up.
pub(super) const KERNEL_DATA_ACCESS: u8 = 0x92;
/// 1111_1010: present, ring 3, code/data segment, executable, non-conforming, readable.
pub(super) const USER_CODE_ACCESS: u8 = 0xFA;
/// 1111_0010: present, ring 3, code/data segment, data, writable, grows up.
pub(super) const USER_DATA_ACCESS: u8 = 0xF2;

/// Flag bits: G(3) D/B(2) L(1) AVL(0).
/// 1100: limit in 4 KiB pages, 32-bit segment, not 64-bit code, AVL unused.
pub(super) const GRANULARITY_32: u8 = 0xC;

/// One 8-byte GDT entry, with base, limit, access byte and flags packed the way the CPU reads them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Descriptor(pub(super) u64);

impl Descriptor {
    /// The all-zero entry the CPU requires at index 0 of a GDT.
    pub(super) const NULL: Self = Self(0);

    /// Packs a 32-bit base, a 20-bit limit, the access byte and the 4 flag bits.
    pub(super) const fn new(base: u32, limit: u32, access: u8, flags: u8) -> Self {
        let base = base as u64;
        let limit = limit as u64;
        Self(
            (limit & 0xFFFF)
                | (base & 0xFF_FFFF) << 16
                | (access as u64) << 40
                | (limit >> 16 & 0xF) << 48
                | (flags as u64 & 0xF) << 52
                | (base >> 24) << 56,
        )
    }

    /// The 32-bit base address, reassembled from the descriptor's scattered fields.
    pub fn base(self) -> u32 {
        (self.0 >> 16 & 0xFF_FFFF | (self.0 >> 56) << 24) as u32
    }

    /// The raw 20-bit limit, in bytes or 4 KiB pages depending on the G flag.
    pub fn limit(self) -> u32 {
        (self.0 & 0xFFFF | (self.0 >> 48 & 0xF) << 16) as u32
    }

    /// The access byte (bits 40-47): P, DPL, S and the type bits, as in `KERNEL_CODE_ACCESS`.
    pub fn access(self) -> u8 {
        (self.0 >> 40) as u8
    }

    /// The 4 flag bits (bits 52-55) G, D/B, L and AVL, in the low nibble.
    pub fn flags(self) -> u8 {
        (self.0 >> 52 & 0xF) as u8
    }

    /// The P bit: an absent descriptor faults when a segment register loads it.
    pub fn present(self) -> bool {
        self.access() & 1 << 7 != 0
    }

    /// The descriptor privilege level, 0 (Kernel) to 3 (user), from the access byte.
    pub fn dpl(self) -> u8 {
        self.access() >> 5 & 0b11
    }
}

#[cfg(test)]
mod tests;
