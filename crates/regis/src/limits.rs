//! Every bound on untrusted input, in one place.
//!
//! ReGIS arrives from a network. Each constant here caps memory or work that
//! the input could otherwise choose.

/// Coordinates are 16-bit signed integers (manual chapter 1, "Numeric Values").
/// REQ-7743 item 4: the manual's 16-bit signed values (chapter 1, "Numeric
/// Values": values are truncated "to 16-bit signed integers").
pub const MAX_COORDINATE: i32 = 32_767;
/// The lowest coordinate, for the same reason.
/// REQ-7743 item 4, as [`MAX_COORDINATE`].
pub const MIN_COORDINATE: i32 = -32_768;
/// Pixel positions are clamped to this distance from the origin after
/// display addressing scales them, so pixel arithmetic cannot overflow.
/// Outside REQ-7743: it binds no author, since coordinates are clamped to
/// 16 bits first; a guard on pixel arithmetic.
pub const MAX_PIXEL_COORDINATE: i32 = 65_535;

/// Parentheses nested deeper than this are skipped, not interpreted.
/// REQ-7743 item 2: the parser's stack of open parentheses, one
/// `SMALL_STACK_ENTRY_BYTES` (64-byte) entry a level, 2 KiB in all,
/// counted in [`INTERPRETER_HEAP_BYTES`].
pub const MAX_NESTING: usize = 32;
/// Bytes kept from one bracketed extent `[x,y]`.
/// REQ-7743 item 2: the lexer's buffer for one extent, counted in
/// [`INTERPRETER_HEAP_BYTES`]. It cannot bind a page: an extent is at most
/// two numbers truncated to 16 bits (manual chapter 1), 15 bytes as
/// `[+32767,-32768]`, with room left for digits after a point.
pub const MAX_EXTENT_BYTES: usize = 64;
/// Bytes kept from one quoted string.
/// REQ-7743 item 2: the lexer's memory, a string held twice (as read and
/// as a token) in [`INTERPRETER_HEAP_BYTES`]. No text is cut by it: the
/// engine's `picture_text` splits text into strings of this size. It is
/// also the one bound of a drawing's label and a picture's title, each
/// held at its length (DEC-7745).
pub const MAX_STRING_BYTES: usize = 1024;
/// Saved positions (manual chapter 4: "up to 16 positions in a stack").
/// REQ-7743 item 4: manual chapter 4, and chapter 5's note: "The limit for
/// unended, saved positions (including all save commands) is 16".
pub const MAX_POSITION_STACK: usize = 16;
/// Saved sets of text controls for `T(B)`; a `T(B)` past them saves
/// nothing.
/// REQ-7743 item 2: the stack's memory. Manual chapter 7, "Temporary Text
/// Control", gives no depth, so it is set by memory alone (the limits
/// audit's R-9, DEC-8338, 16 December 2026; 16 before): each entry is
/// counted as an allocation of `SMALL_STACK_ENTRY_BYTES` (64 bytes) in
/// [`INTERPRETER_HEAP_BYTES`], 96 bytes with the allocator's overhead, so
/// 1,024 entries are 98,304 bytes an interpreter and 196,608 a terminal
/// of two; a terminal whose stack is full held 49,228 bytes more than an
/// empty one (`tests/held_measure.rs`, 16 December 2026). Saving and
/// restoring cost the same at any depth.
pub const MAX_TEXT_STACK: usize = 1024;

/// Macrographs are named by the 26 letters (manual chapter 9).
/// REQ-7743 item 4: manual chapter 9, the letters A to Z.
pub const MACROGRAPHS: usize = 26;
/// Macrographs nest "up to 16 levels deep" (manual chapter 9).
/// REQ-7743 item 4: manual chapter 9, "You can nest macrographs up to 16
/// levels deep".
pub const MAX_MACROGRAPH_DEPTH: usize = 16;
/// Bytes of macrograph definitions held in all (the VT300 stores "at least
/// 10,000").
/// REQ-7743 item 2: the memory of the definitions, counted four times in
/// [`INTERPRETER_HEAP_BYTES`] and once more in [`MAX_HELD_BYTES`], nine
/// times in all (9 MiB a terminal at most); above the manual's "at least
/// 10,000 bytes of macrograph data" (chapter 9). 16,384 before 16
/// December 2026, raised under DEC-8338 (the limits audit's R-2) to 1 MiB,
/// the engine's `MAX_PICTURE_STREAM_BYTES`, the most a picture's stream is
/// kept to, so that a picture's whole stream can be kept as macrographs,
/// sized for machines with gigabytes of memory (DEC-8338 item 4): a terminal with
/// every macrograph byte used, each called from the stream and from a
/// painted drawing, held 3,804,138 bytes more than an empty one
/// (1,704,768 once defined; `tests/held_measure.rs`, foundintelquiet4060,
/// 16 December 2026), and [`MAX_HELD_BYTES`] rose from 24,263,764 to
/// 33,750,996 bytes on a 64-bit target; a channel's decoder keeps four
/// sub-pages' terminals, about 38 MB more at most. The time of reading them is paid as they are
/// expanded ([`EXPANSION_COST`] a byte, from the drawing allowance), so a
/// longer definition buys no more drawing than its bytes would.
pub const MAX_MACROGRAPH_BYTES: usize = 1024 * 1024;

/// Vertices one polygon fill keeps. The VT300 keeps 256; a circle drawn in
/// one-degree steps needs 360, so this renderer keeps more.
/// REQ-7743 item 2: vertex memory, counted in [`INTERPRETER_HEAP_BYTES`];
/// a fill's area and edges are paid from the work allowance before it is
/// drawn (SOLVEDSECURITYISSUES 002). Above the manual's own 256 (chapter
/// 11, "You can use up to 256 vertices").
pub const MAX_FILL_VERTICES: usize = 4096;
/// Points one interpolated curve keeps (it only ever needs the last four,
/// plus the first three to close).
/// REQ-7743 item 4: manual chapter 6, "ReGIS uses four specified
/// positions at a time".
pub const CURVE_WINDOW: usize = 4;

