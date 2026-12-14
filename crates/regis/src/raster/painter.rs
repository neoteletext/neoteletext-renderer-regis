//! Draws points, lines and areas on a page under the write controls.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "spans are clipped to the page (SCREEN_WIDTH by SCREEN_HEIGHT) before any arithmetic on them"
)]

use super::Ink;
use super::line::walk;
use crate::convert::{to_u32, to_u64};
use crate::font::Stretch;
use crate::geometry::Point;
use crate::limits::{POINT_COST, SHADE_PIXEL_COST, SHADE_TILE_PIXEL_COST};
use crate::surface::Canvas;
use crate::work::Work;
use crate::write::{PATTERN_BITS, Shade, Tile, WriteControls};

/// A page being drawn on.
pub(crate) struct Painter<'a> {
    canvas: &'a mut Canvas,
    ink: Ink,
    controls: WriteControls,
    /// Points drawn since the command began: the place in pattern memory.
    phase: &'a mut u32,
    /// The place `phase` gives in pattern memory, stepped with it so that a
    /// point's bit is found without a division (TODO-8205).
    place: PatternPlace,
    work: &'a mut Work,
}

/// A place in pattern memory: which of the eight bits, and how many points
/// it has been held for of the multiplier's count.
#[derive(Clone, Copy)]
struct PatternPlace {
    bit: u32,
    held: u32,
    multiplier: u32,
}

impl PatternPlace {
    /// The place of the `step`-th point (`WriteControls::pattern_bit`).
    fn at(step: u32, multiplier: u32) -> Self {
        let multiplier = multiplier.max(1);
        Self { bit: step / multiplier % PATTERN_BITS, held: step % multiplier, multiplier }
    }

    /// Moves on one point.
    fn step(&mut self) {
        self.held += 1;
        if self.held == self.multiplier {
            self.held = 0;
            self.bit = (self.bit + 1) % PATTERN_BITS;
        }
    }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(
        canvas: &'a mut Canvas,
        controls: WriteControls,
        background: u8,
        phase: &'a mut u32,
        work: &'a mut Work,
    ) -> Self {
        let place = PatternPlace::at(*phase, controls.pattern_multiplier);
        Self { canvas, ink: Ink::new(&controls, background), controls, phase, place, work }
    }

    /// Draws one point of a line or curve: the next pattern bit, or with
    /// shading on, everything from the point to the reference line (manual
    /// chapter 3, "Shading Control"). False once the work allowance is spent.
    pub(crate) fn point(&mut self, at: Point) -> bool {
        if !self.work.spend(POINT_COST) {
            return false;
        }
        if let Some(shade) = self.controls.shade {
            return self.shade_from(at, shade);
        }
        *self.phase = self.phase.wrapping_add(1);
        // A solid or empty pattern, as most are, has no place to keep.
        let on = match self.controls.pattern {
            u8::MAX => true,
            0 => false,
            pattern => {
                let on = (pattern >> (PATTERN_BITS - 1 - self.place.bit)) & 1 == 1;
                // At the wrap of `phase` the place starts again from it, as
                // `pattern_bit` would.
                if *self.phase == 0 {
                    self.place = PatternPlace::at(0, self.place.multiplier);
                } else {
                    self.place.step();
                }
                on
            }
        };
        let ink = self.ink;
        self.canvas.update(at.x, at.y, |old| ink.apply(old, on));
        true
    }

    /// Draws a line, both ends included unless `skip_first`.
    pub(crate) fn line(&mut self, from: Point, to: Point, skip_first: bool) -> bool {
        let mut complete = true;
        let mut first = skip_first;
        walk(from, to, |at| {
            if core::mem::take(&mut first) {
                return true;
            }
            complete = self.point(at);
            complete
        });
        complete
    }

