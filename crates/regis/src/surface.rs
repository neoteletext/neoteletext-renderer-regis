//! The pixel memory the renderer draws into: canvases and the screen.

mod canvas;
mod screen;

pub use canvas::Canvas;
pub(crate) use canvas::{Bounds, Window};
pub use screen::Screen;

/// The VT340's screen width in pixels (manual chapter 1, "VT300 Screen").
/// REQ-7743 item 4: manual chapter 1, "800 vertical columns by 480".
pub const SCREEN_WIDTH: u32 = 800;
/// The VT340's screen height in pixels.
/// REQ-7743 item 4, as [`SCREEN_WIDTH`].
pub const SCREEN_HEIGHT: u32 = 480;
