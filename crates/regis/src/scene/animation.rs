//! The animation state: what a receiver sets on numbered drawings to
//! move, show, hide, reorder and change them with no byte of the stream
//! arriving (neoteletext-common `docs/animation.md`, ANIM-6 and ANIM-9),
//! and the paint rate, which is played on the receiver's ticks (DEC-6382;
//! ANIM-15).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use super::Scene;
use super::paint::Walk;
use super::stage::{Contents, Drawing, Stage};
use crate::limits::{LAYERS, MAX_DRAWING_DEPTH, MAX_PAINT_RATE, PAINT_RATE_UNIT, TICKS_PER_SECOND};
use crate::machine::Attribute;
use crate::surface::Bounds;

/// The look a receiver forces on a drawing whatever the viewer's pointer
/// is doing (ANIM-6, "forced look").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ForcedLook {
    /// None: the pointer decides the look.
    #[default]
    None,
    /// The hover look, the drawing its attribute `H` names.
    Hover,
    /// The pressed look, the drawing its attribute `A` names.
    Pressed,
    /// The alternative look, the drawing its attribute `N` names.
    Alternative,
}

impl ForcedLook {
    /// The look an operation's byte names: 0 none, 1 hover, 2 pressed, 3
    /// alternative (ANIM-6). `None` for any other value.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Hover,
            2 => Self::Pressed,
            3 => Self::Alternative,
            _ => return None,
        })
    }

    /// The byte that names this look: 0 to 3.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Hover => 1,
            Self::Pressed => 2,
            Self::Alternative => 3,
        }
    }
}

/// The animation state of one numbered drawing (ANIM-6, ANIM-9). Each
/// part that is set is used in place of the attribute the stream
/// committed; the picture is then, pixel for pixel, that of a scene
/// committed with those values. It is the receiver's alone: no byte of the
/// stream can read or set it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnimationState {
    /// Shown or hidden, in place of the attribute `V`; `None` for the
    /// drawing's own.
    pub shown: Option<bool>,
    /// The position, x then y, in pixels relative to the drawing's parent,
    /// in place of the attributes `X` and `Y`; `None` for the drawing's
    /// own.
    pub position: Option<(i16, i16)>,
    /// The layer, 0 to 3, in place of the attribute `G`; `None` for the
    /// drawing's own. A value above 3 is taken as 3. It takes effect on a
    /// top-level drawing.
    pub layer: Option<u8>,
    /// The order within the layer, or within the parent, in place of the
    /// depth attribute `L`; `None` for the drawing's own.
    pub order: Option<i8>,
    /// The frame in force, 0 to 65,535 (DEC-8346 item 1): which entry of
    /// the drawing's frame list `F(...)` is painted in its place. An entry
    /// beyond the list is its last; a drawing with no frame list ignores it.
    pub frame: u16,
    /// The forced look.
    pub look: ForcedLook,
}

impl AnimationState {
    /// The state with its values brought inside their ranges.
    fn bounded(mut self) -> Self {
        let top = LAYERS.saturating_sub(1);
        self.layer = self.layer.map(|layer| layer.min(top));
        self
    }
}

/// What the stream committed for a numbered drawing, whatever animation
/// state the receiver holds for it: what [`Terminal::committed_drawing`]
/// gives. A rule table reads a target's shown part, layer and order
/// (neoteletext-common `docs/page-rules.md`, RULE-26); where the animation
/// state ([`Terminal::animation`]) sets one of them, that is the value in
/// force, and where it does not, the value here is.
///
/// [`Terminal::committed_drawing`]: crate::Terminal::committed_drawing
/// [`Terminal::animation`]: crate::Terminal::animation
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommittedDrawing {
    /// The attribute `V`: shown, or hidden with its children.
    pub shown: bool,
    /// The attribute `G`, 0 to 3: the layer it is painted in when it is a
    /// top-level drawing. A child is painted in its top-level ancestor's
    /// layer, whatever its own `G` (ANIM-10).
    pub layer: u8,
    /// The attribute `L`: its depth, which orders it within its layer, or
    /// within its parent.
    pub order: i32,
    /// The attribute `T`, the paint rate: `Some(0)` when the stream said
    /// `T0`, at once, and `None` when it gave the drawing no `T` at all,
    /// which a receiver's default paint rate then fills
    /// ([`Terminal::set_default_paint_rate`]; DEC-7031 item 2, REQ-7025).
    ///
    /// [`Terminal::set_default_paint_rate`]: crate::Terminal::set_default_paint_rate
    pub rate: Option<u16>,
}

