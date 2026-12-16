//! The bounds raised under the limits audit of 16 December 2026
//! (DEC-8338: every published limit generous and reachable, a memory
//! bound sized for machines with gigabytes): what a page can now do that
//! the old bounds stopped. The figures each was set from are beside the
//! constants in `regis::limits`.

mod common;

use std::fmt::Write as _;

use regis::{Pace, Replay, Screen, Terminal};

/// A picture's whole stream: the engine's `MAX_PICTURE_STREAM_BYTES`.
const PICTURE_STREAM_BYTES: usize = 1024 * 1024;

/// The audit's R-2: macrographs hold a picture's whole stream (16,384
/// bytes in all before).
#[test]
fn a_macrograph_as_long_as_a_pictures_whole_stream_is_kept_and_drawn() {
    // A macrograph of a picture's whole stream less its own framing,
    // ending in a line, so that calling it draws.
    let line = "P[100,100]V[200,100]";
    let body = format!("{}{line}", "P[1,1]".repeat((PICTURE_STREAM_BYTES - line.len()) / 6));
    let drawn = common::draw(&format!("@:A{body}@;R(M(=))@A"));
    let free = PICTURE_STREAM_BYTES - body.len();
    assert_eq!(drawn.replies(), [format!("\"{free},{PICTURE_STREAM_BYTES}\"\r")], "the definition was not kept");
    assert_ne!(drawn.at(150, 100), 0, "calling it drew nothing");
}

/// The audit's R-9: `T(B)` saves 1,000 levels deep (16 before, past which
/// a `T(B)` saved nothing and its `T(E)` restored an older level).
#[test]
fn text_controls_saved_a_thousand_deep_are_restored_level_by_level() {
    const LEVELS: usize = 1000;
    // Size 2 before the first save; 3 set after it, then 1 after every
    // other: 999 restores unwind to what the second save kept, size 3.
    let mut stream = String::from("T(S2)");
    for level in 1..=LEVELS {
        write!(stream, "T(B)T(S{})", if level == 1 { 3 } else { 1 }).unwrap();
    }
    stream.push_str(&"T(E)".repeat(LEVELS - 1));
    stream.push_str("P[100,100]T'A'");
    let unwound = common::draw(&stream);
    let at_size_three = common::draw("T(S3)P[100,100]T'A'");
    let same = unwound.screen.displayed().pixels() == at_size_three.screen.displayed().pixels();
    assert!(same, "the text was not drawn at the size the second save kept");
}

/// The audit's R-3: a page watches 1,024 drawings for their painting
/// finishing (32 before).
#[test]
fn a_thousand_and_twenty_four_drawings_are_watched() {
    let mut terminal = Terminal::new();
    let numbers: Vec<u16> = (1..=1024).collect();
    assert!(terminal.watch_painted(&numbers));
    let mut stream = String::from("D(");
    for number in &numbers {
        write!(stream, "S{number}(X1),").unwrap();
    }
    stream.push_str("C)");
    let _ = terminal.feed_regis(&mut Screen::new(), stream.as_bytes());
    assert_eq!(terminal.take_painted(), numbers);
}

/// The audit's N-3: a replay paces a picture's whole stream (past 256 KiB
/// it fed everything at once before).
#[test]
fn a_replay_paces_a_pictures_whole_stream() {
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let mut replay = Replay::new();
    replay.set_pace(Some(Pace { bytes: 1, ticks: 1 }));
    let stream = vec![b' '; PICTURE_STREAM_BYTES];
    for piece in stream.chunks(4096) {
        let _ = replay.push(&mut terminal, &mut screen, piece);
    }
    assert_eq!(replay.held_bytes(), PICTURE_STREAM_BYTES, "the pacing ended");
    assert!(replay.ticks_to_next().is_some());
}
