//! The pixel memory the renderer draws into: canvases and the screen.

mod canvas;
mod screen;

pub use canvas::Canvas;
pub(crate) use canvas::{Bounds, Window};
pub use screen::Screen;

/// The width of a ReGIS page's screen in pixels: NeoTeletext's own screen,
/// 960 by 540 (16:9), which the browser scales by whole numbers to common
/// displays (DEC-7789 items 1 and 2). It is wider than the VT340's own
/// ([`VT340_SCREEN_WIDTH`]); default addressing covers it one pixel a unit.
/// REQ-7743 item 4: NeoTeletext's own picture format (DEC-7789), no longer
/// the manual's 800 by 480 (DEC-7792 item 11).
pub const SCREEN_WIDTH: u32 = 960;
/// The height of a ReGIS page's screen in pixels (DEC-7789 item 1).
/// REQ-7743 item 4, as [`SCREEN_WIDTH`].
pub const SCREEN_HEIGHT: u32 = 540;
/// The pixels of one page of the screen, [`SCREEN_WIDTH`] by
/// [`SCREEN_HEIGHT`]: one whole-screen fill's work.
/// Not a bound: the unit the work figures are derived in.
pub const SCREEN_PIXELS: u64 = SCREEN_WIDTH as u64 * SCREEN_HEIGHT as u64;
/// The VT340's own screen width in pixels (manual chapter 1, "VT300
/// Screen": "800 vertical columns by 480"). Kept for comparisons with the
/// real terminal's captures, which show the top-left 800 by 480 of the
/// screen at default addressing (DEC-7792 item 13), and for converting
/// pictures drawn for it (DEC-7792 items 1 to 5).
/// Not a bound: the manual's screen, for comparison and conversion.
pub const VT340_SCREEN_WIDTH: u32 = 800;
/// The VT340's own screen height in pixels (manual chapter 1).
/// Not a bound, as [`VT340_SCREEN_WIDTH`].
pub const VT340_SCREEN_HEIGHT: u32 = 480;
/// The pixels of the VT340's own screen, which the work bounds were first
/// measured on (`limits.rs`); they are rescaled by [`SCREEN_PIXELS`] over
/// this (DEC-7792 item 11).
/// Not a bound: the unit of the earlier measurements.
pub const VT340_SCREEN_PIXELS: u64 = VT340_SCREEN_WIDTH as u64 * VT340_SCREEN_HEIGHT as u64;
const _: () = assert!(SCREEN_WIDTH >= VT340_SCREEN_WIDTH && SCREEN_HEIGHT >= VT340_SCREEN_HEIGHT);

/// The width of a text cell on NeoTeletext's ReGIS text grid in pixels:
/// twice the manual's 8-pixel unit-cell step, as a VT340 cell's width is a
/// multiple of 8 (DEC-6818; DEC-7789 item 5; DEC-7792 item 9).
/// REQ-7743 item 4: NeoTeletext's own grid (DEC-7792 item 9).
pub const TEXT_CELL_WIDTH: u32 = 16;
/// The height of a text cell on the ReGIS text grid in pixels, the Noto
/// teletext cell's 20 lines (DEC-7792 item 9).
/// REQ-7743 item 4, as [`TEXT_CELL_WIDTH`].
pub const TEXT_CELL_HEIGHT: u32 = 20;
/// The columns of the ReGIS text grid: 960 / 16 = 60 (DEC-7789 item 5).
/// REQ-7743 item 4, derived from the screen.
pub const TEXT_COLUMNS: u32 = SCREEN_WIDTH / TEXT_CELL_WIDTH;
/// The rows of the ReGIS text grid, 0 to 26: 540 / 20 = 27 (DEC-7792 item 9).
/// REQ-7743 item 4, derived from the screen.
pub const TEXT_ROWS: u32 = SCREEN_HEIGHT / TEXT_CELL_HEIGHT;
// The grid divides the screen exactly, with no part-cell at the edges.
const _: () = assert!(TEXT_COLUMNS * TEXT_CELL_WIDTH == SCREEN_WIDTH && TEXT_ROWS * TEXT_CELL_HEIGHT == SCREEN_HEIGHT);
const _: () = assert!(TEXT_COLUMNS == 60 && TEXT_ROWS == 27);