/// The pattern multiplier runs from 1 to 16 (manual chapter 3).
/// REQ-7743 item 4: manual chapter 3, "Pattern Multiplication": "The
/// minimum value is 1, the maximum value is 16".
pub const MAX_PATTERN_MULTIPLIER: u32 = 16;
/// A character cell side in pixels: the height multiplier's largest value,
/// 256, times the ten rows of a stored cell (manual chapter 7).
/// REQ-7743 item 4: manual chapter 7, the height multiplier's 1 to 256.
pub const MAX_CELL_SIDE: i32 = 2560;
/// A time delay's largest value in ticks (manual chapter 2).
/// REQ-7743 item 4: manual chapter 2, "Time Delay – T": "The maximum time
/// delay you can use is 32,767 ticks".
pub const MAX_WAIT_TICKS: i32 = 32_767;

/// # The work bounds
///
/// A work unit is about a nanosecond of oldvga's time whatever draws (the
/// section "The work weights" below), so each bound is a time on the
/// reference machine, and each is set by weighing that time against what
/// real pictures need of it (DEC-8220: a bound so tight that applications
/// meet it costs the platform their value; one so loose that a hostile
/// page can stall the machine costs its safety). The real pictures,
/// measured on 14 December 2026 in units, which do not depend on the
/// machine: every page of the ReGIS demonstration channel (page 541,
/// Orbital Defence, over its recorded game of 3,500 ticks, the others over
/// 600 ticks with their recorded keys and network replies) and the music
/// player's pages 101 to 107, each run by the browser's own decoder; the
/// 1,299 pictures of the ReGIS gallery (`~/devel/regisexperiment/corpus`,
/// `kept.txt`) converted by [`widen`](crate::widen), each as a stream and
/// each as one numbered drawing repainted whole.
///
/// Work units granted for each input byte: about 346 nanoseconds of
/// drawing beside the 31 its reading takes. REQ-7743 item 2: drawing work,
/// the processor time a stream can ask for, made linear in its bytes. Kept
/// at the value it had when a unit was a pixel (256 on the VT340's screen,
/// scaled by NeoTeletext's pixels, 27/20, DEC-7792 item 11), which in time
/// is a tenth or less of what it allowed then. The real pages spent
/// 173 units a byte at the median and 1,806 at most, the dearer from the
/// saved allowance ([`WORK_CAP`]); the gallery 212 at the median and
/// 9,487 at most. Lowering it would stop no hostile stream sooner, since
/// [`WORK_CAP`] bounds a burst, but would make the pictures that draw much
/// from few bytes draw from the saved allowance.
pub const WORK_PER_BYTE: u64 = 346;
/// Work units that can be saved up; also the allowance at start: about 50
/// ms of drawing at once on oldvga. REQ-7743 item 2. A stream of any one
/// kind of drawing, each made to ask for more than it pays for, took 0.32
/// to 1.07 nanoseconds a unit there (`tests/security.rs`), so at most
/// about 54 ms; when a unit was a pixel the 21,600,000 held then was 324
/// ms of lines. The most any real page needed saved, at 346 a byte, was
/// 27,776,550 units (regisdemo page 824, 55.6 %); the most any gallery
/// picture needed was 39,466,664 (`generated/chevrons_ae`, 78.9 %), a
/// generated stress picture, and of the gallery's collections of pictures
/// 30,302,004 (`dune/11_the_fremen_in_the_rocks`, 60.6 %). At the weights measured in
/// time and the old 21,600,000, 76 gallery pictures would have stopped,
/// 54 of them from those collections, and of the real pages 811 and 824;
/// at this, none does.
pub const WORK_CAP: u64 = 50_000_000;
/// The work units a receiver may grant a stream's drawing outside numbered
/// drawings for each second of its clock, beside what the stream's bytes
/// earn ([`Terminal::grant_work`](crate::Terminal::grant_work); the limits
/// audit's R-1, DEC-8338, 16 December 2026). Without it a page's script
/// that scrolls its picture at every tick stops drawing after 33 scrolls,
/// about half a second: a scroll moves every pixel of the page, 518,400 ×
/// [`SCROLL_PIXEL_COST`] = 1,555,200 units, and its 8 bytes earn 2,768
/// (`tests/granted_work.rs`).
/// REQ-7743 item 2: the processor time a stream may ask for by time, a
/// quarter of one of oldvga's cores (a unit being about a nanosecond
/// there), the share a channel's scripts are given for the NAPLPS drawing
/// they cause (the browser's `NAPLPS_DRAWING_WORK_PER_SECOND`). A page
/// scrolling at every tick, 60 a second, asks for 93,312,000 units a
/// second, 37 % of this: 0.947 milliseconds a scroll on
/// foundintelquiet4060 (`tests/work_calibration.rs`, release build, 16
/// December 2026; 1.83 nanoseconds a pixel there against oldvga's 3.1),
/// about 57 milliseconds a second there and 96 on oldvga. What the
/// allowance holds stays at most [`WORK_CAP`].
pub const GRANTED_WORK_PER_SECOND: u64 = 250_000_000;
const _: () = assert!(GRANTED_WORK_PER_SECOND >= 2 * TICKS_PER_SECOND * SCROLL_PIXEL_COST * PAGE_PIXELS);
/// The pixels of the page, for the assertion above.
const PAGE_PIXELS: u64 = crate::SCREEN_WIDTH as u64 * crate::SCREEN_HEIGHT as u64;

