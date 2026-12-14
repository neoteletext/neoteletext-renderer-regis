//! The measurement the work weights of `regis::limits` are derived from:
//! how long each kind of drawing takes for each thing it is charged for,
//! on the machine it runs on (TODO-8205, DEC-8220). Run by hand on oldvga,
//! the reference machine of REQ-7743:
//!
//! `cargo test --release -p regis --test work_calibration -- --ignored --nocapture`
//!
//! Each picture is made of one kind of drawing, large enough that reading
//! its bytes is a small part of its time; that part is taken out using the
//! time a picture of moves alone takes a byte. Each picture is drawn
//! several times on a fresh terminal and the fastest time kept, so that
//! another program running on the machine counts as little as it can.
//! Each picture fits the drawing allowance of its bytes, so none is cut
//! short.
//!
//! Each line gives the time of the picture's item (a pixel, a degree, a
//! character) and the time of a work unit as the weights charge it, which
//! is about a nanosecond for every kind if the weights are right.

mod common;

use std::fmt::Write as _;
use std::time::Instant;

use regis::limits::{
    ARC_CHORD_COST, ARC_STEP_COST, BLANK_WRITING_CELL_PIXEL_COST, CELL_PIXEL_COST, CHARACTER_COST, CURVE_PIECE_COST,
    DRAWING_BYTE_COST, DRAWING_VISIT_COST, ERASE_COST, EXPANSION_COST, FILL_COST, FILL_EDGE_TEST_COST,
    FILL_OUTLINE_PIXEL_COST, FILL_PIXEL_COST, POINT_COST, SCROLL_PIXEL_COST, SHADE_PIXEL_COST, SHADE_TILE_PIXEL_COST,
};
use regis::{Picture, Screen};

/// Times each picture is drawn; the fastest is kept.
const RUNS: u32 = 9;
/// How long the processor is kept busy before anything is timed: the
/// first picture timed on a resting oldvga took twice as long as the same
/// picture after it.
const WARM_MILLISECONDS: u128 = 1_500;
/// The screen, in pixels (default addressing is one unit a pixel).
const WIDTH: i32 = 960;
const HEIGHT: i32 = 540;
/// The pixels of the screen.
const PAGE_PIXELS: u64 = 960 * 540;
/// The degrees of a circle.
const CIRCLE_DEGREES: u64 = 360;
/// The fewest pieces an interpolated span is drawn in, and the pixels of
/// span each further piece is for (`raster/spline.rs`, `span_pieces`).
const MIN_PIECES: i32 = 4;
const PIXELS_PER_PIECE: i32 = 6;
/// The characters of each string of [`text`].
const STRING: &str = "ABCDEFGHIJKLMNOP";
/// Small fills measured, enough for a measurable time within a stream's
/// allowance.
const SMALL_FILLS: u64 = 20_000;

/// A small generator of the same numbers every run.
struct Numbers(u64);

impl Numbers {
    /// A number from 0 to `below` − 1.
    fn below(&mut self, below: i32) -> i32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        i32::try_from((self.0 >> 33) % u64::try_from(below).unwrap()).unwrap()
    }
}

/// What one picture cost.
#[derive(Clone, Copy)]
struct Cost {
    nanoseconds: f64,
    units: u64,
    bytes: usize,
}

#[allow(clippy::cast_precision_loss, reason = "a measurement, printed: well below 2^52")]
fn float(value: impl Into<u128>) -> f64 {
    value.into() as f64
}

/// Feeds a stream to a fresh terminal, the fastest of [`RUNS`].
fn stream(commands: &str) -> Cost {
    let mut best = u128::MAX;
    let mut units = 0;
    for _ in 0..RUNS {
        let mut terminal = common::terminal();
        let mut screen = Screen::new();
        let started = Instant::now();
        let events = terminal.feed_regis(&mut screen, commands.as_bytes());
        let _ = terminal.finish(&mut screen);
        best = best.min(started.elapsed().as_nanos());
        assert!(
            !events.contains(&regis::Event::LimitReached),
            "the picture must be drawn whole to be measured: {} units of {} bytes",
            terminal.base_work(),
            commands.len()
        );
        units = terminal.base_work();
    }
    Cost { nanoseconds: float(best), units, bytes: commands.len() }
}

/// Repaints whole what a terminal holds, the fastest of [`RUNS`].
fn compose(terminal: &mut regis::Terminal, screen: &Screen) -> (f64, u64) {
    let mut best = u128::MAX;
    let mut units = 0;
    for _ in 0..RUNS {
        let mut picture = Picture::new();
        let started = Instant::now();
        terminal.compose(screen, &mut picture);
        best = best.min(started.elapsed().as_nanos());
        units = picture.work();
    }
    (float(best), units)
}

