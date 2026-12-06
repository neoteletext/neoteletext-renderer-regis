//! Converting a picture drawn for the VT340's screen of 800 by 480 pixels
//! to NeoTeletext's screen of 960 by 540 through ReGIS's own display
//! addressing (DEC-7789 item 4; DEC-7792 items 1 to 5; manual chapter 2,
//! "Display Addressing").
//!
//! The picture keeps its bytes; three things are written into them.
//! 1. At the start of its ReGIS, `S(A[-27,0][825,479])` and a
//!    resynchronisation: the old screen's 800 by 480 user coordinates land
//!    on a centred area of 900 by 540 pixels, one scale for both axes, with
//!    bands of [`BAND_WIDTH`] pixels left and right. The resynchronisation
//!    leaves the stream's first bytes read as they were at power-up.
//! 2. Each `S(A…)` the picture sets itself is composed with the
//!    conversion, so that what it put on the old screen lands where the
//!    conversion puts that screen.
//! 3. Before its last string terminator, the two bands filled with the
//!    colour its last screen erase gave them (colour 0, the page's
//!    power-up content, if it never erases), so that what the old screen
//!    clipped at its right edge, and relative moves left of it, do not show
//!    in the bands.
//!
//! What the renderer does not scale (text cell sizes, line width, pattern
//! multipliers) stays in pixels, as DEC-7792 item 2 chose. Refused, for
//! re-authoring or rebuilding by code: numbered drawings (`D`), whose
//! contents are replayed with default addressing; scrolling, which moves
//! the bands with the page; a macrograph whose body sets addressing or
//! scrolls, since where it runs is not known from the bytes; an
//! addressing command the composition cannot place within a pixel; a
//! stream already converted; a result the renderer stops at its work
//! limit, whose band clear would not be paid for; and one whose bands are
//! not clear when drawn (a quoted string or definition left open at the
//! end swallows the clear).
#![allow(
    clippy::arithmetic_side_effects,
    reason = "coordinates are 16-bit (MIN_COORDINATE to MAX_COORDINATE) and the screens' sides below 2^11, so every product of the composition fits i64 with room to spare; offsets are input indices, below usize::MAX"
)]

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use core::fmt::Write as _;

use crate::addressing::{Addressing, div_round};
use crate::geometry::Point;
use crate::limits::{MAX_COORDINATE, MIN_COORDINATE};
use crate::machine::ALL_PLANES;
use crate::reader::{Found, Part, Place, Reader};
use crate::terminal::stream::{Step, Stream};
use crate::{Event, SCREEN_HEIGHT, SCREEN_WIDTH, Screen, Terminal, VT340_SCREEN_HEIGHT, VT340_SCREEN_WIDTH};

/// The last column and row of NeoTeletext's screen (DEC-7789: 959, 539).
const LAST: Point = Point::new(SCREEN_WIDTH.cast_signed() - 1, SCREEN_HEIGHT.cast_signed() - 1);
/// The last column and row of the VT340's screen (manual chapter 1: 799, 479).
const VT340_LAST: Point = Point::new(VT340_SCREEN_WIDTH.cast_signed() - 1, VT340_SCREEN_HEIGHT.cast_signed() - 1);

/// The width of each side band: the old screen at the new screen's height
/// is 800 × 540 / 480 = 900 pixels wide, leaving (960 − 900) / 2 a side.
pub const BAND_WIDTH: u32 = (SCREEN_WIDTH - VT340_SCREEN_WIDTH * SCREEN_HEIGHT / VT340_SCREEN_HEIGHT) / 2;
const _: () = assert!(BAND_WIDTH == 30 && (VT340_SCREEN_WIDTH * SCREEN_HEIGHT).is_multiple_of(VT340_SCREEN_HEIGHT));

/// The conversion's upper-left corner (DEC-7792 item 1). The old rows 0
/// to 479 fill the new 0 to 539 when y sets the scale, 539/479; old column
/// 0 lands on pixel [`BAND_WIDTH`] when the left corner is
/// −30 × 479 / 539 = −26.66, rounded to the whole −27.
pub(crate) const CONVERSION_TOP_LEFT: Point =
    Point::new(-((BAND_WIDTH.cast_signed() * VT340_LAST.y + LAST.y / 2) / LAST.y), 0);
/// The conversion's lower-right corner: the widest x span that keeps y
/// setting the scale (959 × 479 > 539 × span, so at most 852), and the old
/// last row.
pub(crate) const CONVERSION_BOTTOM_RIGHT: Point =
    Point::new(CONVERSION_TOP_LEFT.x + (LAST.x * VT340_LAST.y - 1) / LAST.y, VT340_LAST.y);