/// The steps of painting (one drawing's contents replayed at one place) a
/// picture keeps so that the next repaint can be partial; a scene of more
/// is painted whole each time. At about 64 bytes a step, kept twice while
/// two lists are compared, this is 2 MB.
/// Outside REQ-7743: it refuses nothing; past it a repaint is whole.
pub const MAX_DAMAGE_STEPS: usize = 16_384;
/// The most rectangles a picture's repaint is kept as: each is put back
/// and repainted on its own, so changes far apart do not repaint what lies
/// between them; past this the two whose joining adds least are joined.
/// Eight holds a key and a meter and a few names changed in one frame
/// (the music player's page, page-rules.md RULE-92) with room to spare,
/// and bounds the steps replayed for more than one rectangle.
/// Outside REQ-7743: it refuses nothing; past it rectangles are joined.
pub const MAX_DAMAGE_RECTANGLES: usize = 8;
/// How many steps ahead the repaint looks for a step that was added to or
/// taken from the list since the last picture, to match the rest; past
/// it, the two steps are both taken as changed. It bounds the comparison
/// at this many times [`MAX_DAMAGE_STEPS`], and a scene that shows or
/// hides a drawing of up to this many steps is matched exactly.
/// Outside REQ-7743: it refuses nothing; past it a step is taken as changed.
pub const DAMAGE_LOOKAHEAD_STEPS: usize = 64;

/// The work units of repainting numbered drawings a receiver may spend on
/// one picture each second ([`RepaintBudget`](crate::RepaintBudget)):
/// twice [`MAX_REBUILD_WORK`], so a picture at the cap of one repaint is
/// repainted twice a second, about 30 % of one of oldvga's cores.
/// REQ-7743 item 2: the processor share of repainting numbered drawings.
/// It is the one bound on animation's repainting (REQ-6368, REQ-6380).
/// The dearest real page over any 60 repaints in a row, about a second of
/// play, was page 541 at 97,026,270 units, 32.3 % of this; the music
/// player's pages 1.4 % at most.
pub const REPAINT_WORK_PER_SECOND: u64 = 2 * MAX_REBUILD_WORK;
/// The most repaint allowance a receiver holds for one picture: one
/// second's worth, so a picture left alone can be repainted at once
/// several times over, and no more is ever saved up.
/// REQ-7743 item 2, as [`REPAINT_WORK_PER_SECOND`]: one second's worth.
pub const REPAINT_WORK_HELD: u64 = REPAINT_WORK_PER_SECOND;

/// Numbered drawings of ReGIS v2 are named 1 to this (`docs/regis-v2.md`,
/// "The D command"); it is also the most that can exist.
/// REQ-7743 item 4: a drawing number is one ReGIS numeric value read
/// unsigned (manual chapter 1; `docs/regis-v2.md`, "The D command"); how
/// many drawings exist at once is [`MAX_DRAWING_RECORD_BYTES`]'s.
pub const MAX_DRAWING_NUMBER: u16 = 65_535;
/// Bytes of contents all numbered drawings may hold together: about 25
/// times the largest painting measured (`docs/regis-v2.md`, "Bounds").
/// REQ-7743 item 2: memory, measured against the corpus.
pub const MAX_DRAWING_CONTENT_BYTES: usize = 4 * 1024 * 1024;
/// Bytes of `D` operations and definitions that may wait for one commit: a
/// whole scene sent at once is its contents and about 3.4 MB of wrappers.
/// REQ-7743 item 2: memory, derived from [`MAX_DRAWING_CONTENT_BYTES`] and
/// the wrappers.
pub const MAX_STAGED_BYTES: usize = 8 * 1024 * 1024;
/// Bytes the records of the numbered drawings of one scene may hold
/// together, as [`DRAWING_RECORD_BYTES`] and [`DRAWING_EXTRAS_BYTES`]
/// charge them: the same 4 MiB the contents may hold, so that a stream of
/// drawings holds no more for their records than for their contents. A
/// drawing whose record would pass it is not made and fails its batch with
/// code 8 ([`CommitError::Drawings`](crate::CommitError::Drawings)). It
/// lets about 15,000 drawings exist at once (asserted below at 12,000 or
/// more on 64-bit targets), where a picture of the corpus uses hundreds;
/// without it 65,535 empty drawings, 447,643 bytes of stream, held 55 MB
/// (SOLVEDSECURITYISSUES 015).
/// REQ-7743 item 2: memory, measured as bytes.
pub const MAX_DRAWING_RECORD_BYTES: usize = 4 * 1024 * 1024;
/// The memory one numbered drawing's record holds in one scene, at most:
/// the record itself, its share of the nodes of the scene's map of
/// drawings and of its list of children, and the header of the
/// allocation that holds its contents when it has any (their bytes count
/// against [`MAX_DRAWING_CONTENT_BYTES`]). The committed and the staged
/// scene each hold their own.
/// REQ-7743 item 2: part of the derivation of the memory bound that
/// [`Terminal::held_bytes`](crate::Terminal::held_bytes) measures.
pub const DRAWING_RECORD_BYTES: usize = held_allocation(size_of::<crate::scene::Drawing>())
    .saturating_add(ordered_map_entry_bytes(size_of::<u16>(), size_of::<usize>()))
    .saturating_add(ordered_map_entry_bytes(size_of::<(u16, u16)>(), 0))
    .saturating_add(held_allocation(CONTENTS_HEADER_BYTES));