/// Makes `contents` numbered drawing 1 and repaints it whole.
fn repaint(contents: &str) -> Cost {
    let mut terminal = common::terminal();
    let mut screen = Screen::new();
    let events = terminal.feed_regis(&mut screen, format!("D(B1){contents}D(E)D(C)").as_bytes());
    assert!(events.contains(&regis::Event::Committed(1)), "{events:?}");
    let (nanoseconds, units) = compose(&mut terminal, &screen);
    Cost { nanoseconds, units, bytes: contents.len() }
}

/// Random moves: reading alone.
fn moves(numbers: &mut Numbers, count: usize) -> String {
    let mut text = String::new();
    for _ in 0..count {
        write!(text, "P[{},{}]", numbers.below(WIDTH), numbers.below(HEIGHT)).unwrap();
    }
    text
}

/// Lines between random points of the screen.
fn lines(numbers: &mut Numbers, count: usize, pattern: &str) -> String {
    let mut text = format!("W(I7{pattern})");
    for _ in 0..count {
        let (a, b, c, d) = (numbers.below(WIDTH), numbers.below(HEIGHT), numbers.below(WIDTH), numbers.below(HEIGHT));
        write!(text, "P[{a},{b}]V[{c},{d}]").unwrap();
    }
    text
}

/// Lines the height of the screen.
fn vertical_lines(numbers: &mut Numbers, count: usize) -> String {
    let mut text = String::from("W(I7)");
    for _ in 0..count {
        let x = numbers.below(WIDTH);
        write!(text, "P[{x},0]V[{x},{}]", HEIGHT - 1).unwrap();
    }
    text
}

/// Lines after `controls`: shaded to a reference line, or not.
fn shading(numbers: &mut Numbers, count: usize, controls: &str) -> String {
    let mut text = String::from(controls);
    for _ in 0..count {
        let (a, b, c, d) = (numbers.below(WIDTH), numbers.below(HEIGHT), numbers.below(WIDTH), numbers.below(HEIGHT));
        write!(text, "P[{a},{b}]V[{c},{d}]").unwrap();
    }
    text
}

/// Circles of a radius from `least` to `most` at random places.
fn circles(numbers: &mut Numbers, count: usize, least: i32, most: i32) -> String {
    let mut text = String::from("W(I7)");
    for _ in 0..count {
        let radius = least + numbers.below(most - least + 1);
        write!(text, "P[{},{}]C[+{radius}]", numbers.below(WIDTH), numbers.below(HEIGHT)).unwrap();
    }
    text
}

/// Open curves of `points` points, each `reach` pixels or so from the
/// last, and the pieces their spans take: a span is drawn between the
/// middle two of each four points.
fn curves(numbers: &mut Numbers, count: usize, points: usize, reach: i32) -> (String, u64) {
    let mut text = String::from("W(I7)");
    let mut pieces = 0;
    for _ in 0..count {
        let mut at = (numbers.below(WIDTH - 2 * reach) + reach, numbers.below(HEIGHT - 2 * reach) + reach);
        write!(text, "P[{},{}]C(S)", at.0, at.1).unwrap();
        let mut placed = vec![at];
        for _ in 0..points {
            let next = (
                (at.0 + numbers.below(2 * reach + 1) - reach).clamp(0, WIDTH - 1),
                (at.1 + numbers.below(2 * reach + 1) - reach).clamp(0, HEIGHT - 1),
            );
            write!(text, "[{},{}]", next.0, next.1).unwrap();
            placed.push(next);
            at = next;
        }
        text.push_str("(E)");
        for window in placed.windows(4) {
            let span = (window[2].0 - window[1].0).abs().max((window[2].1 - window[1].1).abs());
            pieces += u64::try_from((span / PIXELS_PER_PIECE).max(MIN_PIECES)).unwrap();
        }
    }
    (text, pieces)
}

/// Strings of [`STRING`] at `size`, written in `mode`.
fn text(numbers: &mut Numbers, count: usize, size: i32, mode: &str) -> String {
    let mut text = format!("W(I7,{mode})");
    for _ in 0..count {
        write!(text, "P[{},{}]T(S{size})'{STRING}'", numbers.below(WIDTH / 2), numbers.below(HEIGHT / 2)).unwrap();
    }
    text
}

/// What a set of filled polygons is charged for: the pixels of their
/// boxes, their corners times the rows of their boxes, and the crossings
/// of their edges with the rows.
#[derive(Default)]
struct Fills {
    text: String,
    box_pixels: u64,
    corner_rows: u64,
    crossings: u64,
    outline: u64,
}

