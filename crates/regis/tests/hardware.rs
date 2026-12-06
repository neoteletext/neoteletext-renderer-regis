//! The renderer against a real VT340.
//!
//! The references are screen captures from VT340 hardware (hackerb9's
//! vt340test collection, CC0), reduced to one bit a pixel: lit or dark.
//! A test compares which pixels the renderer lights.

mod common;

/// The width of the references: the VT340's own screen. The renderer's
/// screen is wider (960 by 540, DEC-7789); at default addressing its top-left
/// 800 by 480 is the VT340's screen, and that is what is compared (DEC-7792
/// item 13).
const WIDTH: usize = regis::VT340_SCREEN_WIDTH as usize;

/// The lit-or-dark picture in a binary PBM file: `P4`, the size, then rows
/// of bits, the left pixel in the high bit.
fn reference(name: &str) -> Vec<bool> {
    let bytes = common::read(name);
    let header_end = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n').nth(1).unwrap().0 + 1;
    bytes[header_end..].iter().flat_map(|byte| (0..8).rev().map(move |bit| (byte >> bit) & 1 == 1)).collect()
}

/// The VT340's default addressing as the test pictures name it.
const VT340_DEFAULT_ADDRESSING: &[u8] = b"A[0,0][799,479]";
/// The renderer's default addressing (DEC-7789 item 3).
const DEFAULT_ADDRESSING: &[u8] = b"A[0,0][959,539]";

/// `stream` with each naming of the VT340's default addressing,
/// `A[0,0][799,479]`, renamed to the renderer's, so that the picture is
/// drawn at default addressing, one pixel a unit, as the VT340 drew it
/// (DEC-7792 item 13); on the 960 by 540 screen the VT340's corners would
/// scale the picture up.
fn at_default_addressing(stream: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(stream.len());
    let mut rest = stream;
    while !rest.is_empty() {
        if rest.starts_with(VT340_DEFAULT_ADDRESSING) {
            out.extend_from_slice(DEFAULT_ADDRESSING);
            rest = &rest[VT340_DEFAULT_ADDRESSING.len()..];
        } else {
            out.push(rest[0]);
            rest = &rest[1..];
        }
    }
    out
}

/// How many pixels differ between the capture and the renderer's picture
/// of the same commands, over the rows the capture covers, in the top-left
/// [`WIDTH`] columns of the renderer's screen.
fn differences(reference_name: &str, input: &str) -> usize {
    let expected = reference(reference_name);
    let drawn = common::draw_stream(&at_default_addressing(&common::read(input)));
    assert_eq!(expected.len() % WIDTH, 0);
    let rows = expected.len() / WIDTH;
    assert!(rows <= regis::VT340_SCREEN_HEIGHT as usize);
    let page = drawn.screen.displayed();
    let lit = (0..rows)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .map(|(x, y)| page.pixel(u32::try_from(x).unwrap(), u32::try_from(y).unwrap()).is_some_and(|pixel| pixel != 0));
    expected.iter().zip(lit).filter(|(want, have)| **want != *have).count()
}

#[test]
fn the_checkerboard_of_filled_squares_matches_the_vt340_exactly() {
    assert_eq!(differences("vt340-checkerboard.pbm", "registest-checkerboard.regis"), 0);
}

#[test]
fn the_signal_flag_of_filled_polygons_matches_the_vt340_exactly() {
    // The flag's polygons are built from position moves and `V[]` dots;
    // the capture's lower rows hold shell text and are left out.
    assert_eq!(differences("vt340-interco.pbm", "interco.regis"), 0);
}

#[test]
fn the_grid_of_dashed_lines_and_text_matches_the_vt340_exactly() {
    // The labels are drawn with the VT340's own character shapes, upright
    // and turned, and one is placed by a half-cell move.
    assert_eq!(differences("vt340-grid.pbm", "registest-grid.regis"), 0);
}

#[test]
fn the_shaded_circles_differ_only_along_their_edges() {
    // The VT340 rounds its circles slightly differently.
    const KNOWN_EDGE_DIFFERENCES: usize = 272;
    assert_eq!(differences("vt340-raf.pbm", "registest-raf.regis"), KNOWN_EDGE_DIFFERENCES);
}
