use super::*;

#[test_case]
fn a_color_code_packs_background_high_and_foreground_low() {
    assert_eq!(ColorCode::new(Color::Yellow, Color::Blue).0, 0x1E);
    assert_eq!(ColorCode::new(Color::Black, Color::White).0, 0xF0);
    assert_eq!(ColorCode::DEFAULT.0, 0x07);
}

#[test_case]
fn a_color_is_found_by_its_index_or_its_name() {
    for index in 0..16 {
        let color = Color::from_index(index).unwrap();
        assert_eq!(color as u32, index);
        assert_eq!(
            Color::from_name(Color::NAMES[index as usize].1),
            Some(color)
        );
    }
    assert_eq!(Color::from_index(16), None);
    assert!(Color::all().map(|color| color as u32).eq(0..16));
    assert_eq!(Color::from_name("light-grey"), Some(Color::LightGrey));
    assert_eq!(Color::from_name("yellow"), Some(Color::Yellow));
    for name in ["", "LightGrey", "Yellow", "light grey", "grey"] {
        assert_eq!(Color::from_name(name), None, "{name}");
    }
}

#[test_case]
fn a_cell_round_trips_through_its_vga_encoding() {
    let cell = Cell {
        byte: b'A',
        color: ColorCode::new(Color::Red, Color::LightCyan),
    };
    assert_eq!(cell.encode(), 0xB441);
    assert_eq!(Cell::decode(cell.encode()), cell);
}