/// The memory the allocation that holds a drawing's frame list and label
/// holds, kept apart from its record and only once one of them is given;
/// the frame list's entries and the label's bytes are charged besides, at
/// their length.
/// REQ-7743 item 2, as [`DRAWING_RECORD_BYTES`].
pub const DRAWING_EXTRAS_BYTES: usize = held_allocation(size_of::<crate::scene::Extras>());
/// The most numbered drawings one scene can hold at once: as many records
/// as [`MAX_DRAWING_RECORD_BYTES`] pays for.
/// REQ-7743 item 2, derived from [`MAX_DRAWING_RECORD_BYTES`].
pub const MOST_DRAWINGS_HELD: usize = MAX_DRAWING_RECORD_BYTES / DRAWING_RECORD_BYTES;
/// The memory one animated drawing's entry holds in the receiver's
/// animation state ([`Terminal::set_animation`](crate::Terminal::set_animation))
/// and in an open batch's record of what it wrote over. Any committed
/// drawing may hold a state, so the states are bounded by the drawings
/// held and charged at this for each one (REQ-7743 item 2: memory,
/// measured as itself by [`Terminal::held_bytes`](crate::Terminal::held_bytes)).
pub const ANIMATED_ENTRY_BYTES: usize = ordered_map_entry_bytes(size_of::<u16>(), size_of::<crate::AnimationState>())
    .saturating_add(ordered_map_entry_bytes(size_of::<u16>(), size_of::<crate::scene::Written>()));

/// What the allocator adds to one allocation, at most, beyond the bytes
/// asked for: glibc's malloc keeps an 8-byte header and rounds a chunk up
/// to 16 bytes (up to 23 more), and macOS's rounds to 16; 32 covers both.
/// REQ-7743 item 2, part of the memory derivations.
pub const ALLOCATION_OVERHEAD_BYTES: usize = 32;
/// The counts in front of shared contents: the strong and the weak count.
/// Not a bound: a fact of the shared pointer, used by the derivations.
const CONTENTS_HEADER_BYTES: usize = 2 * size_of::<usize>();
/// The entries one node of the standard library's ordered map and set
/// holds: its B-tree has B = 6, so a node holds up to 2B - 1.
/// Not a bound: a fact of the standard library, used by the derivations.
const ORDERED_MAP_NODE_ENTRIES: usize = 11;
/// The entries every node of those trees but the root holds at least,
/// B - 1, which insertion and removal both keep.
/// Not a bound, as [`ORDERED_MAP_NODE_ENTRIES`].
const ORDERED_MAP_LEAST_ENTRIES: usize = 5;

/// The memory one allocation of `bytes` holds, at most.
pub(crate) const fn held_allocation(bytes: usize) -> usize {
    bytes.saturating_add(ALLOCATION_OVERHEAD_BYTES)
}

/// The memory a vector's allocation holds: none until it has room.
pub(crate) fn vector_bytes<T>(vector: &alloc::vec::Vec<T>) -> usize {
    match vector.capacity() {
        0 => 0,
        capacity => held_allocation(capacity.saturating_mul(size_of::<T>())),
    }
}

/// The memory an ordered map with keys of `key` bytes and values of
/// `value` bytes (a set has none) holds for each entry, at most, its root
/// aside: a node is at most a branch node (a parent pointer, two 16-bit
/// counts, its keys and values and one edge more than its entries), and
/// every node but the root holds at least [`ORDERED_MAP_LEAST_ENTRIES`].
pub(crate) const fn ordered_map_entry_bytes(key: usize, value: usize) -> usize {
    let pointer = size_of::<usize>();
    let entries = ORDERED_MAP_NODE_ENTRIES.saturating_mul(key.saturating_add(value));
    let edges = ORDERED_MAP_NODE_ENTRIES.saturating_add(1).saturating_mul(pointer);
    let node = pointer.saturating_add(size_of::<[u16; 2]>()).saturating_add(entries).saturating_add(edges);
    held_allocation(node.next_multiple_of(pointer)).div_ceil(ORDERED_MAP_LEAST_ENTRIES)
}

/// The memory a map's root node holds when it is the only node, at most;
/// [`ordered_map_entry_bytes`] counts every other node.
pub(crate) const fn ordered_map_root_bytes(key: usize, value: usize) -> usize {
    ordered_map_entry_bytes(key, value).saturating_mul(ORDERED_MAP_LEAST_ENTRIES)
}

/// The memory one interpreter's working state can hold besides its
/// structure and its macrographs, at most: a macrograph definition in
/// progress and the macrograph bodies grown by doubling (twice
/// [`MAX_MACROGRAPH_BYTES`] each), a polygon fill's vertices grown by
/// doubling, a quoted string and an extent kept by the lexer (each held
/// twice, as read and as a token), a frame list being read, the events
/// and replies of one feeding call, and `SMALL_STACK_ENTRIES` entries of the small stacks, each
/// entry at most `SMALL_STACK_ENTRY_BYTES`.
/// REQ-7743 item 2, part of the derivation of [`MAX_HELD_BYTES`].
pub const INTERPRETER_HEAP_BYTES: usize = (4 * MAX_MACROGRAPH_BYTES + MACROGRAPHS * ALLOCATION_OVERHEAD_BYTES)
    .saturating_add(held_allocation(2 * MAX_FILL_VERTICES * size_of::<crate::geometry::Point>()))
    .saturating_add(2 * held_allocation(2 * MAX_STRING_BYTES))
    .saturating_add(2 * held_allocation(2 * MAX_EXTENT_BYTES))
    .saturating_add(held_allocation(MAX_FRAME_ENTRIES * size_of::<u16>()))
    .saturating_add(held_allocation(MAX_EVENTS * size_of::<crate::Event>()))
    .saturating_add(MAX_REPLY_BYTES.saturating_add(MAX_EVENTS * ALLOCATION_OVERHEAD_BYTES))
    .saturating_add(SMALL_STACK_ENTRIES * held_allocation(SMALL_STACK_ENTRY_BYTES));
