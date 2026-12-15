use super::Layout;

/// Scancodes below this index have an entry; 0x56 is the 102nd key, next to Left Shift.
const LEN: usize = 0x57;

/// A key's row: the scancode, then its character plain, with Shift and with AltGr
/// (`'\0'` for none).
type Row = (u8, char, char, char);

/// Widens a US byte table, `0` standing for no character.
const fn widen<const N: usize>(bytes: &[u8; N]) -> [char; N] {
    let mut chars = ['\0'; N];
    let mut i = 0;
    while i < N {
        chars[i] = bytes[i] as char;
        i += 1;
    }
    chars
}

/// One column (0 plain, 1 Shift, 2 AltGr) of `rows`, as a table indexed by scancode.
const fn column(rows: &[Row], which: usize) -> [char; LEN] {
    let mut table = ['\0'; LEN];
    let mut i = 0;
    while i < rows.len() {
        let (scancode, plain, shifted, altgr) = rows[i];
        table[scancode as usize] = [plain, shifted, altgr][which];
        i += 1;
    }
    table
}

const US_PLAIN: [char; 0x3A] =
    widen(b"\0\x001234567890-=\0\0qwertyuiop[]\0\0asdfghjkl;'`\0\\zxcvbnm,./\0\0\0 ");
const US_SHIFTED: [char; 0x3A] =
    widen(b"\0\0!@#$%^&*()_+\0\0QWERTYUIOP{}\0\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0\0\0 ");

/// The US QWERTY layout, for scancode set 1. No key has an AltGr character.
pub const US_QWERTY: Layout = Layout {
    name: "us",
    plain: &US_PLAIN,
    shifted: &US_SHIFTED,
    altgr: &[],
};

/// The standard French PC (102-key) keys, by scancode: plain, Shift, AltGr. The digit row
/// needs Shift for digits. `^` and `¨` are dead keys on a real keyboard; here they type
/// themselves.
const FR_ROWS: &[Row] = &[
    (0x02, '&', '1', '\0'),
    (0x03, 'é', '2', '~'),
    (0x04, '"', '3', '#'),
    (0x05, '\'', '4', '{'),
    (0x06, '(', '5', '['),
    (0x07, '-', '6', '|'),
    (0x08, 'è', '7', '`'),
    (0x09, '_', '8', '\\'),
    (0x0A, 'ç', '9', '^'),
    (0x0B, 'à', '0', '@'),
    (0x0C, ')', '°', ']'),
    (0x0D, '=', '+', '}'),
    (0x10, 'a', 'A', '\0'),
    (0x11, 'z', 'Z', '\0'),
    (0x12, 'e', 'E', '€'),
    (0x13, 'r', 'R', '\0'),
    (0x14, 't', 'T', '\0'),
    (0x15, 'y', 'Y', '\0'),
    (0x16, 'u', 'U', '\0'),
    (0x17, 'i', 'I', '\0'),
    (0x18, 'o', 'O', '\0'),
    (0x19, 'p', 'P', '\0'),
    (0x1A, '^', '¨', '\0'),
    (0x1B, '$', '£', '¤'),
    (0x1E, 'q', 'Q', '\0'),
    (0x1F, 's', 'S', '\0'),
    (0x20, 'd', 'D', '\0'),
    (0x21, 'f', 'F', '\0'),
    (0x22, 'g', 'G', '\0'),
    (0x23, 'h', 'H', '\0'),
    (0x24, 'j', 'J', '\0'),
    (0x25, 'k', 'K', '\0'),
    (0x26, 'l', 'L', '\0'),
    (0x27, 'm', 'M', '\0'),
    (0x28, 'ù', '%', '\0'),
    (0x29, '²', '\0', '\0'),
    (0x2B, '*', 'µ', '\0'),
    (0x2C, 'w', 'W', '\0'),
    (0x2D, 'x', 'X', '\0'),
    (0x2E, 'c', 'C', '\0'),
    (0x2F, 'v', 'V', '\0'),
    (0x30, 'b', 'B', '\0'),
    (0x31, 'n', 'N', '\0'),
    (0x32, ',', '?', '\0'),
    (0x33, ';', '.', '\0'),
    (0x34, ':', '/', '\0'),
    (0x35, '!', '§', '\0'),
    (0x39, ' ', ' ', ' '),
    (0x56, '<', '>', '\0'),
];
const FR_PLAIN: [char; LEN] = column(FR_ROWS, 0);
const FR_SHIFTED: [char; LEN] = column(FR_ROWS, 1);
const FR_ALTGR: [char; LEN] = column(FR_ROWS, 2);

/// The French AZERTY layout, for scancode set 1.
pub const FR_AZERTY: Layout = Layout {
    name: "fr",
    plain: &FR_PLAIN,
    shifted: &FR_SHIFTED,
    altgr: &FR_ALTGR,
};
