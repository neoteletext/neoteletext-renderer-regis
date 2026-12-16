//! The measurement `MAX_WATCHED_PAINTINGS` is set from (the limits audit's
//! R-3, DEC-8338): what watching drawings for their painting finishing
//! costs a receiver at each tick, at its worst. Run by hand with
//!
//! `cargo test --release -p regis --test watch_cost -- --ignored --nocapture`
//!
//! The worst case: every watched drawing sits at the bottom of the
//! deepest chain of parents the commit accepts, and the drawing at the
//! top of the chain is being painted gradually, so that at every tick
//! each watched drawing's episode is open and deciding whether it is
//! whole walks the whole chain before finding it is not.

use std::fmt::Write as _;
use std::time::Instant;

use regis::limits::{MAX_DRAWING_DEPTH, MAX_WATCHED_PAINTINGS};
use regis::{Event, Screen, Terminal};

/// Ticks timed for each count; the top drawing is still being painted
/// after them (a line of 600 pixels at `T1`, 100 pixels a second, takes
/// 360 ticks).
const TICKS: u32 = 300;
/// Runs of each count; the fastest is kept.
const RUNS: u32 = 5;

/// A terminal whose drawings 2 to `depth` form a chain below drawing 1,
/// which is being painted slowly, with `watched` drawings below the
/// chain's bottom, all watched.
fn chained(depth: u16, watched: u16) -> (Terminal, Vec<u16>) {
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let mut stream = String::from("D(B1)P[0,0]V[599,0]D(E)D(S1(T1),");
    for number in 2..=depth {
        write!(stream, "S{number}(P{}),", number - 1).unwrap();
    }
    let numbers: Vec<u16> = (depth + 1..=depth + watched).collect();
    for number in &numbers {
        write!(stream, "S{number}(P{depth}),").unwrap();
    }
    stream.push_str("C)");
    let events = terminal.feed_regis(&mut screen, stream.as_bytes());
    assert_eq!(events, [Event::Committed(1)], "the scene was refused");
    (terminal, numbers)
}

/// The fastest time of `TICKS` single ticks, in nanoseconds a tick.
fn per_tick(depth: u16, watched: u16) -> f64 {
    let mut fastest = u128::MAX;
    for _ in 0..RUNS {
        let (mut terminal, numbers) = chained(depth, watched);
        assert!(terminal.watch_painted(&numbers));
        let started = Instant::now();
        for _ in 0..TICKS {
            let _ = terminal.advance_ticks(1);
        }
        fastest = fastest.min(started.elapsed().as_nanos());
        assert!(terminal.take_painted().is_empty(), "a watched drawing finished: the case is not the worst");
    }
    #[allow(clippy::cast_precision_loss, reason = "a measurement printed to a person")]
    let nanoseconds = fastest as f64 / f64::from(TICKS);
    nanoseconds
}

#[test]
#[ignore = "a measurement, not a check: run by hand with --release, --ignored and --nocapture (the limits audit's R-3)"]
fn the_time_watching_drawings_costs_a_tick_at_worst() {
    let depth = u16::try_from(MAX_DRAWING_DEPTH).unwrap() - 1;
    let unwatched = per_tick(depth, 0);
    println!("a tick with nothing watched: {unwatched:.0} ns");
    let most = u16::try_from(MAX_WATCHED_PAINTINGS).unwrap();
    for watched in [1, 32, most / 4, most].into_iter().filter(|count| *count <= most) {
        let tick = per_tick(depth, watched);
        let each = (tick - unwatched) / f64::from(watched);
        println!(
            "{watched} watched at the bottom of a chain of {depth}: {tick:.0} ns a tick, {each:.0} ns a tick for each, {:.3} ms a tick in all",
            (tick - unwatched) / 1e6
        );
    }
}