/// Entries of the small stacks an interpreter keeps: saved positions, saved
/// text controls, open parentheses, macrograph calls and a curve's points
/// (each in its own vector).
/// REQ-7743 item 2, derived from the stacks' own bounds.
const SMALL_STACK_ENTRIES: usize =
    MAX_POSITION_STACK + MAX_TEXT_STACK + MAX_NESTING + MAX_MACROGRAPH_DEPTH + 2 * CURVE_WINDOW + 16;
/// The largest entry of those stacks, asserted against each entry type
/// where the type is defined.
/// REQ-7743 item 2: the largest entry, asserted where each type is defined.
pub(crate) const SMALL_STACK_ENTRY_BYTES: usize = 64;

/// The memory a [`Terminal`](crate::Terminal) or a
/// [`Validator`](crate::Validator) holds, at most, besides the font and
/// the provided sets its caller gives it (which
/// [`Terminal::held_bytes`](crate::Terminal::held_bytes) counts as given):
/// its own structure; the committed and the staged scene, each with
/// [`MAX_DRAWING_RECORD_BYTES`] of records and
/// [`MAX_DRAWING_CONTENT_BYTES`] of contents; a definition being received;
/// the receiver's per-drawing painting state; two interpreters (the
/// stream's and the one that replays drawings) and a third copy of the
/// macrographs; the roots of the scene's maps; the two scenes' titles, each
/// a string at most; and three copies of the loadable character sets, once
/// loaded. About 22 MB on a
/// 64-bit target. A server counts each reader at
/// [`Terminal::held_bytes`](crate::Terminal::held_bytes), or at this
/// figure without asking (SOLVEDSECURITYISSUES 015).
/// REQ-7743 item 2: the memory bound itself, derived above.
pub const MAX_HELD_BYTES: usize = size_of::<crate::Validator>()
    .saturating_add(2 * (MAX_DRAWING_RECORD_BYTES + MAX_DRAWING_CONTENT_BYTES))
    .saturating_add(held_allocation(MAX_DRAWING_CONTENT_BYTES))
    .saturating_add(crate::scene::most_painting_state_bytes())
    .saturating_add(2 * INTERPRETER_HEAP_BYTES + MAX_MACROGRAPH_BYTES + MACROGRAPHS * ALLOCATION_OVERHEAD_BYTES)
    .saturating_add(crate::scene::MAP_ROOTS_BYTES)
    .saturating_add(2 * held_allocation(MAX_STRING_BYTES))
    .saturating_add(LOADABLE_COPIES * crate::machine::LOADABLE_SETS * crate::font::MOST_LOADABLE_HEAP_BYTES);
/// The copies of the loadable sets a terminal holds: the stream's
/// interpreter's, the replaying interpreter's and the committed tables'.
/// Not a bound: how many copies the code keeps, for the derivation.
const LOADABLE_COPIES: usize = 3;

/// Drawings nested through parent, source, look and frame links: how deep
/// a chain of them the commit accepts.
/// REQ-7743 item 2: the stack. The commit's measure of work, painting,
/// the bounds of a drawing and the advance of gradual painting each
/// recurse a level for each drawing nested, on the caller's stack, so the
/// cap is `NESTING_STACK_BYTES` divided by `NESTING_LEVEL_STACK_BYTES`
/// (524,288 ÷ 496 = 1,057), rounded down to 1,000. The nesting check
/// keeps its path on the heap and the walks up a parent chain loop, at
/// constant work a link, and picking reads the pick record, whatever the
/// depth.
pub const MAX_DRAWING_DEPTH: usize = 1_000;
/// The stack nested drawings may take: half of the least stack the
/// renderer runs on, the other half left to the program that calls it.
/// The least is the main thread of a Windows program, 1 MiB (the MSVC
/// linker's default `/STACK` reserve, which Rust leaves as it is): the
/// browser's decoder paints on its main thread, as `neottx` and
/// `regis-render` do. On Linux and macOS a main thread has 8 MiB, and the
/// browser's script host paints on a thread of 8 MiB
/// (`SCRIPT_STACK_BYTES`).
/// REQ-7743 item 2: the stack, derived above.
const NESTING_STACK_BYTES: usize = 512 * 1024;
/// The stack each level of nesting takes, at most: the commit's measure of
/// work, which takes the most of the paths that recurse. Measured
/// 5 December 2026 on oldvga and on chunko (both `x86_64` Linux, the same
/// figures on each) by the least thread stack, found by halving, on which
/// a chain of 1,024 and of 4,096 drawings commits, paints, advances its
/// gradual painting and gives its bounds: (2,050,319 − 526,595) ÷ 3,072 =
/// 496 bytes a level built as the browser builds (its release profile),
/// 464 built as this workspace's release profile and as `neottx`'s, alike
/// for chains through parents, sources and frames. A debug build takes
/// 928 to 1,456 (chunko). Windows and `aarch64` are not measured: the
/// half of the stack left to the caller is the margin for them.
/// REQ-7743 item 2: the measurement the cap is derived from.
const NESTING_LEVEL_STACK_BYTES: usize = 496;
const _: () = assert!(MAX_DRAWING_DEPTH * NESTING_LEVEL_STACK_BYTES <= NESTING_STACK_BYTES);
/// Work units one repaint of every visible numbered drawing may cost:
/// about 150 ms on oldvga. REQ-7743 item 2. Of the real pages, the dearest
/// single repaint was 6,250,191 units (regisdemo page 323, 4.2 %). Of the
/// gallery's pictures each made one numbered drawing, 1,293 commit and 6
/// are refused for their size ([`MAX_DRAWING_CONTENT_BYTES`]), as before;
/// the dearest repaints are the gnuplot plots of 3.3 to 3.8 MB, at most
/// 136,424,628 units (`gnuplot-svg/image-02`, 90.9 %), timed at 153 ms,
/// 1.12 nanoseconds a unit. That plot is the cost of the balance: it would
/// be refused at the 135 million this was before, and a plot a tenth
/// larger would be refused at this, though still within
/// [`MAX_DRAWING_CONTENT_BYTES`]; no channel sends such a drawing. When a
/// unit was a pixel the 135 million held a repaint of lines to about two
/// seconds.
pub const MAX_REBUILD_WORK: u64 = 150_000_000;
/// Work units each byte of a numbered drawing's contents costs each time
/// the drawing is painted: reading it again. A weight measured as those of
/// the section "The work weights" below are: a repaint of a drawing of
/// 387,411 bytes of moves took 27.5 nanoseconds a byte (REQ-7743 item 2:
/// replay work).
pub const DRAWING_BYTE_COST: u64 = 27;
/// Work units each numbered drawing costs each time it is painted, with or
/// without contents, so that empty drawings reused many times over are
/// paid for: a repaint of 4,000 empty drawings took 544.5 nanoseconds a
/// drawing (REQ-7743 item 2, as [`DRAWING_BYTE_COST`]).
pub const DRAWING_VISIT_COST: u64 = 544;