impl Fills {
    fn add(&mut self, points: &[(i32, i32)]) {
        write!(self.text, "F(P[{},{}]V(B)", points[0].0, points[0].1).unwrap();
        for point in &points[1..] {
            write!(self.text, "[{},{}]", point.0, point.1).unwrap();
        }
        self.text.push_str("(E))");
        let (xs, ys) = (points.iter().map(|point| point.0), points.iter().map(|point| point.1));
        let width = u64::try_from(xs.clone().max().unwrap() - xs.min().unwrap() + 1).unwrap();
        let height = u64::try_from(ys.clone().max().unwrap() - ys.min().unwrap() + 1).unwrap();
        self.box_pixels += width * height;
        self.corner_rows += height * u64::try_from(points.len()).unwrap();
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            self.crossings += u64::from((a.1 - b.1).unsigned_abs());
            self.outline += u64::from((a.0 - b.0).unsigned_abs().max((a.1 - b.1).unsigned_abs()));
        }
    }
}

/// Filled stars of `corners` corners about random centres, `radius`
/// pixels out, every other corner halfway in.
fn stars(numbers: &mut Numbers, count: usize, corners: usize, radius: i32) -> Fills {
    let mut fills = Fills { text: String::from("W(I7)"), ..Fills::default() };
    for _ in 0..count {
        let centre = (numbers.below(WIDTH - 2 * radius) + radius, numbers.below(HEIGHT - 2 * radius) + radius);
        let points: Vec<(i32, i32)> = (0..corners)
            .map(|index| corner(centre, index, corners, if index % 2 == 0 { radius } else { radius / 2 }))
            .collect();
        fills.add(&points);
    }
    fills
}

/// Filled triangles three pixels high whose far corner is `reach` pixels
/// off the screen: their outline is long, their box small.
fn slivers(numbers: &mut Numbers, count: usize, reach: i32) -> Fills {
    let mut fills = Fills { text: String::from("W(I7)"), ..Fills::default() };
    for _ in 0..count {
        let (x, y) = (numbers.below(WIDTH), numbers.below(HEIGHT - 2));
        fills.add(&[(x, y), (WIDTH + reach, y + 1), (x, y + 2)]);
    }
    fills
}

/// Filled combs of `corners` corners across the screen, `height` pixels
/// high: every row crosses every tooth, the most crossings a row can have.
fn combs(count: usize, corners: i32, height: i32) -> Fills {
    let mut fills = Fills { text: String::from("W(I7)"), ..Fills::default() };
    let step = (WIDTH - 1) / (corners / 2);
    for _ in 0..count {
        let points: Vec<(i32, i32)> =
            (0..corners).map(|index| (index / 2 * step + index % 2 * step / 2, (index % 2) * (height - 1))).collect();
        fills.add(&points);
    }
    fills
}

/// The `index`th of `corners` points `reach` from `centre`, in whole
/// pixels.
fn corner(centre: (i32, i32), index: usize, corners: usize, reach: i32) -> (i32, i32) {
    let angle = std::f64::consts::TAU * float(u64::try_from(index).unwrap()) / float(u64::try_from(corners).unwrap());
    #[allow(clippy::cast_possible_truncation, reason = "within the screen")]
    let offset = ((f64::from(reach) * angle.cos()).round() as i32, (f64::from(reach) * angle.sin()).round() as i32);
    (centre.0 + offset.0, centre.1 + offset.1)
}

/// Prints one line of the table: the picture's time less `known`
/// nanoseconds already accounted for and less its reading at `reading` a
/// byte, over `items`; and its whole time over its work units. Gives the
/// time of an item.
fn report(name: &str, cost: Cost, reading: f64, known: f64, items: u64, item: &str) -> f64 {
    let drawing = (cost.nanoseconds - known - float(u64::try_from(cost.bytes).unwrap()) * reading).max(0.0);
    let per_item = drawing / float(items.max(1));
    println!(
        "{name:<38} {:>8} bytes {:>11} units {:>8.2} ms {:>6.2} ns a unit {per_item:>10.2} ns a {item}",
        cost.bytes,
        cost.units,
        cost.nanoseconds / 1e6,
        cost.nanoseconds / float(cost.units.max(1)),
    );
    per_item
}

