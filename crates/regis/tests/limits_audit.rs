//! The bounds raised under the limits audit of 16 December 2026
//! (DEC-8338: every published limit generous and reachable, a memory
//! bound sized for machines with gigabytes): what a page can now do that
//! the old bounds stopped. The figures each was set from are beside the
//! constants in `regis::limits`.

use std::fmt::Write as _;

use regis::{Screen, Terminal};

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
