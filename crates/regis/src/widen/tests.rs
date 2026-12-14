use alloc::vec::Vec;

use super::{BAND_WIDTH, CONVERSION_BOTTOM_RIGHT, CONVERSION_TOP_LEFT, Refusal, Widened, compose, convert, prefix};
use crate::geometry::Point;
use crate::{SCREEN_HEIGHT, SCREEN_WIDTH, Screen, Terminal};

/// No bound on the result's length.
const UNBOUNDED: usize = usize::MAX;

fn widen(input: &[u8]) -> Result<Widened, Refusal> {
    convert(input, UNBOUNDED, &Terminal::new)
}

/// The displayed page of `bytes` fed as a terminal data stream.
fn drawn(bytes: &[u8]) -> Screen {
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let _ = terminal.feed(&mut screen, bytes);
    let _ = terminal.finish(&mut screen);
    screen
}

fn pixel(screen: &Screen, x: u32, y: u32) -> Option<u8> {
    screen.displayed().pixel(x, y)
}

/// Where `needle` first stands in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack.windows(needle.len()).filter(|window| *window == needle).count()
}

#[test]
fn the_conversion_names_the_new_screens_corners_in_the_old_pictures_coordinates() {
    // DEC-7792 item 1: S(A[-27,0][825,479]), and a resynchronisation.
    assert_eq!(prefix(), b"S(A[-27,0][825,479]);");
    assert_eq!(BAND_WIDTH, 30);
}

#[test]
fn the_default_screens_own_addressing_composes_to_the_conversion() {
    // DEC-7792 item 4: S(A[0,0][799,479]) names the old default screen.
    let composed = compose(Point::new(0, 0), Point::new(799, 479));
    assert_eq!(composed, Some((CONVERSION_TOP_LEFT, CONVERSION_BOTTOM_RIGHT)));
}

#[test]
fn other_addressing_lands_the_old_screens_corners_within_a_pixel() {
    // Two pixels a unit, then a reversed y axis.
    for (first, second) in [
        (Point::new(0, 0), Point::new(399, 239)),
        (Point::new(0, 479), Point::new(799, 0)),
        (Point::new(-400, -240), Point::new(400, 240)),
    ] {
        let (top_left, bottom_right) = compose(first, second).unwrap();
        let old = crate::addressing::Addressing::on_screen(first, second, super::VT340_LAST).unwrap();
        let conversion = crate::addressing::Addressing::new(CONVERSION_TOP_LEFT, CONVERSION_BOTTOM_RIGHT).unwrap();
        let new = crate::addressing::Addressing::new(top_left, bottom_right).unwrap();
        for corner in [first, second] {
            let wanted = conversion.to_pixel(old.to_pixel(corner));
            let landed = new.to_pixel(corner);
            assert!((wanted.x - landed.x).abs() <= 1 && (wanted.y - landed.y).abs() <= 1, "{corner:?}");
        }
    }
}

#[test]
fn addressing_too_coarse_to_place_within_a_pixel_is_refused() {
    // 240 pixels a unit: the left corner cannot move by a ninth of a unit.
    assert_eq!(compose(Point::new(0, 0), Point::new(3, 2)), None);
    assert_eq!(compose(Point::new(5, 5), Point::new(5, 9)), None, "spans nothing");
}

#[test]
fn a_picture_is_centred_and_its_bands_cleared_to_its_last_erase() {
    // A fill drawn to x 800 lit pixel 931 in the right band before the
    // clear (DEC-7792 item 3).
    let input = b"\x1bPpS(I3)S(E)W(I1)P[0,0]F(V[800,0][800,479][0,479][0,0])\x1b\\";
    let widened = widen(input).unwrap();
    assert!(widened.bytes.starts_with(b"\x1bPpS(A[-27,0][825,479]);S(I3)"));
    assert!(widened.bytes.ends_with(b"\x1b\\"));
    assert_eq!((widened.band_colour, widened.erased, widened.addressing_rewritten), (3, true, 0));
    let screen = drawn(&widened.bytes);
    assert_eq!(pixel(&screen, 30, 0), Some(1), "old column 0 on pixel 30");
    assert_eq!(pixel(&screen, 929, 539), Some(1), "old column 799 and row 479 on 929 and 539");
    for x in (0..BAND_WIDTH).chain(SCREEN_WIDTH - BAND_WIDTH..SCREEN_WIDTH) {
        for y in [0, SCREEN_HEIGHT / 2, SCREEN_HEIGHT - 1] {
            assert_eq!(pixel(&screen, x, y), Some(3), "band pixel ({x}, {y})");
        }
    }
    // Without the clear the overflow shows.
    let unclear = drawn(&widened.bytes[..find(&widened.bytes, b";S(A[0,0][959,539])").unwrap()]);
    assert_eq!(pixel(&unclear, 931, 10), Some(1));
}