const _: () = assert!(
    CONVERSION_TOP_LEFT.x == -27
        && CONVERSION_BOTTOM_RIGHT.x == 825
        && CONVERSION_BOTTOM_RIGHT.y == 479
        && LAST.x * (CONVERSION_BOTTOM_RIGHT.y - CONVERSION_TOP_LEFT.y)
            > LAST.y * (CONVERSION_BOTTOM_RIGHT.x - CONVERSION_TOP_LEFT.x)
);

const ESCAPE: u8 = 0x1B;
const DCS: u8 = 0x90;
/// Bytes that end or begin a device control string: an extent holding one
/// spans two strings and is not rewritten.
const FRAMING: [u8; 5] = [ESCAPE, 0x18, 0x1A, DCS, 0x9C];

/// A converted picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Widened {
    /// The picture's bytes, converted.
    pub bytes: Vec<u8>,
    /// How many of the picture's own `S(A…)` commands were composed with
    /// the conversion.
    pub addressing_rewritten: usize,
    /// The colour (an output map location) the bands were filled with.
    pub band_colour: u8,
    /// Whether the picture erases the screen; if not, the bands take
    /// colour 0, the page's content at power-up.
    pub erased: bool,
    /// The work units drawing the converted picture cost.
    pub work: u64,
}

/// Why a picture is not converted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The input has a device control string, but none holds ReGIS.
    NoRegis,
    /// The picture already sets the conversion's addressing, at this byte.
    Converted {
        /// The byte.
        at: usize,
    },
    /// A numbered drawing (`D`, ReGIS v2) at this byte: its contents are
    /// replayed with default addressing, out of the conversion's reach.
    NumberedDrawing {
        /// The byte.
        at: usize,
    },
    /// A scroll at this byte: it moves the whole page, bands included.
    Scroll {
        /// The byte.
        at: usize,
    },
    /// A macrograph's body sets display addressing or scrolls, at this
    /// byte.
    Macrograph {
        /// The byte.
        at: usize,
    },
    /// The `S(A…)` whose first corner begins at this byte cannot be
    /// composed with the conversion: a corner of the old screen would land
    /// more than a pixel from its place, or outside the coordinates, or
    /// the command spans two device control strings.
    Addressing {
        /// The byte.
        at: usize,
    },
    /// The picture ends inside a quoted string or a macrograph's
    /// definition, which would swallow the band clear.
    Unfinished,
    /// The renderer stops the converted picture at its work limit.
    WorkLimit,
    /// This many band pixels are not the band colour once drawn.
    Bands {
        /// The pixels.
        pixels: u64,
    },
    /// The converted picture is this many bytes, more than the caller's
    /// bound.
    TooLarge {
        /// Its length.
        bytes: usize,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRegis => write!(formatter, "no ReGIS in its device control strings"),
            Self::Converted { at } => write!(formatter, "already converted (byte {at})"),
            Self::NumberedDrawing { at } => write!(formatter, "a numbered drawing (byte {at})"),
            Self::Scroll { at } => write!(formatter, "a scroll (byte {at})"),
            Self::Macrograph { at } => write!(formatter, "a macrograph sets addressing or scrolls (byte {at})"),
            Self::Addressing { at } => write!(formatter, "an addressing command that cannot be composed (byte {at})"),
            Self::Unfinished => write!(formatter, "it ends inside a string or a macrograph definition"),
            Self::WorkLimit => write!(formatter, "the renderer stops it at its work limit"),
            Self::Bands { pixels } => write!(formatter, "{pixels} band pixels are not the band colour"),
            Self::TooLarge { bytes } => write!(formatter, "{bytes} bytes, over the bound"),
        }
    }
}