/// A rectangle of a picture's pixels: what [`Terminal::bounds`] gives
/// (ANIM-13). It lies inside the picture of [`crate::SCREEN_WIDTH`] by
/// [`crate::SCREEN_HEIGHT`].
///
/// [`Terminal::bounds`]: crate::Terminal::bounds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rectangle {
    /// The leftmost column.
    pub x: u32,
    /// The top row.
    pub y: u32,
    /// The columns, at least 1.
    pub width: u32,
    /// The rows, at least 1.
    pub height: u32,
}

impl Rectangle {
    fn of(bounds: Bounds) -> Option<Self> {
        let bounds = bounds.within(Bounds::page())?;
        let side = |low: i32, high: i32| high.saturating_sub(low).saturating_add(1).unsigned_abs();
        Some(Self {
            x: bounds.left.unsigned_abs(),
            y: bounds.top.unsigned_abs(),
            width: side(bounds.left, bounds.right),
            height: side(bounds.top, bounds.bottom),
        })
    }
}

/// The parts of a drawing's animation state that a batch's own operations
/// wrote over: the last writer wins (ANIM-6, "One state, last writer
/// wins").
#[derive(Clone, Copy, Debug)]
pub(crate) enum Written {
    /// Some of its parts: the position, the shown part, and the layer and
    /// order.
    Parts { position: bool, shown: bool, order: bool },
    /// The drawing was deleted: its whole state goes.
    All,
}

impl Default for Written {
    fn default() -> Self {
        Self::Parts { position: false, shown: false, order: false }
    }
}

/// What painting gradually depends on, for one drawing with a paint rate
/// in force, before a change: compared after it to find the drawings whose painting
/// starts (DEC-6382 item 2).
pub(super) struct Rated {
    number: u16,
    contents: Contents,
    rate: u16,
    /// Shown, with every drawing up its parent chain.
    visible: bool,
}

/// The ticks after which `cost` work units have been painted at `rate`.
fn ticks_to_paint(cost: u64, rate: u16) -> u64 {
    let a_second = u64::from(rate).saturating_mul(PAINT_RATE_UNIT);
    cost.saturating_mul(TICKS_PER_SECOND).div_ceil(a_second.max(1))
}

/// The work units painted after `ticks` at `rate`: `ticks × rate × 100 ÷
/// 60`, rounded down, from the total of ticks so that nothing is lost to
/// rounding (ANIM-1, ANIM-15).
pub(super) fn painted_after(ticks: u64, rate: u16) -> u64 {
    let units = ticks.saturating_mul(u64::from(rate)).saturating_mul(PAINT_RATE_UNIT);
    units.checked_div(TICKS_PER_SECOND).unwrap_or(0)
}

/// Whether a drawing is shown with every drawing up its parent chain,
/// under the animation state.
fn visible_up_the_chain(stage: &Stage, animation: &BTreeMap<u16, AnimationState>, number: u16) -> bool {
    let mut at = number;
    // The commit bounded the chain; a longer one is a fault there.
    for _ in 0..=MAX_DRAWING_DEPTH {
        let Some(drawing) = stage.get(at) else { return false };
        let shown = animation.get(&at).and_then(|state| state.shown).unwrap_or(drawing.visible);
        if !shown {
            return false;
        }
        if drawing.parent == 0 {
            return true;
        }
        at = drawing.parent;
    }
    false
}

