use super::*;

#[test_case]
fn the_banner_shows_every_colour_as_a_background() {
    use crate::drivers::vga::Cell;
    show();
    let palette = crate::terminal::last_printed_line();
    for (i, color) in PALETTE.into_iter().enumerate() {
        let cell = palette[i * SWATCH.len()];
        assert_eq!(
            cell,
            Cell {
                byte: b' ',
                color: ColorCode::new(Color::Black, color)
            }
        );
    }
    // Past the swatches, the line is blank in the default colours.
    assert_eq!(palette[PALETTE.len() * SWATCH.len()], Cell::BLANK);
}