#[test]
#[ignore = "a measurement, not a check: run by hand on oldvga with --release, --ignored and --nocapture (TODO-8205)"]
#[allow(clippy::too_many_lines, reason = "one table, a picture a few lines")]
fn the_time_each_kind_of_drawing_takes_for_what_it_is_charged() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let warm = Instant::now();
    while warm.elapsed().as_millis() < WARM_MILLISECONDS {
        let _ = stream(&lines(&mut numbers, 300, ""));
    }

    let read = stream(&moves(&mut numbers, 40_000));
    let reading = read.nanoseconds / float(u64::try_from(read.bytes).unwrap());
    println!("reading moves: {reading:.2} ns a byte ({} bytes, {:.2} ms)", read.bytes, read.nanoseconds / 1e6);

    let cost = stream(&lines(&mut numbers, 3_000, ""));
    let point = report("lines, random", cost, reading, 0.0, cost.units / POINT_COST, "pixel");
    let cost = stream(&lines(&mut numbers, 3_000, ",P4M3"));
    report("lines, random, patterned", cost, reading, 0.0, cost.units / POINT_COST, "pixel");
    let cost = stream(&vertical_lines(&mut numbers, 3_000));
    report("lines, vertical", cost, reading, 0.0, cost.units / POINT_COST, "pixel");
    // Shading pays for each point of its line and each pixel shaded.
    let seed = numbers.0;
    let points = stream(&shading(&mut numbers, 30, "W(I7)")).units / POINT_COST;
    numbers.0 = seed;
    let cost = stream(&shading(&mut numbers, 30, &format!("W(I7,S[,{}])", HEIGHT / 2)));
    let shaded = (cost.units - points * POINT_COST) / SHADE_PIXEL_COST;
    report("lines shaded to a line", cost, reading, float(points) * point, shaded, "pixel shaded");
    let seed = numbers.0;
    let points = stream(&shading(&mut numbers, 15, "W(I7)")).units / POINT_COST;
    numbers.0 = seed;
    let cost = stream(&shading(&mut numbers, 15, &format!("T(S1)W(I7,S'X'[,{}])", HEIGHT / 2)));
    let shaded = (cost.units - points * POINT_COST) / SHADE_TILE_PIXEL_COST;
    report("lines shaded with a character", cost, reading, float(points) * point, shaded, "pixel shaded");

    // An arc pays for its degrees, then for its chords and their points.
    // The chords of the smallest circles are a pixel or none, so their
    // time is mostly the degrees'; a circle of a radius of 150 or more has
    // a chord for each degree.
    let count = 1_500;
    let cost = stream(&circles(&mut numbers, count, 1, 2));
    let degrees = u64::try_from(count).unwrap() * CIRCLE_DEGREES;
    let rest = cost.units - ARC_STEP_COST * degrees;
    let degree = report("circles of radius 1 to 2", cost, reading, float(rest), degrees, "degree");
    let count = 400;
    let cost = stream(&circles(&mut numbers, count, 150, 260));
    let degrees = u64::try_from(count).unwrap() * CIRCLE_DEGREES;
    let pixels = (cost.units - (ARC_STEP_COST + ARC_CHORD_COST) * degrees) / POINT_COST;
    let known = float(degrees) * degree + float(pixels) * point;
    report("circles of radius 150 to 260", cost, reading, known, degrees, "chord");

    // A curve pays for its pieces, then for its points.
    let (picture, pieces) = curves(&mut numbers, 4_000, 20, 2);
    let cost = stream(&picture);
    let pixels = (cost.units - CURVE_PIECE_COST * pieces) / POINT_COST;
    let piece = report("curves, spans of 2 pixels", cost, reading, float(pixels) * point, pieces, "piece");
    let (picture, pieces) = curves(&mut numbers, 600, 12, 120);
    let cost = stream(&picture);
    let pixels = (cost.units - CURVE_PIECE_COST * pieces) / POINT_COST;
    report("curves, spans of up to 120 pixels", cost, reading, float(pieces) * piece, pixels, "pixel");

    // A character pays for itself and for each pixel of its cell.
    for (size, mode) in [(1, "V"), (2, "V"), (3, "V"), (6, "V"), (1, "R"), (3, "R"), (6, "R"), (12, "R")] {
        // About as many pixels at each size, at most 200 strings.
        let count = usize::try_from(800 / (size * size)).unwrap().min(200);
        let cost = stream(&text(&mut numbers, count, size, mode));
        let characters = u64::try_from(count * STRING.len()).unwrap();
        let pixel_cost = if mode == "V" { CELL_PIXEL_COST } else { BLANK_WRITING_CELL_PIXEL_COST };
        let cell = (cost.units - CHARACTER_COST * characters) / pixel_cost / characters;
        report(
            &format!("characters at S{size}, writing {mode}, cell {cell}"),
            cost,
            reading,
            0.0,
            characters,
            "character",
        );
    }

    // A fill pays for the pixels of its box, its corners on each row, the
    // crossings of its edges with the rows, and the outline's pixels.
    let fills = stars(&mut numbers, 150, 4, 120);
    let cost = stream(&fills.text);
    let pixel = report("fills, 4 corners, 240 pixels across", cost, reading, 0.0, fills.box_pixels, "box pixel");
    // A small fill's time is mostly its setting up, which its pixels,
    // edges and crossings do not count.
    let mut small = String::from("W(I7)");
    for _ in 0..SMALL_FILLS {
        write!(small, "F(V[{},{}][+3][,+1][-3])", numbers.below(WIDTH - 4), numbers.below(HEIGHT - 2)).unwrap();
    }
    let cost = stream(&small);
    let counted = cost.units - SMALL_FILLS * FILL_COST;
    report("fills of 4 by 2 pixels", cost, reading, float(counted), SMALL_FILLS, "fill set up");
    let mut tiled = stars(&mut numbers, 150, 4, 120);
    tiled.text = tiled.text.replacen("W(I7)", "T(S1)W(I7,S'X')", 1);
    let cost = stream(&tiled.text);
    report("fills with a character, 4 corners", cost, reading, 0.0, tiled.box_pixels, "box pixel");
    let fills = slivers(&mut numbers, 50, 30_000);
    let cost = stream(&fills.text);
    let outline = report("fills, slivers 30,000 off the screen", cost, reading, 0.0, fills.outline, "outline pixel");
    let cost = stream(&"W(I7)F(C[+100])".repeat(50));
    let circle_box = 50 * 201 * 201;
    // The outline of a circle of radius 100 is about 630 pixels.
    let circle_outline = 50 * 630;
    let rest = cost.units - circle_box * FILL_PIXEL_COST - circle_outline * FILL_OUTLINE_PIXEL_COST;
    let known = float(circle_box) * pixel + float(circle_outline) * outline;
    let test = report("filled circles of radius 100", cost, reading, known, rest / FILL_EDGE_TEST_COST, "edge test");
    for (name, fills) in [
        ("fills, 200-corner stars", stars(&mut numbers, 150, 200, 60)),
        ("fills, 1,000-corner combs", combs(4, 1_000, 200)),
    ] {
        let cost = stream(&fills.text);
        let known = float(fills.box_pixels) * pixel + float(fills.corner_rows) * test + float(fills.outline) * outline;
        report(name, cost, reading, known, fills.crossings, "crossing");
    }

    // The whole page.
    let erases = 40;
    let cost = stream(&"S(E)".repeat(erases));
    assert_eq!(cost.units, ERASE_COST * u64::try_from(erases).unwrap());
    report("erases", cost, reading, 0.0, u64::try_from(erases).unwrap(), "erase");
    let cost = stream(&"S[+1,+1]".repeat(10));
    report("scrolls", cost, reading, 0.0, cost.units / SCROLL_PIXEL_COST, "pixel");
    println!("{:<38} ({PAGE_PIXELS} pixels a page)", "");

    // Repainting numbered drawings: their bytes read again, and each visited.
    let cost = repaint(&moves(&mut numbers, 40_000));
    report("repaint of moves", cost, 0.0, 0.0, cost.units / DRAWING_BYTE_COST, "byte");
    let cost = repaint(&lines(&mut numbers, 3_000, ""));
    report("repaint of lines", cost, 0.0, 0.0, cost.units, "unit");
    let drawings = 4_000;
    let mut many = String::new();
    for number in 1..=drawings {
        write!(many, "D(B{number})D(E)").unwrap();
    }
    let mut terminal = common::terminal();
    let mut screen = Screen::new();
    let _ = terminal.feed_regis(&mut screen, format!("{many}D(C)").as_bytes());
    let (nanoseconds, units) = compose(&mut terminal, &screen);
    assert_eq!(units, DRAWING_VISIT_COST * drawings);
    report("repaint of empty drawings", Cost { nanoseconds, units, bytes: 0 }, 0.0, 0.0, drawings, "visit");

    // Macrographs: each byte expanded.
    let body = "P[+0,+0]";
    let calls = 40_000;
    let cost = stream(&format!("@:A{body}@;{}", "@A".repeat(calls)));
    let expanded = u64::try_from(calls * body.len()).unwrap();
    assert!(cost.units >= EXPANSION_COST * expanded);
    report("macrograph expansions", cost, reading, 0.0, expanded, "byte expanded");
}
