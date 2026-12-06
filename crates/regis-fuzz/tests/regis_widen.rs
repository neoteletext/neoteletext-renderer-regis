//! The fuzz target `regis_widen` (DEC-7792 items 3 to 6; TODO-7793): any
//! stream, framed or bare, given to the converter of pictures drawn for
//! the VT340's 800 by 480 screen. Nothing panics; a stream converted draws
//! on the 960 by 540 screen within the work limit with both side bands
//! wholly the band colour; converting the result again is refused as
//! already converted; and a stream refused for scrolling or a numbered
//! drawing holds one.
//!
//! [`target`] takes one input's bytes. It is run first on every input
//! kept in `corpus/regis_widen/`, where each input that ever found a fault
//! is kept, and then on inputs a property-testing library makes (DEC-6603),
//! new ones on every run. An input that fails is reduced to the least
//! that still fails and written into the corpus folder, to be committed
//! with the fix.

use std::path::{Path, PathBuf};

use proptest::collection::vec;
use proptest::prelude::any;
use proptest::test_runner::{Config, TestError, TestRunner};
use regis::widen::{BAND_WIDTH, Refusal, convert};
use regis::{Event, Font, SCREEN_HEIGHT, SCREEN_WIDTH, Screen, Terminal};

/// A terminal with the shipped font.
fn terminal() -> Terminal {
    let mut terminal = Terminal::new();
    terminal.set_font(Font::parse(regis_fonts::VT340).unwrap());
    terminal
}

/// The pieces a stream is made of, so that inputs reach what the
/// converter reads (addressing, erases, backgrounds, macrographs, scrolls,
/// numbered drawings, framing, open strings) and drawing past the old
/// screen's edges, and not only refusals.
const PIECES: &[&[u8]] = &[
    b"S(A[0,0][799,479])",
    b"S(A[-27,0][825,479])",
    b"S(A[0,0][399,239])",
    b"S(A[0,479][799,0])",
    b"S(A[0,0][3,2])",
    b"S(A[10,10])",
    b"S(I3)",
    b"S(I(R))",
    b"S(E)",
    b"S(P1)",
    b"S[10,10]",
    b"S1",
    b"W(I1)",
    b"W(F3)",
    b"W(C)",
    b"P[0,0]",
    b"P[790,470]",
    b"V[825,479]",
    b"V[+40,+40]",
    b"F(V[800,0][800,479][0,479])",
    b"C[+50]",
    b"T'Hi'",
    b"T(S2)",
    b"'",
    b"@:AP[5,5]V[810,5]@;",
    b"@:BS(A[0,0][9,9])@;",
    b"@A",
    b"@:C",
    b"@;",
    b"D(B1)",
    b"D(E)",
    b";",
    b"(",
    b")",
    b"[",
    b"]",
    b"\x1bPp",
    b"\x1bP1p",
    b"\x1bPq",
    b"\x1b\\",
    b"x",
];

/// The band pixels of the displayed page that are not `colour`.
fn band_pixels_off(screen: &Screen, colour: u8) -> usize {
    let page = screen.displayed();
    (0..BAND_WIDTH)
        .chain(SCREEN_WIDTH - BAND_WIDTH..SCREEN_WIDTH)
        .flat_map(|x| (0..SCREEN_HEIGHT).map(move |y| (x, y)))
        .filter(|(x, y)| page.pixel(*x, *y) != Some(colour))
        .count()
}

/// The fuzz target: one input. It panics when the property fails.
fn target(input: &[u8]) {
    let Some((&first, rest)) = input.split_first() else { return };
    let mut stream: Vec<u8> = if first % 2 == 1 { b"\x1bPp".to_vec() } else { Vec::new() };
    for &index in rest {
        stream.extend_from_slice(PIECES[usize::from(index) % PIECES.len()]);
    }
    match convert(&stream, usize::MAX, &terminal) {
        Ok(widened) => {
            let mut drawing = terminal();
            let mut screen = Screen::new();
            let framed = regis::widen::is_framed(&widened.bytes);
            let mut events = if framed {
                drawing.feed(&mut screen, &widened.bytes)
            } else {
                drawing.feed_regis(&mut screen, &widened.bytes)
            };
            events.extend(drawing.finish(&mut screen));
            assert!(!events.contains(&Event::LimitReached), "a converted stream is stopped at the work limit");
            assert_eq!(band_pixels_off(&screen, widened.band_colour), 0, "the bands are not clear");
            assert!(
                matches!(convert(&widened.bytes, usize::MAX, &terminal), Err(Refusal::Converted { .. })),
                "a converted stream is converted again"
            );
        }
        Err(Refusal::Scroll { at }) => assert!(matches!(stream.get(at), Some(b'[' | b'1'))),
        Err(Refusal::NumberedDrawing { at }) => assert_eq!(stream.get(at), Some(&b'D')),
        Err(_) => {}
    }
}

/// Where the kept inputs are.
fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/regis_widen")
}

/// The 64-bit FNV-1a hash (Fowler, Noll and Vo; the constants are the
/// algorithm's): it names a kept input by its contents.
fn fnv(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01B3;
    bytes.iter().fold(OFFSET_BASIS, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME))
}

/// The most attempts made at reducing an input that fails, as for
/// `regis_animation`.
const MAX_REDUCTIONS: u32 = 20_000;

/// Runs the target on `cases` inputs of at most `length` bytes, made
/// anew on every run. An input that fails is reduced, kept in the corpus
/// folder and reported.
fn search(cases: u32, length: usize) {
    let config = Config { cases, failure_persistence: None, max_shrink_iters: MAX_REDUCTIONS, ..Config::default() };
    let mut runner = TestRunner::new(config);
    let result = runner.run(&vec(any::<u8>(), 0..=length), |input| {
        target(&input);
        Ok(())
    });
    match result {
        Ok(()) => {}
        Err(TestError::Fail(reason, input)) => {
            let kept = corpus().join(format!("found-{:016x}", fnv(&input)));
            std::fs::write(&kept, &input).unwrap();
            panic!(
                "an input of {} bytes fails: {reason}\nit is kept as {}: commit it with the fix",
                input.len(),
                kept.display()
            );
        }
        Err(TestError::Abort(reason)) => panic!("the search stopped: {reason}"),
    }
}

/// The inputs of a run of the push gate, and their longest: each input
/// draws two or three whole pictures, so fewer than the other targets.
const QUICK: (u32, usize) = (48, 60);
/// The inputs of a longer run, by hand, and their longest.
const LONG: (u32, usize) = (4000, 200);

#[test]
fn every_kept_input_is_replayed() {
    let mut names: Vec<_> = std::fs::read_dir(corpus()).unwrap().map(|entry| entry.unwrap().path()).collect();
    names.sort();
    assert!(!names.is_empty(), "the kept inputs are missing");
    for name in names {
        target(&std::fs::read(name).unwrap());
    }
}

#[test]
fn generated_inputs_hold_the_property() {
    search(QUICK.0, QUICK.1);
}

#[test]
#[ignore = "a long run, by hand: cargo test -p regis-fuzz --test regis_widen --release -- --ignored"]
fn generated_inputs_hold_the_property_at_length() {
    search(LONG.0, LONG.1);
}
