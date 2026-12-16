//! The paintings a receiver watches: the numbered drawings whose becoming
//! whole it is told of, so that a page's rule table can act when a
//! drawing has finished painting (DEC-7031 item 2; REQ-7026).
//!
//! Each watched drawing has an episode, open from the moment its painting
//! is owed (it is newly watched, new, redefined, given another rate in
//! force, shown, or under a drawing whose painting starts) until the
//! drawing is next whole, when it is reported once. Only watched drawings
//! are reported, so that a scene of thousands of drawings cannot flood
//! the receiver with reports nobody asked for.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::Scene;
use super::animation::Rated;
use crate::limits::{MAX_DRAWING_DEPTH, MAX_WATCHED_PAINTINGS};

/// What is kept for one watched drawing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Watch {
    /// An episode is open: the drawing is reported when it is next whole.
    pub(super) open: bool,
    /// It became whole and the receiver has not yet been told. Kept apart
    /// from `open`, so that a drawing that finishes and whose painting is
    /// owed again before the receiver asks is reported for both.
    finished: bool,
}

/// The watched drawings, in order of number. A list and not a map: it is
/// short, and an empty list holds nothing, where a map's accounting must
/// allow for a root node in every terminal and validator, watching or
/// not (SOLVEDSECURITYISSUES 015 counts what each reader holds).
pub(super) type Watched = Vec<(u16, Watch)>;

/// The record kept for a drawing, if it is watched.
pub(super) fn find(watched: &mut Watched, number: u16) -> Option<&mut Watch> {
    let at = watched.binary_search_by_key(&number, |(watched, _)| *watched).ok()?;
    watched.get_mut(at).map(|(_, watch)| watch)
}

impl Scene {
    /// Replaces the watched drawings. A drawing not watched before has an
    /// episode opened; one watched before keeps its episode and any report
    /// not yet taken. False, with nothing changed, when more than
    /// [`MAX_WATCHED_PAINTINGS`] different numbers are named.
    pub(crate) fn watch_painted(&mut self, numbers: &[u16]) -> bool {
        // The caller's list may be of any length: no more room is made
        // than the cap, and it is refused as soon as it is one too many.
        let mut watched = Watched::with_capacity(numbers.len().min(MAX_WATCHED_PAINTINGS));
        for number in numbers {
            let Err(at) = watched.binary_search_by_key(number, |(watched, _)| *watched) else { continue };
            if watched.len() >= MAX_WATCHED_PAINTINGS {
                return false;
            }
            let watch = find(&mut self.watched, *number).map_or(Watch { open: true, finished: false }, |watch| *watch);
            watched.insert(at, (*number, watch));
        }
        self.watched = watched;
        true
    }

    /// The watched drawings that became whole since the last call, in
    /// order of number.
    pub(crate) fn take_painted(&mut self) -> Vec<u16> {
        let taken = |(number, watch): &mut (u16, Watch)| core::mem::take(&mut watch.finished).then_some(*number);
        self.watched.iter_mut().filter_map(taken).collect()
    }

    /// The watched drawings as they stand, in order of number, before a
    /// commit or a change of the default rate.
    pub(super) fn watched_standing(&self) -> Vec<Rated> {
        let mut chains = Chains::default();
        let mut standing = |(number, _): &(u16, Watch)| {
            let drawing = self.committed.get(*number)?;
            Some(self.standing(*number, drawing, chains.of(self, *number).shown))
        };
        self.watched.iter().filter_map(&mut standing).collect()
    }

    /// After a commit or a change of the default rate: a watched drawing
    /// that no longer exists has its episode dropped, and one that is
    /// new, redefined, at another rate in force or newly visible has one
    /// opened, by the rule that starts a gradual painting (DEC-6382 item
    /// 2), whether or not it has a rate: a drawing that appears at once
    /// is reported in the same call (REQ-7026).
    pub(super) fn open_changed(&mut self, before: &[Rated]) {
        let mut watched = core::mem::take(&mut self.watched);
        let mut chains = Chains::default();
        for (number, watch) in &mut watched {
            match self.committed.get(*number) {
                None => watch.open = false,
                Some(drawing) if self.starts_since(before, *number, drawing, chains.of(self, *number).shown) => {
                    watch.open = true;
                }
                Some(_) => {}
            }
        }
        self.watched = watched;
    }

    /// The watched drawings that are not shown, with every drawing up
    /// their parent chain, before a change of the animation state.
    pub(super) fn watched_hidden(&self) -> Vec<u16> {
        let mut chains = Chains::default();
        let watched = self.watched.iter().map(|(number, _)| *number);
        watched.filter(|number| !chains.of(self, *number).shown).collect()
    }