/// Converts `input`, a terminal data stream with device control strings
/// or bare ReGIS commands (as `regis-render` tells them apart), drawing
/// the result with terminals `terminal` makes to check it: the caller's,
/// so that the font is the one the picture will be drawn with.
///
/// # Errors
///
/// A [`Refusal`] saying why the picture needs re-authoring.
pub fn convert(input: &[u8], max_bytes: usize, terminal: &dyn Fn() -> Terminal) -> Result<Widened, Refusal> {
    let framed = is_framed(input);
    let scan = scan(input, framed)?;
    let prefix = Edit { start: scan.insert, end: scan.insert, bytes: prefix() };
    let mut edits = Vec::with_capacity(scan.edits.len().saturating_add(2));
    edits.push(prefix);
    edits.extend(scan.edits);
    let unclear = apply(input, &edits);
    let first = draw(&unclear, framed, terminal);
    if first.limited {
        return Err(Refusal::WorkLimit);
    }
    let erased = first.terminal.erased_with();
    let band_colour = erased.unwrap_or(0);
    edits.push(Edit { start: scan.clear_at, end: scan.clear_at, bytes: band_clear(band_colour) });
    let bytes = apply(input, &edits);
    if bytes.len() > max_bytes {
        return Err(Refusal::TooLarge { bytes: bytes.len() });
    }
    let last = draw(&bytes, framed, terminal);
    if last.limited {
        return Err(Refusal::WorkLimit);
    }
    let pixels = band_pixels_off(&last.screen, band_colour);
    if pixels != 0 {
        return Err(Refusal::Bands { pixels });
    }
    Ok(Widened {
        bytes,
        addressing_rewritten: edits.len().saturating_sub(2) / 2,
        band_colour,
        erased: erased.is_some(),
        work: last.terminal.base_work(),
    })
}

/// Whether `regis-render` feeds `input` as a terminal data stream rather
/// than as bare commands: it holds `ESC P` or the 8-bit DCS.
#[must_use]
pub fn is_framed(input: &[u8]) -> bool {
    input.windows(2).any(|pair| pair == [ESCAPE, b'P']) || input.contains(&DCS)
}

/// `S(A[-27,0][825,479]);`, the conversion's addressing.
fn prefix() -> Vec<u8> {
    let mut text = String::from("S(A");
    push_corner(&mut text, CONVERSION_TOP_LEFT);
    push_corner(&mut text, CONVERSION_BOTTOM_RIGHT);
    text.push_str(");");
    text.into_bytes()
}

/// The band clear (DEC-7792 item 3): a resynchronisation, pixel
/// addressing, a plain solid fill of `colour` on every plane, and the two
/// bands filled.
fn band_clear(colour: u8) -> Vec<u8> {
    let (right, bottom) = (LAST.x, LAST.y);
    let left_band_last = BAND_WIDTH.cast_signed() - 1;
    let right_band_first = SCREEN_WIDTH.cast_signed() - BAND_WIDTH.cast_signed();
    let mut text = String::new();
    let _ = write!(
        text,
        ";S(A[0,0][{right},{bottom}])W(VI{colour}F{ALL_PLANES}P1N0S0)\
         P[0,0]F(V[{left_band_last},0][{left_band_last},{bottom}][0,{bottom}][0,0])\
         P[{right_band_first},0]F(V[{right},0][{right},{bottom}][{right_band_first},{bottom}][{right_band_first},0])"
    );
    text.into_bytes()
}

fn push_corner(text: &mut String, corner: Point) {
    let _ = write!(text, "[{},{}]", corner.x, corner.y);
}

/// The corners that put what `S(A[first][second])` showed on the VT340's
/// screen where the conversion puts that screen, or `None` when they span
/// nothing or the nearest whole corners put a corner of the old screen
/// more than a pixel from its place (DEC-7792 item 4).
///
/// The old addressing puts user x at pixel sx (x − a) n / d; the
/// conversion puts old pixel p at (p − L) × 539 / 479, L its left corner.
/// So the new left corner is a + sx L d / n, the scale grows by 539/479,
/// and the right corner lies the new screen's last column away at that
/// scale; y likewise with no offset.
fn compose(first: Point, second: Point) -> Option<(Point, Point)> {
    let old = Addressing::on_screen(first, second, VT340_LAST)?;
    let conversion = Addressing::new(CONVERSION_TOP_LEFT, CONVERSION_BOTTOM_RIGHT)?;
    let (numerator, denominator) = old.scale();
    let (sign_x, sign_y) = old.signs();
    let (sign_x, sign_y) = (i64::from(sign_x), i64::from(sign_y));
    let grow_numerator = i64::from(LAST.y);
    let grow_denominator = i64::from(VT340_LAST.y);
    let shifted_left = i64::from(first.x) * numerator + sign_x * i64::from(CONVERSION_TOP_LEFT.x) * denominator;
    let left = div_round(shifted_left, numerator);
    let right = div_round(
        shifted_left * grow_numerator + sign_x * i64::from(LAST.x) * denominator * grow_denominator,
        numerator * grow_numerator,
    );
    let top = i64::from(first.y);
    let bottom = div_round(top * numerator + sign_y * denominator * grow_denominator, numerator);
    let coordinate =
        |value: i64| i32::try_from(value).ok().filter(|value| (MIN_COORDINATE..=MAX_COORDINATE).contains(value));
    let top_left = Point::new(coordinate(left)?, coordinate(top)?);
    let bottom_right = Point::new(coordinate(right)?, coordinate(bottom)?);
    let new = Addressing::new(top_left, bottom_right)?;
    let close = |corner: Point| {
        let wanted = conversion.to_pixel(old.to_pixel(corner));
        let landed = new.to_pixel(corner);
        (wanted.x - landed.x).abs() <= 1 && (wanted.y - landed.y).abs() <= 1
    };
    (close(first) && close(second)).then_some((top_left, bottom_right))
}

