use super::*;

/// Encodes `symbols` (ascending) as tools/symbols.py does, into `buf`.
pub(crate) fn encode<'a>(symbols: &[(u32, &str)], buf: &'a mut [u8; 512]) -> Table<'a> {
    let mut len = 0;
    let mut put = |bytes: &[u8]| {
        buf[len..len + bytes.len()].copy_from_slice(bytes);
        len += bytes.len();
    };
    put(&(symbols.len() as u32).to_le_bytes());
    for (addr, _) in symbols {
        put(&addr.to_le_bytes());
    }
    let mut end = 0;
    put(&0u32.to_le_bytes());
    for (_, name) in symbols {
        end += name.len() as u32;
        put(&end.to_le_bytes());
    }
    for (_, name) in symbols {
        put(name.as_bytes());
    }
    Table::new(&buf[..len])
}

const SYMBOLS: [(u32, &str); 3] = [(0x1000, "first"), (0x1040, "second"), (0x1100, "")];

#[test_case]
fn an_exact_address_finds_its_symbol() {
    let mut buf = [0; 512];
    let table = encode(&SYMBOLS, &mut buf);
    assert_eq!(table.lookup(0x1000), Some(("first", 0)));
    assert_eq!(table.lookup(0x1040), Some(("second", 0)));
}

#[test_case]
fn an_address_inside_a_function_gets_an_offset() {
    let mut buf = [0; 512];
    let table = encode(&SYMBOLS, &mut buf);
    assert_eq!(table.lookup(0x103f), Some(("first", 0x3f)));
    assert_eq!(table.lookup(0x10ff), Some(("second", 0xbf)));
}

#[test_case]
fn an_address_outside_the_functions_finds_nothing() {
    let mut buf = [0; 512];
    let table = encode(&SYMBOLS, &mut buf);
    // Before the first symbol, and from the end of .text on.
    for addr in [0, 0xfff, 0x1100, 0xffff_ffff] {
        assert_eq!(table.lookup(addr), None, "{addr:#x}");
    }
}

#[test_case]
fn an_empty_or_truncated_table_finds_nothing() {
    let mut buf = [0; 512];
    let bytes = encode(&SYMBOLS, &mut buf).0;
    for len in [0, 3, 8, 20] {
        assert_eq!(Table::new(&bytes[..len]).lookup(0x1000), None, "{len}");
    }
}

#[test_case]
fn the_search_picks_the_right_symbol_among_many() {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let mut symbols = [(0x2080, ""); 9];
    for (i, (slot, name)) in symbols.iter_mut().zip(names).enumerate() {
        *slot = (0x2000 + 0x10 * i as u32, name);
    }
    let mut buf = [0; 512];
    let table = encode(&symbols, &mut buf);
    for (i, name) in names.iter().enumerate() {
        let addr = 0x2000 + 0x10 * i as u32;
        assert_eq!(table.lookup(addr + 5), Some((*name, 5)));
    }
}

#[test_case]
fn a_huge_count_finds_nothing_instead_of_overflowing() {
    for count in [u32::MAX, 0x4000_0000, 0x2000_0000] {
        let mut bytes = [0; 16];
        bytes[..4].copy_from_slice(&count.to_le_bytes());
        assert_eq!(Table::new(&bytes).lookup(0x1000), None, "{count:#x}");
    }
}