    /// Shades from a point to the reference line, both included.
    fn shade_from(&mut self, at: Point, shade: Shade) -> bool {
        let pixel_cost = if shade.tile.is_some() { SHADE_TILE_PIXEL_COST } else { SHADE_PIXEL_COST };
        let window = self.canvas.window();
        let (left, top, right, bottom) = window.local();
        let (fixed, moving, first, last, fixed_first, fixed_last) = if shade.vertical {
            (at.y, at.x, left, right, top, bottom)
        } else {
            (at.x, at.y, top, bottom, left, right)
        };
        // The run is clipped to the window below; its whole reach is noted.
        for end in [moving, shade.at] {
            let (x, y) = if shade.vertical { (end, fixed) } else { (fixed, end) };
            self.canvas.reach(x, y);
        }
        if window.whole_cost {
            // A numbered drawing pays for the whole run, seen or not, so
            // its work does not depend on where it is placed. Coordinates
            // are within 2^17 of the origin, so the run fits `i32`.
            if !self.work.spend(to_u64((moving - shade.at).abs() + 1).saturating_mul(pixel_cost)) {
                return false;
            }
        }
        if !(fixed_first..=fixed_last).contains(&fixed) {
            return true;
        }
        let low = moving.min(shade.at).max(first);
        let high = moving.max(shade.at).min(last);
        if low > high {
            return true;
        }
        if !window.whole_cost && !self.work.spend(to_u64(high - low + 1).saturating_mul(pixel_cost)) {
            return false;
        }
        for position in low..=high {
            let (x, y) = if shade.vertical { (position, fixed) } else { (fixed, position) };
            self.area(x, y, shade.tile);
        }
        true
    }

    /// Writes one pixel of a shaded or filled area. The pattern runs down
    /// the screen, one bit to a row, whichever way the reference line lies
    /// (manual chapter 3, figure 3-21); a shading character is tiled from
    /// the screen's origin.
    fn area(&mut self, x: i32, y: i32, tile: Option<Tile>) {
        let on = match tile {
            Some(tile) => tile_bit(tile, x, y),
            None => self.controls.pattern_bit(to_u32(y)),
        };
        let ink = self.ink;
        self.canvas.update(x, y, |old| ink.apply(old, on));
    }

    /// Writes a run of one row of a filled polygon, `from` to `to` both
    /// included; the caller has paid for it. Without a shading character
    /// the pattern bit is the row's (manual chapter 3, figure 3-21), the
    /// same for the whole run, so the run is written as one.
    pub(crate) fn fill_run(&mut self, from: i32, to: i32, y: i32) {
        if let Some(tile) = self.controls.shade.and_then(|shade| shade.tile) {
            let ink = self.ink;
            let mut columns = TileColumns::new(tile, y);
            self.canvas.update_run_each(from, to, y, |x, old| ink.apply(old, columns.bit(x)));
            return;
        }
        let on = self.controls.pattern_bit(to_u32(y));
        let ink = self.ink;
        self.canvas.update_run(from, to, y, |old| ink.apply(old, on));
    }

    /// Writes one pixel of a character cell; the caller has paid for it.
    pub(crate) fn cell_pixel(&mut self, at: Point, on: bool) {
        let ink = self.ink;
        self.canvas.update(at.x, at.y, |old| ink.apply(old, on));
    }

    /// Whether filled areas are written with a shading character.
    pub(crate) fn tiled(&self) -> bool {
        self.controls.shade.is_some_and(|shade| shade.tile.is_some())
    }

    /// Whether blank parts of a character cell change anything.
    pub(crate) const fn writes_off_pixels(&self) -> bool {
        self.ink.writes_off_pixels()
    }

    /// Notes a position a filled area may write, whatever the window.
    pub(crate) fn reach(&mut self, at: Point) {
        self.canvas.reach(at.x, at.y);
    }

    /// Where on the page drawing lands.
    pub(crate) const fn window(&self) -> crate::surface::Window {
        self.canvas.window()
    }

    /// Pays for `units` of work.
    pub(crate) fn spend(&mut self, units: u64) -> bool {
        self.work.spend(units)
    }
}

/// Whether the shading character has a pixel at a screen position.
fn tile_bit(tile: Tile, x: i32, y: i32) -> bool {
    if tile.width <= 0 || tile.height <= 0 {
        return false;
    }
    let column = x.rem_euclid(tile.width) * TILE_SIDE / tile.width;
    (0..TILE_SIDE).contains(&column) && (tile_row(tile, y) >> (TILE_SIDE - 1 - column)) & 1 == 1
}

/// The pixels of a side of a shading character's stored shape, which is
/// stretched over the character cell.
const TILE_SIDE: i32 = 8;

/// The stored row of a shading character that pixel row `y` shows; the
/// tile has a height.
fn tile_row(tile: Tile, y: i32) -> u8 {
    let row = y.rem_euclid(tile.height) * TILE_SIDE / tile.height;
    usize::try_from(row).ok().and_then(|row| tile.rows.get(row)).copied().unwrap_or(0)
}