/// The layers of a picture, drawn in this order: 0 the background, 1 the
/// scene, 2 the sprites, 3 the overlay (animation.md, ANIM-12). A
/// top-level numbered drawing names its layer with the attribute `G`.
/// REQ-7743 item 4: NeoTeletext's own picture format, ANIM-12.
pub const LAYERS: u8 = 4;
/// The layer of a numbered drawing that names none (ANIM-10): the scene.
/// REQ-7743 item 4: ANIM-10.
pub const DEFAULT_LAYER: u8 = 1;
/// The entries a drawing's frame list, `F(...)`, may hold: as many as an
/// animation state's frame number can name, 65,536. The frame number is
/// two bytes ([`AnimationState::frame`](crate::AnimationState::frame), the
/// `u16` of the engine's ANIMATE operations and its rule-table `MAX_FRAME`,
/// DEC-8346 items 1 and 5; it was one byte, 256 entries, TODO-7749), so an
/// entry past the 65,536th could never be painted (REQ-7743 item 4: the
/// format's frame number). The list's memory is charged at its length
/// against [`MAX_DRAWING_RECORD_BYTES`] (REQ-7743 item 2), so this count
/// costs nothing of its own; a list being read holds at most 131,072
/// bytes, part of [`INTERPRETER_HEAP_BYTES`].
pub const MAX_FRAME_ENTRIES: usize = u16::MAX as usize + 1;
/// The ticks of the presentation clock in a second (ANIM-1); also the
/// ticks of a v1 time delay (manual chapter 2, "Time Delay").
/// REQ-7743 item 4: ANIM-1, and the manual's ticks (chapter 2).
pub const TICKS_PER_SECOND: u64 = 60;
/// The work units a second that one unit of the paint rate attribute,
/// `T`, paints: `T1` is a pen moving 100 pixels a second (DEC-6382 item
/// 1; ANIM-15), so 100 points of a line. Since the weights were measured
/// in time (TODO-8205), every other kind of drawing paints at the speed
/// its time allows beside a line's: a filled area, whose pixel costs a
/// twelfth of a line's point, paints 24 times as fast as when a pixel cost
/// two units and a point one.
/// Not a bound: the unit of the attribute (DEC-6382 item 1).
pub const PAINT_RATE_UNIT: u64 = PEN_PIXELS_A_SECOND * POINT_COST;
/// The pixels of a line `T1` paints in a second (DEC-6382 item 1).
const PEN_PIXELS_A_SECOND: u64 = 100;
/// The largest paint rate: a 16-bit signed value, as every attribute is
/// (DEC-6382 item 1; ANIM-10).
/// REQ-7743 item 4: one 16-bit signed attribute value (manual chapter 1).
pub const MAX_PAINT_RATE: u16 = 32_767;
/// The numbered drawings a receiver may watch at once for their painting
/// finishing ([`Terminal::watch_painted`](crate::Terminal::watch_painted);
/// DEC-7031 items 2 and 4): as many as one page's rule table may name in
/// its "painted" triggers, the engine's `MAX_PAINT_WATCHED`, which a
/// caller linking both asserts equal. Reports are of watched drawings
/// alone, so their number in any one call is bounded by this.
/// REQ-7743 item 2: the list's memory (`MOST_WATCHED_BYTES`, 4 bytes a
/// drawing), the reports of one call, and the time of finding at each
/// tick whether each watched drawing has become whole. 32 before 16
/// December 2026, the engine's figure, never measured; raised under
/// DEC-8338 (the limits audit's R-3) from the measurement of
/// `tests/watch_cost.rs`, at its worst (every watched drawing at the
/// bottom of a chain of 999 parents whose top is being painted): a walk
/// up each watched drawing's chain cost 26.7 microseconds a drawing a
/// tick on foundintelquiet4060, 0.85 milliseconds for 32 and 27 for
/// 1,024; since the walks share what they find (`scene/watch.rs`),
/// 0.246 milliseconds a tick for 1,024 (240 nanoseconds each, against 69
/// nanoseconds a tick with nothing watched), 0.098 for 32, about 0.42 on
/// oldvga at the scrolls' ratio of the two machines (1.83 nanoseconds a
/// pixel against 3.1): 2.5 % of a tick of 1/60 second.
pub const MAX_WATCHED_PAINTINGS: usize = 1024;
/// Bytes of a stream a [`Replay`](crate::Replay) holds while it feeds
/// them at a pace (DEC-7031 items 1 to 3): 8 MiB, the figure the NAPLPS
/// renderer holds for a stream that is waiting, which a receiver linking
/// both asserts equal. A push that would hold more ends the pacing and
/// feeds everything at once, so a replay holds no more than this and
/// lasts no longer than this many bytes take at its pace: 16,777,216
/// ticks at 30 bytes a second, the slowest line a page may state.
/// REQ-7743 item 2: memory held while pacing; past it the pacing ends and
/// nothing is refused. 256 KiB before 16 December 2026, never measured;
/// raised under DEC-8338 (the limits audit's N-3) so that a picture's
/// whole stream (the engine's `MAX_PICTURE_STREAM_BYTES`, 1 MiB) is paced
/// whole with room over it, at the figure agreed with the NAPLPS
/// renderer's under the owner's memory principle (DEC-8338 item 4): four
/// replays at this cap, a channel's decoder's four sub-pages, made the process's
/// resident size grow by 36,257,792 bytes, 33,554,432 of them the bytes
/// held and the rest the terminals and screens made beside them
/// (`tests/held_measure.rs`, foundintelquiet4060, 16 December 2026): a
/// replay's vector grows by doubling to the cap and no further.
pub const MAX_REPLAY_HELD_BYTES: usize = 8 * 1024 * 1024;