    /// After a change of the animation state: each watched drawing it
    /// showed, itself or by showing a drawing above it, has an episode
    /// opened, as its painting starts then (ANIM-15); and every episode
    /// whose drawing is now whole is closed.
    pub(super) fn open_shown(&mut self, hidden_before: &[u16]) {
        let mut chains = Chains::default();
        let shown: Vec<u16> = hidden_before.iter().copied().filter(|number| chains.of(self, *number).shown).collect();
        for number in shown {
            if let Some(watch) = find(&mut self.watched, number) {
                watch.open = true;
            }
        }
        self.settle_watched();
    }

    /// Closes every open episode whose drawing is whole, noting it for
    /// the receiver: called when a commit, the passing of ticks, the
    /// animation state or the default rate may have made one so.
    pub(super) fn settle_watched(&mut self) {
        if self.watched.is_empty() {
            return;
        }
        let mut watched = core::mem::take(&mut self.watched);
        let mut chains = Chains::default();
        for (number, watch) in &mut watched {
            if watch.open && chains.of(self, *number).whole() {
                *watch = Watch { open: false, finished: true };
            }
        }
        self.watched = watched;
    }
}

/// What a drawing's chain of parents, from it to the top, says of it.
#[derive(Clone, Copy, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four separate facts of a chain, each found from its parent's, not states of one thing"
)]
struct Chain {
    /// It is shown with every drawing up its parent chain (the animation
    /// state counted).
    shown: bool,
    /// It or a drawing above it is missing, not shown, or being painted
    /// gradually.
    blocked: bool,
    /// It or a drawing above it is about to be painted.
    starting: bool,
    /// A drawing on the chain is about to be painted with a rate in force
    /// at it or between it and this drawing: a drawing noted as starting
    /// takes with it every drawing below that has a rate in force
    /// (DEC-6382 item 3).
    rated_starting: bool,
}

impl Chain {
    /// Above the top drawing: nothing holds it back.
    const TOP: Self = Self { shown: true, blocked: false, starting: false, rated_starting: false };
    /// A missing drawing, or a chain longer than the commit accepts (a
    /// fault there): not shown and never whole.
    const BROKEN: Self = Self { shown: false, blocked: true, starting: false, rated_starting: false };

    /// Whether the drawing is whole: shown with every drawing up its
    /// parent chain, and neither it nor a drawing above it being painted
    /// gradually or about to be (in the sense of `rated_starting`).
    const fn whole(self) -> bool {
        !self.blocked && !self.rated_starting
    }
}

/// The chains found during one pass over the watched drawings, kept so
/// that drawings with parents in common walk them once: a pass costs a
/// step for each drawing on any of their chains, where a walk up each
/// watched drawing's own chain cost a step for each level of each. At the
/// bottom of a chain of 999 parents that was 26.7 microseconds a watched
/// drawing at every tick on foundintelquiet4060 (the limits audit's R-3,
/// `tests/watch_cost.rs`), 27 milliseconds a tick for 1,024; shared, 0.246
/// milliseconds for 1,024. Held only for the pass, at most an entry for
/// each committed drawing.
#[derive(Default)]
struct Chains(BTreeMap<u16, Chain>);

impl Chains {
    /// What the chain of drawing `number` says of it, walking up only to
    /// the first drawing already found.
    fn of(&mut self, scene: &Scene, number: u16) -> Chain {
        let mut path = Vec::new();
        let mut at = number;
        let mut above = Chain::TOP;
        loop {
            if let Some(known) = self.0.get(&at) {
                above = *known;
                break;
            }
            // The commit bounded the chain; a longer one is a fault there.
            if path.len() > MAX_DRAWING_DEPTH {
                above = Chain::BROKEN;
                break;
            }
            let Some(drawing) = scene.committed.get(at) else {
                above = Chain::BROKEN;
                break;
            };
            path.push(at);
            if drawing.parent == 0 {
                break;
            }
            at = drawing.parent;
        }
        for at in path.into_iter().rev() {
            let Some(drawing) = scene.committed.get(at) else { continue };
            let shown = scene.animation.get(&at).and_then(|state| state.shown).unwrap_or(drawing.visible);
            let starting = scene.starting.contains(&at) || above.starting;
            above = Chain {
                shown: shown && above.shown,
                blocked: !shown || scene.painting.contains_key(&at) || above.blocked,
                starting,
                rated_starting: if drawing.rate_in_force(scene.default_rate) != 0 {
                    starting
                } else {
                    above.rated_starting
                },
            };
            self.0.insert(at, above);
        }
        above
    }
}