#[test]
fn a_picture_that_never_erases_clears_its_bands_to_colour_0() {
    let widened = widen(b"\x1bPpW(I2)P[0,0]F(V[810,0][810,479][0,479][0,0])\x1b\\").unwrap();
    assert_eq!((widened.band_colour, widened.erased), (0, false));
    assert_eq!(pixel(&drawn(&widened.bytes), 935, 100), Some(0));
}

#[test]
fn the_pictures_own_addressing_is_rewritten_in_place() {
    let widened = widen(b"\x1bPpS(A[0,0][799,479])P[0,0]V[799,479]\x1b\\").unwrap();
    assert_eq!(widened.addressing_rewritten, 1);
    assert_eq!(count(&widened.bytes, b"S(A[-27,0][825,479])"), 2);
    assert_eq!(count(&widened.bytes, b"[799,479]V"), 0);
}

#[test]
fn bare_commands_take_the_conversion_at_their_start() {
    let widened = widen(b"P[0,0]V[799,479]").unwrap();
    assert!(widened.bytes.starts_with(b"S(A[-27,0][825,479]);P[0,0]"));
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let _ = terminal.feed_regis(&mut screen, &widened.bytes);
    assert_eq!(pixel(&screen, 30, 0), Some(7));
}

#[test]
fn what_the_conversion_cannot_reach_is_refused() {
    let cases: [(&[u8], Refusal); 9] = [
        (b"\x1bPpD(B1)V[1,1]D(E)\x1b\\", Refusal::NumberedDrawing { at: 3 }),
        (b"\x1bPpS[10,10]\x1b\\", Refusal::Scroll { at: 4 }),
        (b"\x1bPpS1\x1b\\", Refusal::Scroll { at: 4 }),
        (b"\x1bPp@:AS(A[0,0][9,9])@;@A\x1b\\", Refusal::Macrograph { at: 8 }),
        (b"\x1bPpS(A[-27,0][825,479])\x1b\\", Refusal::Converted { at: 6 }),
        (b"\x1bPpS(A[0,0][3,2])\x1b\\", Refusal::Addressing { at: 6 }),
        (b"\x1bPqabc\x1b\\", Refusal::NoRegis),
        (b"\x1bPpT'unclosed", Refusal::Unfinished),
        (b"\x1bPp@:Bunclosed", Refusal::Unfinished),
    ];
    for (input, refusal) in cases {
        assert_eq!(widen(input), Err(refusal), "{}", input.escape_ascii());
    }
}

#[test]
fn a_picture_the_renderer_stops_at_its_work_limit_is_refused() {
    // Each fill of the screen costs about half a million units and earns
    // 33 bytes' worth: the starting allowance pays for about a hundred.
    let mut input: Vec<u8> = b"\x1bPp".to_vec();
    for _ in 0..400 {
        input.extend_from_slice(b"F(V[0,0][799,0][799,479][0,479])");
    }
    input.extend_from_slice(b"\x1b\\");
    assert_eq!(widen(&input), Err(Refusal::WorkLimit));
}

#[test]
fn a_result_over_the_callers_bound_is_refused() {
    let input = b"\x1bPpP[0,0]V[799,479]\x1b\\";
    let length = widen(input).unwrap().bytes.len();
    assert!(convert(input, length, &Terminal::new).is_ok());
    assert_eq!(convert(input, length - 1, &Terminal::new), Err(Refusal::TooLarge { bytes: length }));
}

#[test]
fn a_converted_picture_is_not_converted_twice() {
    let once = widen(b"\x1bPpP[0,0]V[799,479]\x1b\\").unwrap();
    assert!(matches!(widen(&once.bytes), Err(Refusal::Converted { .. })));
}