impl Scene {
    fn walk(&self) -> Walk<'_> {
        Walk {
            stage: &self.committed,
            viewer: self.viewer,
            animation: &self.animation,
            painting: None,
            default_rate: self.default_rate,
        }
    }

    /// Sets a drawing's animation state. False when it was not kept as
    /// given: the drawing does not exist (and then nothing is kept), or
    /// showing a drawing the stream hid
    /// would take a repaint over the cap on one repaint (and then the
    /// state is kept without its shown part).
    pub(crate) fn set_animation(&mut self, number: u16, state: AnimationState) -> bool {
        let hidden = self.watched_hidden();
        let kept = self.keep_animation(number, state);
        self.open_shown(&hidden);
        kept
    }

    /// Forgets a drawing's animation state: it is painted as committed.
    pub(crate) fn clear_animation(&mut self, number: u16) {
        let hidden = self.watched_hidden();
        self.forget_animation(number);
        self.open_shown(&hidden);
    }

    /// Keeps a drawing's animation state, as [`Scene::set_animation`]
    /// says.
    fn keep_animation(&mut self, number: u16, state: AnimationState) -> bool {
        let state = state.bounded();
        if state == AnimationState::default() {
            let existed = self.committed.get(number).is_some();
            self.forget_animation(number);
            return existed;
        }
        if self.committed.get(number).is_none() {
            return false;
        }
        let was_visible = self.shown_up_the_chain(number);
        // The states already kept fit the cap (the commit and every state
        // before this one were checked), and the check counts a drawing
        // that is visible or that a state shows. So only a state that
        // shows a hidden drawing no state showed yet can make the scene
        // dearer; any other gives the check's last answer, and the walk
        // of the whole scene it takes is not done again.
        let newly_counted = state.shown == Some(true)
            && !self.committed.get(number).is_some_and(|drawing| drawing.visible)
            && self.animation.get(&number).is_none_or(|kept| kept.shown != Some(true));
        self.animation.insert(number, state);
        let mut kept = true;
        if newly_counted && !self.animation_work_fits() {
            // The commit's check of work did not count this drawing shown
            // (SOLVEDSECURITYISSUES 014).
            if let Some(state) = self.animation.get_mut(&number) {
                state.shown = None;
            }
            self.forget_empty_states();
            kept = false;
        }
        self.note_shown(number, was_visible);
        kept
    }

    /// Removes a drawing's animation state.
    fn forget_animation(&mut self, number: u16) {
        if !self.animation.contains_key(&number) {
            return;
        }
        let was_visible = self.shown_up_the_chain(number);
        self.animation.remove(&number);
        self.note_shown(number, was_visible);
    }

    /// Whether a drawing is shown with every drawing up its parent chain.
    pub(super) fn shown_up_the_chain(&self, number: u16) -> bool {
        visible_up_the_chain(&self.committed, &self.animation, number)
    }

    /// Every committed drawing shown with every drawing up its parent
    /// chain: one walk down from the top, so that finding it for all of
    /// them costs a step a drawing, however deep they nest, rather than
    /// a walk up the chain of each.
    fn shown_drawings(&self) -> BTreeSet<u16> {
        let mut shown = BTreeSet::new();
        let mut walk: Vec<u16> = self.committed.child_numbers(0).collect();
        while let Some(number) = walk.pop() {
            let Some(drawing) = self.committed.get(number) else { continue };
            if self.animation.get(&number).and_then(|state| state.shown).unwrap_or(drawing.visible) {
                shown.insert(number);
                walk.extend(self.committed.child_numbers(number));
            }
        }
        shown
    }

    /// A showing of a drawing by the animation state starts its painting,
    /// and that of the drawings below it, as a commit that made it
    /// visible does (ANIM-15). It is only noted here, and the drawings
    /// are found once for all that were noted, when time next passes or
    /// a picture is made: a receiver may show many drawings in one tick,
    /// and the walk is of the whole scene.
    fn note_shown(&mut self, number: u16, was_visible: bool) {
        if self.rated && !was_visible && self.shown_up_the_chain(number) {
            self.starting.insert(number);
        }
    }

    /// The animation state a drawing holds.
    pub(crate) fn animation(&self, number: u16) -> Option<AnimationState> {
        self.animation.get(&number).copied()
    }

    /// The position in force of a drawing, relative to its parent: its
    /// animation state's, else its attributes `X` and `Y`.
    pub(crate) fn drawing_position(&self, number: u16) -> Option<(i16, i16)> {
        let drawing = self.committed.get(number)?;
        let narrow = |value: i32| i16::try_from(value.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).unwrap_or(0);
        let own = (narrow(drawing.x), narrow(drawing.y));
        Some(self.animation.get(&number).and_then(|state| state.position).unwrap_or(own))
    }

    /// What the stream committed for a drawing: its attributes `V`, `G`
    /// and `L`, the animation state apart.
    pub(crate) fn committed_drawing(&self, number: u16) -> Option<CommittedDrawing> {
        let drawing = self.committed.get(number)?;
        Some(CommittedDrawing {
            shown: drawing.visible,
            layer: drawing.layer,
            order: drawing.depth,
            rate: drawing.rate,
        })
    }

    /// The contents of a committed drawing, as received.
    pub(crate) fn committed_contents(&self, number: u16) -> Option<&[u8]> {
        Some(&self.committed.get(number)?.contents)
    }

    /// The drawing a committed drawing is a child of (`P`), 0 for a
    /// top-level drawing.
    pub(crate) fn parent(&self, number: u16) -> Option<u16> {
        Some(self.committed.get(number)?.parent)
    }

    /// The label of a committed drawing (`U`), if it has one (DEC-6638
    /// item 6).
    pub(crate) fn label(&self, number: u16) -> Option<String> {
        self.committed.get(number)?.label()?.text()
    }

    /// Every committed drawing that has a label, by number, with its label.
    pub(crate) fn labels(&self) -> Vec<(u16, String)> {
        self.committed.drawings().filter_map(|(number, drawing)| Some((number, drawing.label()?.text()?))).collect()
    }

    /// The committed title of the picture (`D(T'...')`), if it has one
    /// (DEC-6638 item 3).
    pub(crate) fn title(&self) -> Option<String> {
        self.committed.title.text()
    }

    /// The first top-level drawing, by number, that can write on the
    /// screen as the state stands: it has a bounding rectangle.
    pub(crate) fn visible_drawing(&self) -> Option<u16> {
        let walk = self.walk();
        self.committed.child_numbers(0).find(|number| walk.bounds(*number).is_some())
    }

    /// A drawing's bounding rectangle on the screen (ANIM-13).
    pub(crate) fn bounds(&self, number: u16) -> Option<Rectangle> {
        self.walk().bounds(number).and_then(Rectangle::of)
    }

    /// Notes what a `D` operation of the open batch writes over in the
    /// animation state; it is forgotten if the batch's commit succeeds.
    pub(super) fn note_written(&mut self, drawing: u16, attribute: &Attribute) {
        if !self.animation.contains_key(&drawing) {
            return;
        }
        let Some(batch) = &mut self.batch else { return };
        let Written::Parts { position, shown, order } = batch.written.entry(drawing).or_default() else { return };
        match attribute {
            Attribute::X(_) | Attribute::Y(_) => *position = true,
            Attribute::Visible(_) => *shown = true,
            Attribute::Depth(_) | Attribute::Layer(_) => *order = true,
            _ => {}
        }
    }

    /// Notes the animated drawings a deletion of the open batch removed:
    /// their state is forgotten at the commit even if the batch makes a
    /// drawing of the same number again.
    pub(super) fn note_deleted(&mut self) {
        let Some(batch) = &mut self.batch else { return };
        for number in self.animation.keys() {
            if self.staged.get(*number).is_none() {
                batch.written.insert(*number, Written::All);
            }
        }
    }

    /// After a commit: the last writer wins. The parts of the animation
    /// state the batch wrote over are forgotten, with the state of every
    /// drawing that no longer exists; a state that would now show more
    /// than the cap on one repaint allows loses its shown part; and the
    /// drawings whose painting starts are found, with the watched
    /// drawings whose episode opens or ends. `before` and `watched` are
    /// the drawings with a rate in force and the watched drawings as they
    /// stood before the commit.
    pub(super) fn committed_over_animation(
        &mut self,
        written: &BTreeMap<u16, Written>,
        before: &[Rated],
        watched: &[Rated],
    ) {
        for (number, written) in written {
            let Some(state) = self.animation.get_mut(number) else { continue };
            let Written::Parts { position, shown, order } = *written else {
                *state = AnimationState::default();
                continue;
            };
            if position {
                state.position = None;
            }
            if shown {
                state.shown = None;
            }
            if order {
                state.layer = None;
                state.order = None;
            }
        }
        let committed = &self.committed;
        self.animation.retain(|number, _| committed.get(*number).is_some());
        self.forget_empty_states();
        while !self.animation_work_fits() {
            let Some(state) = self.animation.values_mut().rev().find(|state| state.shown == Some(true)) else { break };
            state.shown = None;
        }
        self.forget_empty_states();
        self.forget_unrated();
        self.open_changed(watched);
        self.start_painting(before);
        self.settle_watched();
    }

    /// Finds again whether any drawing has a paint rate in force, and
    /// forgets the painting of every drawing that has none or is gone:
    /// after a commit, and after a change of the default rate.
    fn forget_unrated(&mut self) {
        let default_rate = self.default_rate;
        let committed = &self.committed;
        self.rated = committed.drawings().any(|(_, drawing)| drawing.rate_in_force(default_rate) != 0);
        self.painting
            .retain(|number, _| committed.get(*number).is_some_and(|drawing| drawing.rate_in_force(default_rate) != 0));
        self.starting.retain(|number| committed.get(*number).is_some());
    }

    /// The default paint rate: what a drawing with no `T` of its own is
    /// painted at (DEC-7031 item 2, REQ-7025).
    pub(crate) const fn default_paint_rate(&self) -> u16 {
        self.default_rate
    }

    /// Sets the default paint rate. A change starts the painting of every
    /// drawing with no `T` of its own, as a commit that changed its rate
    /// would (DEC-6382 item 2 as built; DEC-7031 item 2); setting the rate
    /// it already has starts nothing.
    pub(crate) fn set_default_paint_rate(&mut self, rate: u16) {
        let rate = rate.min(MAX_PAINT_RATE);
        if rate != self.default_rate {
            let before = self.rated();
            let watched = self.watched_standing();
            self.default_rate = rate;
            self.forget_unrated();
            self.open_changed(&watched);
            self.start_painting(&before);
        }
        self.settle_watched();
    }

    /// A state that sets nothing is no state: its place is freed.
    fn forget_empty_states(&mut self) {
        self.animation.retain(|_, state| *state != AnimationState::default());
    }

    /// Whether painting the scene with the drawings the animation state
    /// shows costs no more than one repaint may.
    fn animation_work_fits(&mut self) -> bool {
        if !self.animation.values().any(|state| state.shown == Some(true)) {
            return true;
        }
        // The check reads the staged scene and keeps its measurements
        // there, so the committed scene stands in for it meanwhile.
        core::mem::swap(&mut self.staged, &mut self.committed);
        let animation = core::mem::take(&mut self.animation);
        let fits = self.check_work(&animation).is_ok();
        self.animation = animation;
        core::mem::swap(&mut self.staged, &mut self.committed);
        fits
    }

    /// The drawings with a paint rate in force, as they stand.
    pub(super) fn rated(&self) -> Vec<Rated> {
        if !self.rated {
            return Vec::new();
        }
        let default_rate = self.default_rate;
        let shown = self.shown_drawings();
        let rated = self.committed.drawings().filter(|(_, drawing)| drawing.rate_in_force(default_rate) != 0);
        rated.map(|(number, drawing)| self.standing(number, drawing, shown.contains(&number))).collect()
    }

    /// What a drawing's painting depends on, as it stands; `visible`
    /// whether it is shown with every drawing up its parent chain.
    pub(super) fn standing(&self, number: u16, drawing: &Drawing, visible: bool) -> Rated {
        Rated { number, contents: drawing.contents.clone(), rate: drawing.rate_in_force(self.default_rate), visible }
    }

    /// Whether a drawing's painting is owed since `before`, a list in
    /// order of number of drawings as they stood: it is not in the list,
    /// its contents or its rate in force changed, or it became visible
    /// (DEC-6382 item 2). A drawing that only moved, changed parent, clip
    /// or depth goes on as it was. `visible`: whether it is now shown with
    /// every drawing up its parent chain.
    pub(super) fn starts_since(&self, before: &[Rated], number: u16, drawing: &Drawing, visible: bool) -> bool {
        let was = before.binary_search_by_key(&number, |rated| rated.number).ok().and_then(|at| before.get(at));
        was.is_none_or(|was| {
            !Contents::ptr_eq(&was.contents, &drawing.contents)
                || was.rate != drawing.rate_in_force(self.default_rate)
                || (!was.visible && visible)
        })
    }

    /// Notes the drawings with a paint rate in force whose painting
    /// starts at a commit or a change of the default rate: each that is
    /// new, whose contents or rate changed, or that became visible
    /// (DEC-6382 item 2).
    fn start_painting(&mut self, before: &[Rated]) {
        if !self.rated {
            self.starting.clear();
            return;
        }
        let default_rate = self.default_rate;
        let shown = self.shown_drawings();
        for (number, drawing) in self.committed.drawings() {
            if drawing.rate_in_force(default_rate) != 0
                && self.starts_since(before, number, drawing, shown.contains(&number))
            {
                self.starting.insert(number);
            }
        }
        self.settle_starting();
    }

    /// Starts the painting of every drawing noted, and of the drawings
    /// with a paint rate below each: they wait for it, then start in
    /// their turn (DEC-6382 item 3). One walk of the scene, however many
    /// were noted.
    pub(super) fn settle_starting(&mut self) {
        if self.starting.is_empty() {
            return;
        }
        let starting = core::mem::take(&mut self.starting);
        // Each entry: a drawing, whether a drawing above it starts, and
        // whether the painting of one above it began here.
        let top = self.committed.child_numbers(0);
        let mut walk: Vec<(u16, bool, bool)> = top.map(|number| (number, false, false)).collect();
        while let Some((number, under, began_above)) = walk.pop() {
            let Some(drawing) = self.committed.get(number) else { continue };
            let starts = under || starting.contains(&number);
            let begins = starts && drawing.rate_in_force(self.default_rate) != 0;
            if begins {
                self.painting.insert(number, 0);
            }
            // A watched drawing waits again for a painting that begins
            // above it, or its own: its episode opens (DEC-7031 item 2).
            let began = began_above || begins;
            if began && let Some(watch) = super::watch::find(&mut self.watched, number) {
                watch.open = true;
            }
            walk.extend(self.committed.child_numbers(number).map(|child| (child, starts, began)));
        }
        // A drawing that costs nothing to paint is finished at once.
        let _ = self.advance_painting(0);
    }

    /// Tells the scene that ticks of the presentation clock have passed:
    /// every drawing being painted gradually earns `ticks × rate × 100 ÷
    /// 60` work units more, and a drawing that finishes lets its children
    /// start with the ticks left over. True while a drawing that is shown
    /// is still being painted.
    pub(crate) fn advance_ticks(&mut self, ticks: u32) -> bool {
        let still = self.advance_painting(ticks);
        self.settle_watched();
        still
    }

    /// Advances every drawing being painted gradually, as
    /// [`Scene::advance_ticks`] says.
    fn advance_painting(&mut self, ticks: u32) -> bool {
        self.settle_starting();
        if self.painting.is_empty() {
            return false;
        }
        let mut painting = core::mem::take(&mut self.painting);
        let walk = self.walk();
        let mut still = false;
        for number in self.committed.child_numbers(0) {
            still |= walk.advance(&mut painting, number, u64::from(ticks), MAX_DRAWING_DEPTH);
        }
        self.painting = painting;
        still
    }
}

impl Walk<'_> {
    /// Advances the painting of one drawing and of what is below it.
    /// True while something shown is still being painted.
    fn advance(self, painting: &mut BTreeMap<u16, u64>, number: u16, ticks: u64, depth: usize) -> bool {
        let Some(drawing) = self.stage.get(number) else { return false };
        let Some(depth) = depth.checked_sub(1) else { return false };
        // A hidden drawing does not paint: it starts when it is shown.
        if !self.visible(number, drawing) {
            return false;
        }
        let mut left = ticks;
        if let Some(painted) = painting.get_mut(&number) {
            let rate = drawing.rate_in_force(self.default_rate);
            let needed = ticks_to_paint(self.own_cost(number, drawing), rate);
            let total = painted.saturating_add(ticks);
            if rate != 0 && total < needed {
                *painted = total;
                return true;
            }
            left = total.saturating_sub(needed).min(ticks);
            painting.remove(&number);
        }
        let mut still = false;
        for child in self.stage.child_numbers(number) {
            still |= self.advance(painting, child, left, depth);
        }
        still
    }
}
