# Limits that apply to ReGIS pages

An inventory of every limit a page drawn in ReGIS meets in NeoTeletext, read from the code as it stood on 16 November 2026. It was made at the owner's request, to decide which limits should be part of the sandbox's constraints. Nothing here changes a limit.

## What this covers

- The ReGIS renderer, the server, the wire and the browser, for pages drawn in ReGIS.
- **Not covered:** the teletext-side limits (page and sub-page counts, links on a teletext page, cookies, the server's budgets for each connection). They were not re-read for this inventory.
- **Not covered:** the audio limits.

## The picture

| Limit | Value | Where |
|---|---|---|
| Size | 960 × 540 pixels (DEC-7789; the VT340's own is 800 × 480) | renderer |
| Text grid | 60 columns by 27 rows of 16 × 20 cells (`TEXT_COLUMNS`, `TEXT_ROWS`; DEC-7792 item 9) | renderer |
| Colours | 16 from a colour map | renderer |
| Graphics pages | 2 | renderer |
| Coordinates | −32,768 to 32,767 | renderer |

## ReGIS v1 drawing

Constants in `crates/regis/src/limits.rs`.

| Limit | Value |
|---|---|
| Macrographs | 26, 1,048,576 bytes in all (16,384 before 16 December 2026, DEC-8338), nested 16 deep |
| Quoted string | 1,024 bytes |
| Polygon fill | 4,096 corners |
| Parenthesis nesting | 32 |
| Position stack | 16 (the manual's) |
| Text stack (`T(B)`) | 1,024 (16 before 16 December 2026, DEC-8338; the manual gives no depth) |
| Character cell side | 2,560 pixels |
| Pattern multiplier | 16 |
| Curve pieces between points | One for each 6 pixels of the span, at least 4; each paid 56 work units from the drawing allowance before it is drawn (DEC-7745; weight measured 14 December 2026, TODO-8205) |
| Drawing allowance | 346 work units earned per byte received, and up to 250,000,000 a second a receiver may grant by time (`GRANTED_WORK_PER_SECOND`, `Terminal::grant_work`, DEC-8338), 50,000,000 held; a work unit is about a nanosecond of drawing on oldvga, so at most about 50 ms of drawing at once (TODO-8205, DEC-8220) |
| Font file | 1 MB |
| Reply to the host | 4,096 bytes |
| Events returned per feed | 1,024 |

## ReGIS v2 numbered drawings

Constants in `crates/regis/src/limits.rs`.

| Limit | Value |
|---|---|
| Drawing numbers | 1 to 65,535 |
| All drawings' contents together | 4 MB |
| All drawings' records together (`MAX_DRAWING_RECORD_BYTES`), each charged `DRAWING_RECORD_BYTES` (281 bytes on a 64-bit target), 64 more once it has a label or a frame list (`DRAWING_EXTRAS_BYTES`), and a frame list's entries and a label's bytes at their length | 4 MB, about 15,000 drawings at once (`MOST_DRAWINGS_HELD`); past it the commit fails with code 8 |
| What a terminal or validator holds (`MAX_HELD_BYTES`), besides the font and provided sets its caller gives; each reports its own figure with `held_bytes()` | 33,750,996 bytes on a 64-bit target (24,263,764 before 16 December 2026, when the macrographs grew to 1 MiB and the text stack to 1,024, DEC-8338; 22,751,666 before 4 December 2026, when every drawing became able to hold animation state) |
| Bytes waiting for one commit | 8 MB |
| Nesting through parents, sources, looks and frames | 1,000, from the stack painting may take (16 before 5 December 2026; REQ-7743) |
| Work of one repaint | 150,000,000 units, about 150 ms on oldvga (TODO-8205) |
| Cost per drawing painted, and per byte replayed | 64 units each |
| Steps kept for partial repaint | 16,384 (more means a whole repaint every time) |
| Rectangles of one partial repaint | 8 (more are joined); a step added or taken away is matched 64 steps ahead |
| Repaint budget | 300,000,000 units a second, 300,000,000 held: about 30 % of one of oldvga's cores |

## ReGIS v2 animation

Added on 18 November 2026 with the renderer's animation (REQ-6530; neoteletext-common `docs/animation.md`, ANIM-16). Constants in `crates/regis/src/limits.rs`. The renderer keeps the first four; the receiver keeps the rest, which are about time.

| Limit | Value | What happens past it |
|---|---|---|
| Layers (`LAYERS`) | 4 | A `G` above 3 is malformed: the commit fails with code 7 |
| Entries in a frame list (`MAX_FRAME_ENTRIES`) | 256, as many as the one-byte frame number can name (16 before 4 December 2026, DEC-7745); held at its length against the records cap | A 257th is malformed: the commit fails with code 7 |
| Paint rate (`MAX_PAINT_RATE`) | 32,767, each unit 1,200 work units a second, 100 points of line (`PAINT_RATE_UNIT`) | A greater rate is malformed: the commit fails with code 7 |
| A drawing's label, `U`, and a picture's title, `D(T'...')` | 1,024 bytes each, plain text: the string bound `MAX_STRING_BYTES` (64 before 4 December 2026, DEC-7745), held at its length against the records cap | Longer, or holding a backspace, tab, line feed or carriage return: malformed, the commit fails with code 7 |
| Default paint rate (`Terminal::set_default_paint_rate`) | 0 for none, else 1 to 32,767 (`MAX_PAINT_RATE`) | A greater rate is taken as 32,767 |
| Drawings watched for their painting finishing (`MAX_WATCHED_PAINTINGS`) | 1,024 (32 before 16 December 2026, DEC-8338) | The list is refused whole and the watched drawings stay as they were |
| Bytes a replay holds while it feeds them at a pace (`MAX_REPLAY_HELD_BYTES`) | 8,388,608 (262,144 before 16 December 2026, DEC-8338) | Pacing ends: everything held and pushed is fed at once |
| Drawings holding animation state | Any committed drawing, each state charged `ANIMATED_ENTRY_BYTES` (104 bytes on a 64-bit target) in `held_bytes()` and `MAX_HELD_BYTES` (the count of 64 was removed on 4 December 2026, DEC-7745) | — |
| Drawings cycling their frames | Any; the receiver paces the repainting by its repaint budget (the count of 16 was removed on 4 December 2026, DEC-7745) | A frame whose turn passes unpainted is skipped (ANIM-16) |
| Showing a drawing the stream hid | The scene must still cost no more than 150,000,000 units to repaint | The shown part of the state is refused |

## Server and wire

| Limit | Value |
|---|---|
| ReGIS in one program message | 1 MB |
| ReGIS in one record | 8,174 bytes |
| Drawing links per sub-page | 64 |
| Link target | 8,004 bytes |
| Cursor drawings per sub-page | 1 |

## Browser

| Limit | Value | What happens past it |
|---|---|---|
| ReGIS sub-pages kept by a channel's decoder | 4 | The one fed longest ago is forgotten |
| Clickable drawings per picture | 1,024 | All hover, looks, links and picking stop, silently |
| Pick record runs per picture | 12,000 | Same: all stop, silently |
| Pick records kept by the trusted core | 16 pages | The lowest page is forgotten |
| Drawing-link sets kept | 16 pages | The lowest page is forgotten |
| Hover and pressed looks | 1 of each per drawing | — |
| Cursor blink | 530 ms half-period, fixed | — |
| Link click dwell | 500 ms | The click is refused |

A run is one drawing's pixels along one row of the picture. Many small separate clickable drawings (a grid, a keyboard of small keys, a chart of thin marks) are what use runs up. The two silent bounds are recorded as rdm TODO-6386.

## Input

| Limit | Value |
|---|---|
| Pointer precision | One picture pixel when the picture is shown 960 wide or more; coarser when shown smaller |
| Hover events | Mouse or pen only, never a finger |

## Observations for the sandbox

- **Most of the v2 caps are far above what a page uses.** The dearest demonstration page repaints for about 6.3 million work units against a cap of 150 million, and a few kilobytes against 4 MB. They are safety limits, not creative constraints.
- **The limits an author actually meets are the plain ones:** 16 colours, 960 × 540, 64 links, and the two silent pick-record bounds.
- **Constraints that force creativity would be new, much lower numbers,** for example a few hundred drawings, a small total byte size for a page, or a repaint budget low enough to feel. Those are design choices; the code would take them as changed constants.
