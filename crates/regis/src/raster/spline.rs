//! Interpolated curves.
//!
//! The manual does not give the terminal's equation, only its properties
//! (chapter 6, "How ReGIS Interpolates Curves"): the curve passes through
//! every point, is the same drawn from either end, and its slope at a point
//! is parallel to the line through the points either side. Those are the
//! properties of the Catmull-Rom spline, which is used here, four points at
//! a time as the manual describes.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "pixel coordinates are within 65535 of the origin, so a span reaches at most 131,070 pixels and has at \
              most 21,845 pieces; the cubic's terms, each below 12 × 65,535 × 21,845³ (about 9 × 10^18), and their \
              sum fit i128"
)]

use crate::convert::narrow;
use crate::geometry::Point;

/// Pixels of chord length to each straight piece: a piece is a straight
/// line, and at six pixels the eye reads the run of them as a curve.
/// Outside REQ-7743: how a curve is drawn, which limits nothing; its cost
/// is paid ([`CURVE_PIECE_COST`](crate::limits::CURVE_PIECE_COST)).
const PIXELS_PER_PIECE: i32 = 6;
/// The fewest pieces a span is drawn in, however short, so that a short
/// span still bends. Outside REQ-7743, as [`PIXELS_PER_PIECE`].
const MIN_PIECES: i32 = 4;

/// The most pieces a span may have for [`coordinate`] to work in 64 bits.
/// With coordinates within 2^17 of the origin (see the module's note) and
/// at most 2^10 pieces, the largest term, the square's (a coefficient
/// below 12 × 2^17 times step² × pieces, at most 2^30), stays below 2^51,
/// and the sum of the four below 2^53: far inside `i64`. A span of more
/// pieces is over 6,000 pixels long and takes the 128-bit form.
const MOST_PIECES_IN_64_BITS: i64 = 1 << 10;
/// The coordinates the 64-bit form takes, as the bound above assumes.
const MOST_COORDINATE_IN_64_BITS: i32 = 1 << 17;

/// One coordinate of the spline through `b` and `c` (with neighbours `a`
/// and `d`) at parameter `step / pieces`. The same number in 64 bits
/// where it fits as in 128 bits elsewhere: 128-bit division is a call to
/// the compiler's routine, several times dearer than the rest of a piece,
/// and a curve's work units (`CURVE_PIECE_COST`) assume a piece is cheap.
fn coordinate(a: i32, b: i32, c: i32, d: i32, step: i64, pieces: i64) -> i32 {
    let small = |value: i32| (-MOST_COORDINATE_IN_64_BITS..=MOST_COORDINATE_IN_64_BITS).contains(&value);
    if (1..=MOST_PIECES_IN_64_BITS).contains(&pieces)
        && (0..=pieces).contains(&step)
        && [a, b, c, d].into_iter().all(small)
    {
        let (a, b, c, d) = (i64::from(a), i64::from(b), i64::from(c), i64::from(d));
        let linear = (c - a) * step * pieces * pieces;
        let square = (2 * a - 5 * b + 4 * c - d) * step * step * pieces;
        let cube = (3 * b - a - 3 * c + d) * step * step * step;
        let doubled = 2 * b * pieces * pieces * pieces + linear + square + cube;
        let denominator = 2 * pieces * pieces * pieces;
        let half = denominator / 2;
        let rounded = if doubled >= 0 { (doubled + half) / denominator } else { -((-doubled + half) / denominator) };
        return narrow(rounded);
    }
    wide_coordinate(a, b, c, d, step, pieces)
}

/// [`coordinate`] in 128 bits, for spans of any length.
fn wide_coordinate(a: i32, b: i32, c: i32, d: i32, step: i64, pieces: i64) -> i32 {
    let (a, b, c, d) = (i128::from(a), i128::from(b), i128::from(c), i128::from(d));
    let (step, pieces) = (i128::from(step), i128::from(pieces));
    // 2·q(t) = 2b + (c − a)t + (2a − 5b + 4c − d)t² + (3b − a − 3c + d)t³
    let linear = (c - a) * step * pieces * pieces;
    let square = (2 * a - 5 * b + 4 * c - d) * step * step * pieces;
    let cube = (3 * b - a - 3 * c + d) * step * step * step;
    let doubled = 2 * b * pieces * pieces * pieces + linear + square + cube;
    let denominator = 2 * pieces * pieces * pieces;
    let half = denominator / 2;
    let rounded = if doubled >= 0 { (doubled + half) / denominator } else { -((-doubled + half) / denominator) };
    narrow(i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX }))
}

