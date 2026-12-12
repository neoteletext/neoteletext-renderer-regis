//! Helpers shared by the integration tests.
#![allow(dead_code, reason = "each test file uses its own part of these helpers")]

use std::path::PathBuf;

use regis::{Event, Font, Screen, Terminal};

/// The directory of test inputs and references.
pub fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

pub fn read(name: &str) -> Vec<u8> {
    std::fs::read(data(name)).unwrap()
}

/// The font shipped with the renderer.
pub fn font() -> Font {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fonts/vt340.regisfont");
    Font::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A terminal with the shipped font.
pub fn terminal() -> Terminal {
    let mut terminal = Terminal::new();
    terminal.set_font(font());
    terminal
}

/// The result of drawing some ReGIS.
pub struct Drawn {
    pub screen: Screen,
    pub terminal: Terminal,
    pub events: Vec<Event>,
}

impl Drawn {
    /// The pixel at a position on the displayed page.
    pub fn at(&self, x: u32, y: u32) -> u8 {
        self.screen.displayed().pixel(x, y).unwrap()
    }

    /// How many pixels of the displayed page are not colour 0.
    pub fn inked(&self) -> usize {
        self.screen.displayed().pixels().iter().filter(|pixel| **pixel != 0).count()
    }

    /// The replies the stream asked for, as text.
    pub fn replies(&self) -> Vec<String> {
        let reply = |event: &Event| match event {
            Event::Reply(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        };
        self.events.iter().filter_map(reply).collect()
    }
}

/// Draws bare ReGIS commands on a fresh screen.
pub fn draw(commands: &str) -> Drawn {
    draw_bytes(commands.as_bytes())
}

/// Draws bare ReGIS commands that hold bytes a `str` cannot, such as the
/// right half of ISO/IEC 8859-1, on a fresh screen.
pub fn draw_bytes(commands: &[u8]) -> Drawn {
    let mut terminal = terminal();
    let mut screen = Screen::new();
    let mut events = terminal.feed_regis(&mut screen, commands);
    events.extend(terminal.finish(&mut screen));
    Drawn { screen, terminal, events }
}

/// Draws a terminal data stream (with device control strings).
pub fn draw_stream(stream: &[u8]) -> Drawn {
    let mut terminal = terminal();
    let mut screen = Screen::new();
    let mut events = terminal.feed(&mut screen, stream);
    events.extend(terminal.finish(&mut screen));
    Drawn { screen, terminal, events }
}

/// The deepest nesting a commit accepts (REQ-7743: `MAX_DRAWING_DEPTH`,
/// derived from the stack each level takes), written out so that a change
/// to it is seen here.
pub const DEEPEST: u16 = 1_000;
const _: () = assert!(regis::limits::MAX_DRAWING_DEPTH == DEEPEST as usize);

/// The stack the deep chains are painted on: a debug build takes up to
/// 1,456 bytes a level (`limits.rs`, `NESTING_LEVEL_STACK_BYTES`), more
/// than a test thread's 2 MiB holds at 1,000 levels with room to spare,
/// so they run on the 8 MiB a Linux main thread has.
pub const DEEP_STACK_BYTES: usize = 8 * 1024 * 1024;

/// Runs `test` on a thread of [`DEEP_STACK_BYTES`].
pub fn on_deep_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(DEEP_STACK_BYTES).spawn(test).unwrap().join().unwrap();
}