/// Bytes put in place of `start..end` of the input.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Edit {
    start: usize,
    end: usize,
    bytes: Vec<u8>,
}

/// The input with the edits made; they are in order and do not overlap.
fn apply(input: &[u8], edits: &[Edit]) -> Vec<u8> {
    let added: usize = edits.iter().map(|edit| edit.bytes.len()).sum();
    let mut out = Vec::with_capacity(input.len().saturating_add(added));
    let mut from = 0;
    for edit in edits {
        out.extend_from_slice(input.get(from..edit.start).unwrap_or_default());
        out.extend_from_slice(&edit.bytes);
        from = edit.end;
    }
    out.extend_from_slice(input.get(from..).unwrap_or_default());
    out
}

/// A picture drawn: the terminal, its screen, and whether a work limit
/// stopped it.
struct Drawn {
    terminal: Terminal,
    screen: Screen,
    limited: bool,
}

fn draw(bytes: &[u8], framed: bool, terminal: &dyn Fn() -> Terminal) -> Drawn {
    let mut terminal = terminal();
    let mut screen = Screen::new();
    let fed = if framed { terminal.feed(&mut screen, bytes) } else { terminal.feed_regis(&mut screen, bytes) };
    let finished = terminal.finish(&mut screen);
    let limited = fed.iter().chain(&finished).any(|event| *event == Event::LimitReached);
    Drawn { terminal, screen, limited }
}

/// The pixels of the displayed page's bands that are not `colour`.
fn band_pixels_off(screen: &Screen, colour: u8) -> u64 {
    let page = screen.displayed();
    let columns = (0..BAND_WIDTH).chain(SCREEN_WIDTH - BAND_WIDTH..SCREEN_WIDTH);
    let mut off = 0_u64;
    for x in columns {
        for y in 0..SCREEN_HEIGHT {
            if page.pixel(x, y) != Some(colour) {
                off = off.saturating_add(1);
            }
        }
    }
    off
}

/// What the scan of the input found: where the conversion's addressing
/// goes, where the band clear goes, and the addressing commands rewritten.
struct Scan {
    insert: usize,
    clear_at: usize,
    edits: Vec<Edit>,
}

/// Reads the input's ReGIS as the terminal does, from the first device
/// control string or, for bare commands, from the start.
fn scan(input: &[u8], framed: bool) -> Result<Scan, Refusal> {
    let mut reading = Reading::default();
    if !framed {
        for (at, &byte) in input.iter().enumerate() {
            reading.byte(input, at, byte)?;
        }
        return reading.done(0, input.len());
    }
    let mut stream = Stream::default();
    let mut insert = None;
    let mut clear_at = None;
    for (at, &byte) in input.iter().enumerate() {
        let was_in_regis = stream.in_regis();
        match stream.step(byte) {
            Step::Enter { restart } => {
                insert = insert.or(Some(at.saturating_add(1)));
                if restart {
                    reading.restart();
                }
            }
            Step::Regis => reading.byte(input, at, byte)?,
            Step::Outside => {}
        }
        if was_in_regis && !stream.in_regis() {
            clear_at = Some(at);
        }
    }
    let insert = insert.ok_or(Refusal::NoRegis)?;
    let clear_at = if stream.in_regis() { input.len() } else { clear_at.unwrap_or(input.len()) };
    reading.done(insert, clear_at)
}

/// The first corner of an `S(A…)` and its bytes.
#[derive(Clone, Copy, Debug)]
struct Corner {
    point: Point,
    start: usize,
    end: usize,
}

/// The scan's state: the reader of the stream's commands, the reader of a
/// macrograph's body being defined, and the screen command's options.
#[derive(Debug, Default)]
struct Reading {
    reader: Reader,
    body: Option<Reader>,
    /// The option letter in force inside `S(…)`; 0 for none.
    screen_option: u8,
    corner: Option<Corner>,
    edits: Vec<Edit>,
    found: Vec<Found>,
}