/// The straight pieces the span from `window[1]` to `window[2]` is drawn
/// in: one for each [`PIXELS_PER_PIECE`] of its reach, and no fewer than
/// [`MIN_PIECES`]. Its length alone sets them; what they cost is paid
/// from the work allowance before they are drawn
/// ([`CURVE_PIECE_COST`](crate::limits::CURVE_PIECE_COST)).
pub(crate) fn span_pieces(window: [Point; 4]) -> i64 {
    let [_, b, c, _] = window;
    let reach = (c.x - b.x).abs().max((c.y - b.y).abs());
    i64::from((reach / PIXELS_PER_PIECE).max(MIN_PIECES))
}

/// Calls `visit` with the points of the curve from `window[1]` (not passed)
/// to `window[2]` (passed last), given the four points around that span.
pub(crate) fn span_points(window: [Point; 4], mut visit: impl FnMut(Point)) {
    let [a, b, c, d] = window;
    let pieces = span_pieces(window);
    for step in 1..pieces {
        visit(Point::new(coordinate(a.x, b.x, c.x, d.x, step, pieces), coordinate(a.y, b.y, c.y, d.y, step, pieces)));
    }
    visit(c);
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::span_points;
    use crate::geometry::Point;

    fn span(points: [(i32, i32); 4]) -> Vec<Point> {
        let mut seen = Vec::new();
        span_points(points.map(|(x, y)| Point::new(x, y)), |point| seen.push(point));
        seen
    }

    #[test]
    fn a_long_span_is_drawn_in_pieces_no_longer_than_their_length_allows() {
        // 1,200 pixels across: pieces are set by length alone, so none is
        // a straight run longer than PIXELS_PER_PIECE and its rounding.
        let mut points = Vec::from([Point::new(0, 0)]);
        points.extend(span([(-400, 300), (0, 0), (1200, 200), (1600, 0)]));
        for pair in points.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let reach = (to.x - from.x).abs().max((to.y - from.y).abs());
            assert!(reach <= super::PIXELS_PER_PIECE + 1, "{from:?} to {to:?}");
        }
    }

    #[test]
    fn the_64_bit_form_gives_the_128_bit_forms_points() {
        let limit = super::MOST_COORDINATE_IN_64_BITS;
        let corners = [-limit, -limit / 3, -7, 0, 5, 1000, limit / 2, limit];
        for pieces in [1, 2, 3, 4, 7, 64, 333, super::MOST_PIECES_IN_64_BITS] {
            for step in (0..=pieces).step_by(usize::try_from(pieces / 5).unwrap().max(1)).chain([pieces]) {
                for (index, a) in corners.into_iter().enumerate() {
                    let (b, c, d) = (corners[(index + 3) % 8], corners[(index + 5) % 8], corners[(index + 6) % 8]);
                    assert_eq!(
                        super::coordinate(a, b, c, d, step, pieces),
                        super::wide_coordinate(a, b, c, d, step, pieces),
                        "{a} {b} {c} {d} at {step} of {pieces}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_span_ends_on_its_third_point() {
        let points = span([(0, 0), (100, 0), (200, 100), (300, 100)]);
        assert_eq!(points.last(), Some(&Point::new(200, 100)));
    }

    #[test]
    fn collinear_evenly_spaced_points_give_a_straight_line() {
        let points = span([(0, 0), (100, 50), (200, 100), (300, 150)]);
        assert!(points.iter().all(|point| (point.x - 2 * point.y).abs() <= 1), "{points:?}");
    }

    #[test]
    fn the_curve_is_the_same_from_either_end() {
        let forward = span([(0, 0), (60, 80), (160, 90), (240, 10)]);
        let mut backward = span([(240, 10), (160, 90), (60, 80), (0, 0)]);
        backward.pop();
        backward.reverse();
        let inner = forward.get(..forward.len() - 1).unwrap();
        assert_eq!(inner, &backward[..]);
    }
}