/// The alphabet of the first of NeoTeletext's provided character sets:
/// `T(A100)` selects set 0 and `T(A154)` set 54 (`docs/regis-v2.md`,
/// "Provided character sets"; renderer-parity.md PAR-12). The VT340's own
/// alphabets are 0 to 3 (manual chapter 7, "Select Character Set"), so the
/// numbers between stay unused.
/// REQ-7743 item 4: NeoTeletext's alphabet numbering (PAR-12).
pub const FIRST_PROVIDED_ALPHABET: u8 = 100;
/// The provided character sets (DEC-6669 item 1): the engine's
/// `FONT_SET_COUNT`, which each caller linking both asserts equal.
/// REQ-7743 item 2: the count is the table.
pub const PROVIDED_SETS: u8 = 55;
/// The positions of a provided set: 2/0 to 7/15, as every teletext set has.
/// REQ-7743 item 4: the 96 positions of a teletext set, asserted below.
pub const PROVIDED_SET_POSITIONS: usize = 96;
/// The widest glyph of a provided set, in pixels: one `u16` row (the
/// engine's glyphs are 12 wide).
/// REQ-7743 item 2: one `u16` a glyph row, asserted below; the caller's data.
pub const MAX_PROVIDED_GLYPH_WIDTH: u8 = 16;
/// The tallest glyph of a provided set, in pixels (the engine's are 20).
/// REQ-7743 item 2: the caller's glyph memory, above the engine's 20.
pub const MAX_PROVIDED_GLYPH_HEIGHT: u8 = 32;

// A glyph row is one u16, its most significant used bit the left pixel.
const _: () = assert!(MAX_PROVIDED_GLYPH_WIDTH as u32 == u16::BITS);
// 2/0 to 7/15.
const _: () = assert!(PROVIDED_SET_POSITIONS == 0x80 - 0x20);
// The last provided alphabet, 154, fits the u8 the alphabets are named in.
const _: () = assert!(FIRST_PROVIDED_ALPHABET as u32 + PROVIDED_SETS as u32 - 1 == 154);

/// Events one feeding call returns; later ones are dropped.
/// REQ-7743 item 2: the per-call event buffer, counted in
/// [`INTERPRETER_HEAP_BYTES`]; past it a call reports `LimitReached`.
pub const MAX_EVENTS: usize = 1024;
/// Bytes of font text [`crate::Font::parse`] accepts.
/// REQ-7743 item 2: a font file the caller reads; the fonts of
/// `fonts/` are about 18.5 KB, 56 times less.
pub const MAX_FONT_BYTES: usize = 1024 * 1024;
/// Parameter digits kept from a device control string's introducer.
/// REQ-7743 item 2: digits kept of a number that ReGIS reads as 0 to 3.
pub const MAX_DCS_PARAMETER: u32 = 9999;
/// Bytes of report replies that can be saved up; one more is earned for
/// each byte fed, so replies never outweigh the input by more than this.
/// REQ-7743 items 3 and 1: replies never outweigh the input by more than
/// this, an amplification bound towards whoever receives reports
/// (SOLVEDSECURITYISSUES 003, 009).
pub const MAX_REPLY_BYTES: usize = 4096;
// The cap on records lets a scene hold many more drawings than a picture
// of the corpus uses.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(MOST_DRAWINGS_HELD >= 12_000);
// The two scene caps are the same figure, as their documents say.
const _: () = assert!(MAX_DRAWING_RECORD_BYTES == MAX_DRAWING_CONTENT_BYTES);