impl Reading {
    /// `ESC P 1 p` or `ESC P 3 p`: "ReGIS begins at a new command", and a
    /// definition in progress is dropped (`Interpreter::restart`).
    fn restart(&mut self) {
        self.reader = Reader::new();
        self.body = None;
        self.screen_option = 0;
        self.corner = None;
    }

    fn byte(&mut self, input: &[u8], at: usize, byte: u8) -> Result<(), Refusal> {
        if self.reader.defining() {
            let body = self.body.get_or_insert_with(Reader::new);
            let mut refusal = None;
            body.read_found(at, &[byte], &mut |found| {
                if refusal.is_none() && changes_screen(&found) {
                    refusal = Some(Refusal::Macrograph { at: found.start });
                }
            });
            if let Some(refusal) = refusal {
                return Err(refusal);
            }
        }
        let mut found = core::mem::take(&mut self.found);
        self.reader.read_found(at, &[byte], &mut |part| found.push(part));
        if !self.reader.defining() {
            self.body = None;
        }
        let result = found.drain(..).try_for_each(|part| self.part(input, part));
        self.found = found;
        result
    }

    fn part(&mut self, input: &[u8], found: Found) -> Result<(), Refusal> {
        match (found.part, found.place) {
            (Part::Command { letter: b'D', in_fill: false }, _) => {
                return Err(Refusal::NumberedDrawing { at: found.start });
            }
            (Part::Command { .. } | Part::Resynchronisation, _) => {
                self.screen_option = 0;
                self.corner = None;
            }
            (Part::Option { command: b'S', letter }, _) => {
                self.screen_option = letter;
                if letter == b'A' {
                    self.corner = None;
                }
            }
            (Part::Extent | Part::PixelVector, Place::Command(Some(b'S'))) => {
                return Err(Refusal::Scroll { at: found.start });
            }
            (Part::Extent, Place::Options(b'S')) if self.screen_option == b'A' => self.corner(input, &found)?,
            _ => {}
        }
        Ok(())
    }

    /// One corner of `S(A[x1,y1][x2,y2])`, taken as the renderer takes it
    /// (`machine/screen.rs`, `addressing_corner`): both values of each
    /// corner, as written.
    fn corner(&mut self, input: &[u8], found: &Found) -> Result<(), Refusal> {
        let Some((Some(x), Some(y))) = found.extent.map(|extent| (extent.x, extent.y)) else {
            self.corner = None;
            return Ok(());
        };
        let corner = Corner { point: Point::new(x.value, y.value), start: found.start, end: found.end };
        let Some(first) = self.corner.take() else {
            self.corner = Some(corner);
            return Ok(());
        };
        if Addressing::on_screen(first.point, corner.point, VT340_LAST).is_none() {
            // Corners that span nothing: the renderer ignores the command.
            return Ok(());
        }
        if (first.point, corner.point) == (CONVERSION_TOP_LEFT, CONVERSION_BOTTOM_RIGHT) {
            return Err(Refusal::Converted { at: first.start });
        }
        let refused = Refusal::Addressing { at: first.start };
        let (top_left, bottom_right) = compose(first.point, corner.point).ok_or(refused)?;
        for (written, point) in [(first, top_left), (corner, bottom_right)] {
            let bytes = input.get(written.start..written.end).ok_or(refused)?;
            let whole = bytes.first() == Some(&b'[') && bytes.last() == Some(&b']');
            if !whole || bytes.iter().any(|byte| FRAMING.contains(byte)) {
                return Err(refused);
            }
            let mut text = String::new();
            push_corner(&mut text, point);
            self.edits.push(Edit { start: written.start, end: written.end, bytes: text.into_bytes() });
        }
        Ok(())
    }

    /// The scan ends: the edits, unless the clear would be swallowed.
    fn done(self, insert: usize, clear_at: usize) -> Result<Scan, Refusal> {
        if self.reader.unfinished() {
            return Err(Refusal::Unfinished);
        }
        Ok(Scan { insert, clear_at, edits: self.edits })
    }
}

/// Whether a part of a macrograph's body sets display addressing or
/// scrolls.
fn changes_screen(found: &Found) -> bool {
    matches!(
        (found.part, found.place),
        (Part::Option { command: b'S', letter: b'A' }, _)
            | (Part::Extent | Part::PixelVector, Place::Command(Some(b'S')))
    )
}

#[cfg(test)]
mod tests;
