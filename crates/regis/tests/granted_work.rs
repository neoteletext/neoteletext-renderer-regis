//! The stream's work allowance earned by time as well as by bytes
//! (`Terminal::grant_work`, `GRANTED_WORK_PER_SECOND`; the limits audit's
//! R-1, DEC-8338): a page that scrolls every tick asks for far more
//! drawing than its few bytes earn, and without an allowance earned by
//! time it stops drawing within a second.

use regis::limits::{GRANTED_WORK_PER_SECOND, SCROLL_PIXEL_COST, TICKS_PER_SECOND, WORK_CAP, WORK_PER_BYTE};
use regis::{Event, SCREEN_HEIGHT, SCREEN_WIDTH, Screen, Terminal};

/// One scroll of the page by a pixel: what a trace that scrolls sends
/// each tick.
const SCROLL: &[u8] = b"S[+1,+0]";
/// What one scroll costs: every pixel of the page moved.
const SCROLL_COST: u64 = SCREEN_WIDTH as u64 * SCREEN_HEIGHT as u64 * SCROLL_PIXEL_COST;

/// Ten seconds of ticks.
const TICKS: u64 = 10 * TICKS_PER_SECOND;

/// The first scroll the allowance cannot pay for, counting from 1, when
/// only the bytes earn: the allowance starts full at `WORK_CAP` (the
/// first scroll's bytes earn nothing above it) and each later scroll's
/// bytes earn `WORK_PER_BYTE` each.
fn first_unpaid_scroll_on_bytes_alone() -> u64 {
    let earned = WORK_PER_BYTE * SCROLL.len() as u64;
    (WORK_CAP - SCROLL_COST) / (SCROLL_COST - earned) + 2
}

/// The scroll, counting from 1, at which a limit was first reported, if
/// one was, over `TICKS` ticks of one scroll each, granting `grant(tick)`
/// before each.
fn first_limit(terminal: &mut Terminal, mut grant: impl FnMut(&mut Terminal, u64)) -> Option<u64> {
    let mut screen = Screen::new();
    for tick in 1..=TICKS {
        grant(terminal, tick);
        if terminal.feed_regis(&mut screen, SCROLL).contains(&Event::LimitReached) {
            return Some(tick);
        }
    }
    None
}

#[test]
fn a_page_scrolling_every_tick_on_its_bytes_alone_stops_drawing_within_a_second() {
    let stopped = first_limit(&mut Terminal::new(), |_, _| {});
    assert_eq!(stopped, Some(first_unpaid_scroll_on_bytes_alone()));
    assert!(first_unpaid_scroll_on_bytes_alone() < TICKS_PER_SECOND, "the stall is within a second");
}

#[test]
fn a_page_scrolling_every_tick_granted_work_by_time_keeps_drawing() {
    let mut terminal = Terminal::new();
    // Granted as a receiver grants it: a second's work spread over its
    // ticks, the remainder carried.
    let per_second = GRANTED_WORK_PER_SECOND;
    let stopped = first_limit(&mut terminal, |terminal, tick| {
        let granted = |ticks: u64| ticks * per_second / TICKS_PER_SECOND;
        grant(terminal, granted(tick) - granted(tick - 1));
    });
    assert_eq!(stopped, None, "the page stopped drawing at scroll {stopped:?}");
    assert_eq!(terminal.base_work(), TICKS * SCROLL_COST, "every scroll was drawn");
}

#[test]
fn granted_work_is_held_no_higher_than_the_allowance_at_start() {
    let mut terminal = Terminal::new();
    grant(&mut terminal, u64::MAX);
    let stopped = first_limit(&mut terminal, |_, _| {});
    assert_eq!(stopped, Some(first_unpaid_scroll_on_bytes_alone()), "a grant raised the allowance above WORK_CAP");
}

#[test]
fn a_stream_that_has_spent_its_allowance_draws_again_once_granted() {
    let mut terminal = Terminal::new();
    let mut screen = Screen::new();
    let stopped = first_limit(&mut terminal, |_, _| {});
    assert!(stopped.is_some());
    let spent = terminal.base_work();
    assert!(terminal.feed_regis(&mut screen, SCROLL).contains(&Event::LimitReached));
    grant(&mut terminal, SCROLL_COST);
    assert!(!terminal.feed_regis(&mut screen, SCROLL).contains(&Event::LimitReached));
    assert_eq!(terminal.base_work(), spent + SCROLL_COST);
}

fn grant(terminal: &mut Terminal, units: u64) {
    terminal.grant_work(units);
}
