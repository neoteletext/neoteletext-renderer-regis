//! The measurements the memory bounds raised under the limits audit are
//! set from (DEC-8338; the audit's R-2, R-9 and N-3): what a terminal
//! holds with every macrograph byte used, and with the text stack full,
//! and what four replays hold at their cap, each as the renderer reports
//! it and as the process's resident size grows. One test alone in its
//! process, so that nothing else allocates while it measures. Run by hand:
//!
//! `cargo test --release -p regis --test held_measure -- --ignored --nocapture`

#![cfg(target_os = "linux")]

use std::fmt::Write as _;

use regis::limits::{
    INTERPRETER_HEAP_BYTES, MACROGRAPHS, MAX_HELD_BYTES, MAX_MACROGRAPH_BYTES, MAX_REPLAY_HELD_BYTES, MAX_TEXT_STACK,
};
use regis::{Event, Pace, Picture, Replay, Screen, Terminal};

/// Sub-pages of ReGIS a channel's decoder keeps at once (the browser's
/// `MAX_REGIS_PAGES`).
const SUB_PAGES: usize = 4;
/// The piece a replay is pushed in: a record's data, so that its vector
/// grows by doubling as a receiver's does.
const PIECE: usize = 4096;

/// The process's resident size, from `/proc/self/status`.
fn resident_bytes() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmRSS:")).unwrap();
    let kilobytes: usize = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kilobytes * 1024
}

/// Every macrograph defined, `MAX_MACROGRAPH_BYTES` in all.
fn macrographs_full() -> String {
    let each = MAX_MACROGRAPH_BYTES / MACROGRAPHS;
    let mut stream = String::new();
    for letter in (b'A'..=b'Z').map(char::from) {
        write!(stream, "@:{letter}{}@;", "P[1,1]".repeat(each / 6)).unwrap();
    }
    stream
}

#[test]
#[ignore = "a measurement, not a check: run by hand with --release, --ignored and --nocapture (the limits audit, DEC-8338)"]
fn what_full_macrographs_a_full_text_stack_and_full_replays_hold() {
    println!(
        "MAX_MACROGRAPH_BYTES {MAX_MACROGRAPH_BYTES}, INTERPRETER_HEAP_BYTES {INTERPRETER_HEAP_BYTES}, MAX_HELD_BYTES {MAX_HELD_BYTES}"
    );

    // The macrographs full, then each called from the stream and from a
    // numbered drawing painted, so that every interpreter's copy is made.
    let stream = macrographs_full();
    let mut calls = String::from("D(B1)");
    for letter in (b'A'..=b'Z').map(char::from) {
        write!(calls, "@{letter}").unwrap();
    }
    calls.push_str("D(E)D(C)");
    let before = resident_bytes();
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let empty = terminal.held_bytes();
    assert_eq!(terminal.feed_regis(&mut screen, stream.as_bytes()), []);
    let defined = terminal.held_bytes() - empty;
    let events = terminal.feed_regis(&mut screen, calls.as_bytes());
    assert!(events.contains(&Event::Committed(1)), "{events:?}");
    let mut picture = Picture::new();
    terminal.compose(&screen, &mut picture);
    let held = terminal.held_bytes();
    let grown = resident_bytes().saturating_sub(before);
    println!(
        "macrographs full ({} bytes of definitions): {defined} held once defined; {} held after calls and a painting; resident size grew by {grown}",
        stream.len(),
        held - empty
    );
    assert!(held <= MAX_HELD_BYTES);
    drop(picture);
    drop(terminal);
    drop(screen);

    // The text stack full.
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let empty = terminal.held_bytes();
    let _ = terminal.feed_regis(&mut screen, "T(B)".repeat(MAX_TEXT_STACK).as_bytes());
    println!("text stack full ({MAX_TEXT_STACK} entries): {} held", terminal.held_bytes() - empty);
    drop(terminal);

    // Four replays at their cap, pushed in pieces.
    let before = resident_bytes();
    let mut replays: Vec<(Replay, Terminal, Screen)> = Vec::new();
    for _ in 0..SUB_PAGES {
        let mut replay = Replay::new();
        replay.set_pace(Some(Pace { bytes: 1, ticks: 1 }));
        let mut terminal = Terminal::new();
        let mut screen = Screen::new();
        let piece = [b' '; PIECE];
        while replay.held_bytes() + PIECE <= MAX_REPLAY_HELD_BYTES {
            let _ = replay.push(&mut terminal, &mut screen, &piece);
        }
        replays.push((replay, terminal, screen));
    }
    let grown = resident_bytes().saturating_sub(before);
    let held: usize = replays.iter().map(|(replay, ..)| replay.held_bytes()).sum();
    let terminals: usize = replays.iter().map(|(_, terminal, _)| terminal.held_bytes() + size_of::<Screen>()).sum();
    println!(
        "{SUB_PAGES} replays at MAX_REPLAY_HELD_BYTES {MAX_REPLAY_HELD_BYTES}: {held} held; resident size grew by {grown}, of which their terminals and screens report {terminals}"
    );
}