/// The bits of a shading character along one pixel row, from the left, as
/// [`tile_bit`] gives them: the row found once, and each pixel's column
/// stepped from the last rather than found by two divisions, which made a
/// tiled fill eight times a plain one's time on oldvga (TODO-8205).
struct TileColumns {
    bits: u8,
    width: i32,
    /// The column the next pixel is expected at, and where in the tile's
    /// width it lies; a pixel anywhere else starts the stepping afresh.
    next: Option<i32>,
    phase: i32,
    columns: Stretch,
}

impl TileColumns {
    fn new(tile: Tile, y: i32) -> Self {
        let bits = if tile.width <= 0 || tile.height <= 0 { 0 } else { tile_row(tile, y) };
        Self { bits, width: tile.width, next: None, phase: 0, columns: Stretch::new(TILE_SIDE, tile.width) }
    }

    fn bit(&mut self, x: i32) -> bool {
        if self.width <= 0 {
            return false;
        }
        if self.next != Some(x) {
            self.phase = x.rem_euclid(self.width);
            self.columns = Stretch::starting_at(TILE_SIDE, self.width, self.phase);
        }
        let column = self.columns.step();
        self.phase += 1;
        if self.phase == self.width {
            self.phase = 0;
            self.columns = Stretch::new(TILE_SIDE, self.width);
        }
        self.next = x.checked_add(1);
        (0..TILE_SIDE).contains(&column) && (self.bits >> (TILE_SIDE - 1 - column)) & 1 == 1
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::Painter;
    use crate::geometry::Point;
    use crate::surface::Canvas;
    use crate::work::Work;
    use crate::write::WriteControls;

    /// The points a painter writes along a row from `start` in pattern
    /// memory, against the bits `pattern_bit` gives for the same steps.
    fn drawn_and_divided(pattern: u8, multiplier: u32, start: u32, points: i32) -> (Vec<bool>, Vec<bool>) {
        let controls = WriteControls { pattern, pattern_multiplier: multiplier, ..WriteControls::default() };
        let mut canvas = Canvas::new();
        let (mut phase, mut work) = (start, Work::new());
        let mut painter = Painter::new(&mut canvas, controls, 0, &mut phase, &mut work);
        for x in 0..points {
            assert!(painter.point(Point::new(x, 0)));
        }
        let drawn = (0..points).map(|x| canvas.get(x, 0) == Some(controls.foreground)).collect();
        let divided = (0..points).map(|x| controls.pattern_bit(start.wrapping_add(x.unsigned_abs()))).collect();
        (drawn, divided)
    }

    #[test]
    fn stepping_along_a_tiles_row_gives_the_bits_dividing_gives() {
        use super::{Tile, TileColumns, tile_bit};
        let rows = [0b1000_0001, 0b0110_0110, 0b1111_0000, 0b0000_1111, 0b1010_1010, 0b0101_0101, 0b1100_0011, 0];
        for width in [-3, 0, 1, 3, 5, 7, 8, 9, 16, 21, 160] {
            for height in [-1, 0, 1, 7, 8, 20] {
                let tile = Tile { rows, width, height };
                for y in [-17, 0, 3, 250] {
                    // A run, then a run that skips a pixel, as clipping may.
                    for start in [-400, -1, 0, 5, 333] {
                        let mut columns = TileColumns::new(tile, y);
                        let xs: Vec<i32> = (start..start + 200).chain(start + 201..start + 260).collect();
                        let stepped: Vec<bool> = xs.iter().map(|x| columns.bit(*x)).collect();
                        let divided: Vec<bool> = xs.iter().map(|x| tile_bit(tile, *x, y)).collect();
                        assert_eq!(stepped, divided, "tile {width} by {height}, row {y}, from {start}");
                    }
                }
            }
        }
    }

    #[test]
    fn stepping_through_pattern_memory_gives_the_bits_dividing_gives() {
        for pattern in [0b1011_0010_u8, 0b1000_0000, 0b0111_1111, u8::MAX, 0] {
            for multiplier in [0, 1, 2, 3, 7, 16] {
                // The last start crosses the wrap of the step count.
                for start in [0, 5, 1_000, u32::MAX - 40] {
                    let (drawn, divided) = drawn_and_divided(pattern, multiplier, start, 300);
                    assert_eq!(drawn, divided, "{pattern:#010b} at {multiplier}, from {start}");
                }
            }
        }
    }
}
