use core::fmt::Write as _;

use super::*;
use crate::testing::Buffer;

fn fixed(eip: Option<u32>) -> Context {
    Context {
        regs: Registers {
            edi: 0x77,
            esi: 0x66,
            ebp: 0x0010_5ff0,
            esp: 0x0010_5fc0,
            ebx: 0x22,
            edx: 0x44,
            ecx: 0x33,
            eax: 0xdead_beef,
        },
        eip,
        eflags: 0x202,
        cr0: 0x8000_0011,
        cr2: 0xc000_1000,
        cr3: 0x0012_3000,
    }
}

#[test_case]
fn a_context_shows_every_register_in_hex() {
    let mut out = Buffer::<256>::default();
    write!(out, "{}", fixed(Some(0x0010_1234))).unwrap();
    let expected = [
        "EAX=deadbeef EBX=00000022 ECX=00000033 EDX=00000044 ESI=00000066 EDI=00000077",
        "ESP=00105fc0 EBP=00105ff0 EIP=00101234 EFLAGS=00000202",
        "CR0=80000011 CR2=c0001000 CR3=00123000",
    ];
    assert!(out.as_str().lines().eq(expected), "{}", out.as_str());
    assert!(out.as_str().lines().all(|line| line.len() < 80));
}

#[test_case]
fn an_unknown_eip_shows_as_dashes() {
    let mut out = Buffer::<256>::default();
    write!(out, "{}", fixed(None)).unwrap();
    let line = out.as_str().lines().nth(1);
    assert_eq!(
        line,
        Some("ESP=00105fc0 EBP=00105ff0 EIP=-------- EFLAGS=00000202")
    );
}
