//! One character's shape, copied out of a font or a provided set.

use super::{CELL_HEIGHT, CELL_WIDTH, TALL_HEIGHT};
#[cfg(test)]
use crate::convert::to_usize;
use crate::limits::{MAX_PROVIDED_GLYPH_HEIGHT, MAX_PROVIDED_GLYPH_WIDTH};

/// The most rows a glyph holds: a provided set's tallest, which is taller
/// than the built-in font's tall strike.
const MAX_ROWS: usize = MAX_PROVIDED_GLYPH_HEIGHT as usize;
const _: () = assert!(MAX_ROWS >= TALL_HEIGHT);

/// The columns of the shading tile a glyph gives (manual chapter 3,
/// "Shading": "the top 8 × 8 matrix").
const TILE_COLUMNS: u32 = 8;

/// A character shape: up to 32 rows of up to 16 pixels, each row a bit
/// field whose most significant of `width` bits is the left pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Glyph {
    rows: [u16; MAX_ROWS],
    width: u8,
    height: usize,
}

impl Glyph {
    /// The solid block shown for a character the set does not have (manual
    /// chapter 7, "Selecting User-Defined (Loadable) Sets").
    pub(crate) const BLOCK: Self = Self { rows: [0xFF; MAX_ROWS], width: BUILT_IN_WIDTH, height: CELL_HEIGHT };

    /// The empty cell a provided alphabet draws for a code it has no glyph
    /// for (renderer-parity.md PAR-12).
    pub(crate) const EMPTY: Self = Self { rows: [0; MAX_ROWS], width: BUILT_IN_WIDTH, height: CELL_HEIGHT };

    /// A glyph of the built-in font or a loadable set: eight pixels wide.
    pub(crate) fn from_rows(source: &[u8]) -> Self {
        let mut rows = [0; MAX_ROWS];
        let height = source.len().min(TALL_HEIGHT);
        for (row, value) in rows.iter_mut().zip(source) {
            *row = u16::from(*value);
        }
        Self { rows, width: BUILT_IN_WIDTH, height }
    }

    /// A glyph of a provided set, `width` pixels wide; the caller checked
    /// the bounds when the set was made.
    pub(crate) fn from_wide_rows(source: &[u16], width: u8) -> Self {
        let mut rows = [0; MAX_ROWS];
        let height = source.len().min(MAX_ROWS);
        for (row, value) in rows.iter_mut().zip(source) {
            *row = *value;
        }
        Self { rows, width: width.clamp(1, MAX_PROVIDED_GLYPH_WIDTH), height }
    }

    /// Whether the pixel at (`u`, `v`) of a `width` by `height` unit cell is
    /// on: the stored shape is stretched over the cell by repeating pixels,
    /// or shrunk onto it by leaving them out, whatever its own size. The
    /// reference the drawing of a character (`text::draw`) is tested
    /// against, which steps through the same rows and columns with
    /// [`Stretch`].
    #[cfg(test)]
    pub(crate) fn lit(&self, u: i32, v: i32, width: i32, height: i32) -> bool {
        if u < 0 || v < 0 || u >= width || v >= height {
            return false;
        }
        let column = scale(u, i32::from(self.width), width);
        let row = scale(v, i32::try_from(self.height).unwrap_or(0), height);
        let bits = self.rows.get(to_usize(row)).copied().unwrap_or(0);
        let left_bit = u32::from(self.width).saturating_sub(1);
        u32::try_from(column).is_ok_and(|column| {
            column <= left_bit && bits.checked_shr(left_bit.saturating_sub(column)).is_some_and(|bits| bits & 1 == 1)
        })
    }

    /// The stored shape's columns and rows.
    pub(crate) fn stored_size(&self) -> (i32, i32) {
        (i32::from(self.width), i32::try_from(self.height).unwrap_or(0))
    }

    /// Stored row `row` as bits, the left pixel the highest of the stored
    /// width; nothing past the last row.
    pub(crate) fn stored_row(&self, row: i32) -> u16 {
        usize::try_from(row).ok().and_then(|row| self.rows.get(row)).copied().unwrap_or(0)
    }

    /// Whether stored column `column` of a stored row is on.
    pub(crate) fn stored_bit(&self, bits: u16, column: i32) -> bool {
        let left_bit = u32::from(self.width).saturating_sub(1);
        u32::try_from(column).is_ok_and(|column| {
            column <= left_bit && bits.checked_shr(left_bit.saturating_sub(column)).is_some_and(|bits| bits & 1 == 1)
        })
    }

    /// The top eight rows, the part used for shading: the left eight
    /// columns of a wider glyph.
    pub(crate) fn top_rows(&self) -> [u8; 8] {
        let width = u32::from(self.width);
        let mut top = [0; 8];
        for (row, value) in top.iter_mut().zip(self.rows) {
            let left = if width >= TILE_COLUMNS {
                value.checked_shr(width.saturating_sub(TILE_COLUMNS))
            } else {
                value.checked_shl(TILE_COLUMNS.saturating_sub(width))
            };
            *row = u8::try_from(left.unwrap_or(0) & 0xFF).unwrap_or(0);
        }
        top
    }
}

/// The built-in font's and the loadable sets' glyphs are the stored cell's
/// width.
const BUILT_IN_WIDTH: u8 = 8;
const _: () = assert!(CELL_WIDTH == BUILT_IN_WIDTH as i32);

/// `position` of `out_of` mapped onto `count` cells.
#[cfg(test)]
fn scale(position: i32, count: i32, out_of: i32) -> i32 {
    let scaled = i64::from(position).saturating_mul(i64::from(count));
    i32::try_from(scaled.checked_div(i64::from(out_of)).unwrap_or(0)).unwrap_or(0)
}

/// The stored rows (or columns) that positions 0, 1, 2 and on of a unit
/// cell's side `out_of` long show, when the stored side is `count` long:
/// `position * count / out_of` rounded down, as [`Glyph::lit`] finds it,
/// found by carrying the remainder from one position to the next rather
/// than by a division at every pixel. A side of no length shows row 0.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stretch {
    count: i32,
    out_of: i32,
    at: i32,
    carried: i32,
}

#[allow(
    clippy::arithmetic_side_effects,
    reason = "count is a stored side, at most 32, and carried stays below out_of plus count, which is at most a cell side (2560) plus 32"
)]
impl Stretch {
    pub(crate) const fn new(count: i32, out_of: i32) -> Self {
        Self { count, out_of, at: 0, carried: 0 }
    }

    /// The stretch moved on to `position`, from 0 up to `out_of`: one
    /// division, where stepping there would take `position` steps.
    pub(crate) const fn starting_at(count: i32, out_of: i32, position: i32) -> Self {
        if out_of <= 0 {
            return Self::new(count, out_of);
        }
        let scaled = position * count;
        Self { count, out_of, at: scaled / out_of, carried: scaled % out_of }
    }

    /// The stored row of this position; then moves to the next position.
    pub(crate) fn step(&mut self) -> i32 {
        let shown = self.at;
        self.carried += self.count;
        while self.out_of > 0 && self.carried >= self.out_of {
            self.carried -= self.out_of;
            self.at += 1;
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::{Stretch, scale};

    #[test]
    fn stepping_finds_the_rows_and_columns_dividing_finds() {
        for count in 0..=32 {
            for out_of in -2..=300 {
                let mut stretch = Stretch::new(count, out_of);
                for position in 0..out_of.max(0) {
                    let expected = if out_of > 0 { scale(position, count, out_of) } else { 0 };
                    assert_eq!(stretch.step(), expected, "{position} of {out_of} onto {count}");
                }
            }
        }
    }
}