/// Ticks of delay that can be saved up (one minute); one more is earned
/// for each byte fed.
/// REQ-7743 item 1: a stream cannot hold a caller that blocks on
/// `Event::Wait` for hours (SOLVEDSECURITYISSUES 006, 009). One minute is
/// not measured; the browser plays no ReGIS delay, so it binds only callers
/// such as `regis-render`.
pub const MAX_SAVED_WAIT_TICKS: u32 = 3600;
/// # The work weights
///
/// Everything drawing does is charged in work units, and one unit is about
/// one nanosecond of oldvga's time (an Intel Core i3-4130, the reference
/// machine of REQ-7743) whatever draws, so that each bound in units is a
/// bound in time (TODO-8205, DEC-8220). Until 14 December 2026 a unit was a
/// pixel visited: 0.45 nanoseconds in a fill and 15 in a line, so the same
/// bound held lines to thirty times the time it held fills to.
///
/// Each weight is the time its item took on oldvga, measured on
/// 14 December 2026 in a release build by `tests/work_calibration.rs`
/// (`cargo test --release -p regis --test work_calibration -- --ignored
/// --nocapture`): the fastest of nine runs of a picture of one kind of
/// drawing, after a second and a half of warming the processor, less the
/// time of reading its bytes (31 nanoseconds a byte, timed on a picture of
/// moves alone) and of what else it was charged for, over the items it was
/// charged for; the fastest of two runs of the whole measurement whose
/// reading was undisturbed by another program. A weight is that time
/// rounded to a whole nanosecond, or where one weight stands for several
/// measured cases, the dearest of them unless it says otherwise.
///
/// Work units each point of a line, arc or curve costs: lines across the
/// screen took 11.8 nanoseconds a pixel, vertical ones 11.4, patterned ones
/// 12.7, and the long spans of curves 11.6.
pub const POINT_COST: u64 = 12;
/// Work units each pixel shaded from a line to its reference line costs,
/// beside the line's own points: 7.6 nanoseconds a pixel.
pub const SHADE_PIXEL_COST: u64 = 8;
/// Work units each pixel shaded with a shading character costs, beside the
/// line's own points: 16.7 nanoseconds a pixel, each pixel finding its
/// bit of the character by divisions.
pub const SHADE_TILE_PIXEL_COST: u64 = 17;
/// Work units an arc pays for each degree it turns through, before the
/// steps are taken (SOLVEDSECURITYISSUES 007): circles of radius 1 and 2,
/// whose chords are a pixel or none, took 15.3 nanoseconds a degree.
pub const ARC_STEP_COST: u64 = 15;
/// Work units each chord of an arc costs beside its points: circles of
/// radius 150 to 260, which have a chord for each degree, took 20.5 to 21.2
/// nanoseconds a chord over their degrees and points.
pub const ARC_CHORD_COST: u64 = 21;
/// Work units an interpolated curve pays for each straight piece of a
/// span, before drawing it: an evaluation of the cubic and the piece's
/// start. A span's pieces are set by its length alone, and this is what
/// bounds them (REQ-7743 item 2). Spans of 2 pixels, four pieces each, took
/// 55.9 to 56.2 nanoseconds a piece over their points.
pub const CURVE_PIECE_COST: u64 = 56;
/// Work units each pixel of a character cell costs when its blank pixels
/// are not written (overlay and complement writing). With
/// [`CHARACTER_COST`], each size measured is charged at least its time:
/// 845 nanoseconds a character at size 1 (cell of 160 pixels, charged
/// 890), 2,048 at size 2 (480, charged 2,170), 4,320 at size 3 (1,080,
/// charged 4,570) and 15,867 at size 6 (4,320, charged 17,530).
pub const CELL_PIXEL_COST: u64 = 4;
/// Work units each pixel of a character cell costs when its blank pixels
/// are written too (replace and erase writing), with [`CHARACTER_COST`]:
/// 1,537 nanoseconds a character at size 1 (cell of 180 pixels, charged
/// 1,690), 9,467 at size 3 (1,215, charged 9,970), 33,588 at size 6 (4,860,
/// charged 39,130) and 108,875 at size 12 (19,440, charged 155,770). Seven
/// would charge size 3 less than its time.
pub const BLANK_WRITING_CELL_PIXEL_COST: u64 = 8;
/// Work units each character costs beside its cell: finding its shape and
/// placing it, the part of a size-1 character's time its cell does not
/// account for (845 − 4 × 160 = 205 nanoseconds written over, 1,537 − 8 ×
/// 180 = 97 replacing), rounded up to cover both with a margin.
pub const CHARACTER_COST: u64 = 250;
/// Work units each pixel of a filled polygon's bounding box costs, to mark
/// and to write it: 0.91 nanoseconds a pixel for fills of four corners.
pub const FILL_PIXEL_COST: u64 = 1;
/// Work units each filled polygon costs beside its pixels, edges and
/// crossings, for setting up its marks and its outline: 20,000 fills of 4
/// by 2 pixels each took 395 to 404 nanoseconds more than reading them and
/// what the other fill weights count.
pub const FILL_COST: u64 = 400;
/// Work units each pixel of a filled polygon's bounding box costs when it
/// is written with a shading character, to mark it and to find its bit of
/// the character and write it: such fills of four corners took 3.25
/// nanoseconds a box pixel where plain ones took 0.88, so 1 + 3.25 − 0.88,
/// rounded down, the 0.4 left over being under a tenth of the whole.
pub const FILL_TILE_PIXEL_COST: u64 = 3;
/// Work units each corner of a filled polygon costs on each pixel row of
/// its box: the test of its edge against the row. Filled circles of radius
/// 100 took 1.4 nanoseconds a test over their pixels and outlines, rounded
/// up.
pub const FILL_EDGE_TEST_COST: u64 = 2;
/// Work units each crossing of a filled polygon's edge with a pixel row
/// costs: placing it, sorting it among the row's and marking the run it
/// starts or ends. Stars of 200 corners took 26.7 nanoseconds a crossing
/// over their pixels, tests and outlines, and combs of 1,000 corners, whose
/// every row crosses every tooth, 18.1.
pub const FILL_CROSSING_COST: u64 = 27;
/// Work units each pixel of a filled polygon's outline costs, wherever it
/// lies, since an edge can be far longer than the page: triangles three
/// pixels high reaching 30,000 pixels off the screen took 2.3 nanoseconds a
/// pixel of outline.
pub const FILL_OUTLINE_PIXEL_COST: u64 = 2;
/// Work units an erase of the page costs: 16.5 microseconds a page.
pub const ERASE_COST: u64 = 16_500;
/// Work units each pixel of the page costs when it is scrolled: 3.1
/// nanoseconds a pixel.
pub const SCROLL_PIXEL_COST: u64 = 3;
/// Work units each byte executed out of a macrograph costs, so that a short
/// invocation cannot buy unbounded reading (SOLVEDSECURITYISSUES 008,
/// 009): 22.6 nanoseconds a byte expanded, the call's own bytes read
/// apart.
pub const EXPANSION_COST: u64 = 23;
