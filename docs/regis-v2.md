# ReGIS v2: proposal

Nov 14, 2026 · @Andrew Stuart

## Summary

ReGIS v2 is ReGIS v1, unchanged, plus one command that lets a drawing be numbered so the display can move, hide, replace, reorder and delete it. No drawing command, pixel, colour or text behaviour changes.

The changes, all additive:

1. One new command, `D`, to define, change and delete numbered drawings.
2. Attributes per numbered drawing: position, depth, visible, parent, source, detectable, clip rectangle; since 16 November 2026 the hover look and the pressed look; since 18 November 2026 the layer, the alternative look, the frame list, the paint rate and the label a screen reader speaks.
3. The renderer keeps numbered drawings and repaints the screen itself when one changes.
4. Commit: staged changes appear together, or are rejected together.
5. A defined starting state for each numbered drawing, so nothing leaks between them.
6. Screen, load and report commands are ignored inside a numbered drawing.
7. A pick record names the drawing under each pixel, so a screen position can be resolved to a drawing.
8. Since 18 November 2026, animation by the receiver: an animation state it sets on numbered drawings, four layers, frame lists and a paint rate (see Animation).
9. Since 18 November 2026, a title the picture carries for page lists, `D(T'...')` (see Title).
10. Since 19 November 2026, NeoTeletext's 55 provided character sets as text alphabets 100 to 154, with the plain Arabic-script sets joined (see Provided character sets).

This document covers the language and the renderer only. How the bytes are carried, how input reaches the application, and how a server keeps and resends a scene are outside its scope: the system that embeds the renderer defines them.

## Requirements

These are the constraints the design was held to.

- **Backward compatible.** The renderer must render existing ReGIS exactly as it does today.
- **No change to graphical capability.** v2 changes how the system works, not what can be drawn.
- **Easier applications.** The purpose is to make it easy to change what is on the display.
- **Minimal.** Good features stay, but there is one way to do each thing.
- **Carried over from the platform proposal:** no raster images, no code on the client. The proposal's third constraint, no client-side animation, was withdrawn by the owner on 18 November 2026 (DEC-6524): the receiver now moves, shows, hides, reorders and cycles numbered drawings and paints them gradually (see Animation). It still runs no code from the page.

## Model

The screen is the v1 picture with numbered drawings laid over it. It is 960 by 540 pixels, NeoTeletext's own screen (DEC-7789), wider than the VT340's 800 by 480; default addressing covers it one pixel a unit.

- **Base.** Any command outside a numbered drawing executes immediately on the bitmap, as today. A stream with no `D` command takes the existing code path, so compatibility holds by construction.
- **Numbered drawings.** Each holds ordinary ReGIS commands, kept by the renderer and replayed when the screen needs repainting. They appear over the base in depth order.

A v2 application puts its background in a numbered drawing at the lowest depth, so the whole picture is described by its numbered drawings and the shared tables. The base exists for v1 streams.

There is one kind of numbered drawing. The things an application needs are uses of it, not separate types:

| Application need | How it is made |
| --- | --- |
| Reusable symbol (master) | A hidden drawing that others name as their source |
| Placed copy (instance) | A drawing whose source is another drawing |
| Group | A drawing with children and no contents |
| Panel or scrolling area | A drawing with a clip rectangle; scroll by moving a child group |
| Changing label | A drawing whose contents are a `T` command, redefined when the string changes |
| Trend line | A group of drawings, each holding about 32 points as a `V` command. Redefine only the last chunk when a point is added; to scroll, delete the oldest chunk and move the group. One long line would be resent whole for every point. |

## The D command

`D`, for drawing, is the only addition to the language. The letter is free as a command: v1 uses `S W P V C T L @ R F` and `;` ([manual, chapter 1](https://vt100.net/docs/vt3xx-gp/chapter1.html)). In v1 it appears only inside parentheses, as the text direction option in `T` and as the colour letter for dark ([chapter 2](https://vt100.net/docs/vt3xx-gp/chapter2.html)), so there is no clash.

| Operation | Effect |
| --- | --- |
| Define | Stores the ReGIS commands that follow, up to an end marker, as drawing *n*. If *n* exists, its contents are replaced and its attributes and children are kept. |
| Set | Changes one or more attributes of drawing *n*. If *n* does not exist, creates it empty. |
| Delete | Removes drawing *n* and its children. |
| Delete all | Removes every numbered drawing. |
| Commit | Applies all changes since the last commit at once. If any would break a limit, none is applied and the failure is reported to the caller (see Failed commits). |

Drawing numbers run from 1 to 65,535. Deleting a number that does not exist does nothing. Naming a parent that does not exist rejects the commit.

Examples; the syntax is defined in the Grammar section below:

```
D(B3) P[0,0]V[20,0][20,20][0,20][0,0] D(E)    define drawing 3
D(S3(V0))                                     hide it, so it serves as a master
D(S12(R3,X220,Y180))                          drawing 12: source 3, at 220,180
D(S12(X240))                                  move 12
D(B20) T'SCORE 150' D(E)                      replace the contents of 20
D(K12)                                        delete 12
D(C)                                          commit
```

## Attributes

Every numbered drawing has the same fourteen attributes. The hover look and the pressed look, added on 16 November 2026, take effect only through the viewer state (below). The layer, the alternative look, the frame list and the paint rate were added on 18 November 2026 with animation (below), and the label the same day, so that the three renderers are equals (DEC-6638 item 6).

| Attribute | Meaning | Default |
| --- | --- | --- |
| Position | Where its origin sits, in whole pixels, relative to its parent | 0,0 |
| Depth | Drawing order among the children of the same parent; higher draws later, and equal depths draw in order of drawing number | 0 |
| Visible | Whether it and its children are shown | Shown |
| Parent | The drawing it belongs to | None (top level) |
| Source | Another drawing to draw in place of its own contents, which are kept but not drawn | None |
| Detectable | Whether pointer events report it | No |
| Clip rectangle | It and its children appear only inside this rectangle, given relative to its own origin | None |
| Hover look | Another drawing to draw in its place while the viewer's pointer is over it | None |
| Pressed look | Another drawing to draw in its place while a button or a contact is pressed on it | None |
| Layer | Which of the four layers a top-level drawing is drawn in, 0 to 3; a child is in its top-level ancestor's layer | 1 |
| Alternative look | Another drawing to draw in its place while the receiver forces the alternative look | None |
| Frame list | 1 to 256 drawings, of which the one numbered by the frame in force is drawn in its place | None |
| Paint rate | How fast the receiver paints it, in hundreds of pixels of line a second; 0 paints it at once | None: the receiver's default paint rate if it has one, else at once |
| Label | What a screen reader speaks for it: one short line of plain text, never drawn | None |

- A child moves, hides and clips with its parent.
- A drawing has exactly one parent. A change of parent applies to the staged scene at once and shows at commit; from then on it moves, hides and clips with the new parent, and is no longer deleted with the old one.
- A drawing with no contents can still have visible children.
- **Source:** a drawing with a source draws that drawing's contents and children, so a master can itself be a group. The source's own position, depth, visibility, parent and detectable flag are not used: the drawing that names it decides where and whether it appears. The source's clip rectangle is used, because it is part of how the source looks.
- **Order within one drawing:** its own contents, or else what is drawn in their place (see What is drawn in a drawing's place) followed by that drawing's children; then its own children. Children draw in depth order. Clip rectangles along the chain intersect.
- **Order among top-level drawings:** by layer, then by depth, then by drawing number.
- **Coordinates:** a numbered drawing always uses default v1 addressing, one unit per pixel, whatever `S(A)` the base is using. Positions and clip rectangles are in pixels.
- **Screen position:** the sum of the positions up the parent chain, computed in 32 bits so it cannot overflow.
- **Range:** inside a drawing, coordinates may use the full 16-bit range. Only the screen edge and clip rectangles cut drawing off, so a scrolling list can be taller than the screen.
- Position is the only transform. There is no scaling, rotation or mirroring.
- **Label:** it changes no pixel and nothing picking reports. The receiver reads it with the drawing's rectangle (`Terminal::label`, `Terminal::labels`, `Terminal::bounds`) and gives both to the screen-reader tree; a sender reads it from the validator the same way. A drawing drawn as another's source, look or frame does not lend its label: the drawing that places it is the one spoken. It is applied at the commit, as every attribute is.

## Rules for contents

The screen is defined as the base with the numbered drawings executed over it in depth order, each from its own fresh drawing context. Incremental repaint must give exactly the pixels of that full rebuild. Four rules make this possible.

1. **Starting state.** Each time it is drawn, its contents start in a fresh drawing context (default position, write controls and text controls), with \[0,0\] at its own origin. Nothing it sets carries over to anything else. It uses the shared tables as rule 4 defines and does not clear the pixels beneath it. This is needed because in v1 a changed setting stays in force until changed again ([chapter 1](https://vt100.net/docs/vt3xx-gp/chapter1.html)).
2. **Writing lands on what is beneath.** Overlay, replace, complement, erase and plane select behave as v1 defines them ([chapter 3](https://vt100.net/docs/vt3xx-gp/chapter3.html)), applied to the pixels below the drawing in depth order.
3. **Terminal commands are ignored inside.** `S`, `L`, `R`, and macrograph definition and clearing have no effect inside a numbered drawing. Calling a macrograph is allowed, and these commands are ignored inside the macrograph too. So is any D operation: D is honoured only in the stream as received, never from a macrograph expansion, inside a drawing or outside one. The renderer ignores these commands rather than rejecting the drawing, because a macrograph can be redefined later to contain one.
4. **Shared tables stay global, as in v1.** The palette, the three loadable character sets ([chapter 8](https://vt100.net/docs/vt3xx-gp/chapter8.html)) and the 26 macrographs ([chapter 9](https://www.vt100.net/docs/vt3xx-gp/chapter9.html)) are set outside numbered drawings. Commands outside numbered drawings take effect immediately and are never staged, so a changed loaded set or macrograph applies to base drawing at once. Numbered drawings use the loaded sets and macrographs as they stood at the last successful commit: each commit takes a copy (about 19 KB in the current renderer: 16,384 bytes of macrographs and 2,880 of loaded sets), checks the caps against it with macrographs expanded, and repaints. A table change and the drawings that depend on it therefore appear together. The palette is one colour map for the whole screen, base included. Outside an open batch a palette change is immediate, as in v1. While a batch is open, from the first D operation after a commit, it is held and takes effect at that commit for the whole screen, so new drawings and their colours appear in one frame. If the commit fails, it is discarded with the batch.

Two consequences:

- Fill patterns are anchored to the drawing's origin, so a drawing looks the same wherever it is placed. Pieces that must join without dither seams, such as a background split across several drawings, should share one position and draw different regions. If their positions differ, they must differ by multiples of the tile size.
- Outside numbered drawings, `S(E)` and scroll act on the base only. Numbered drawings stay where they are.

* Numbered drawings lie over whichever v1 graphics page is displayed.

## Title

A picture may carry a title: the name a page list (history, bookmarks, a program's index) shows for it when the program's own index gives none (DEC-6638 item 3). `D(T'Harbour webcam')` sets it and `D(T'')` removes it. It is staged and applied at the commit like a `D` operation on a drawing, survives `D(Z)`, which deletes drawings and not the picture's name, and is cleared by a terminal reset. It is never drawn. The receiver reads it with `Terminal::title`, a sender with `Validator::title`. v1 has no command that carries text without drawing it, which is why the title is a `D` operation: `D` is the one command v2 adds.

## Commit and repaint

`D` operations are staged; nothing changes on screen until commit, and then everything changes at once. Operations apply in the order received to a staged copy of the scene, which replaces the visible scene at commit. In D(S5(P0),K3,C), where 5 was a child of 3, drawing 5 survives.

The renderer makes the picture each time its caller asks for one: the base, then every visible numbered drawing in depth order. The caller asks when a commit was applied, the base changed or the viewer state changed, and no more often than its repaint budget allows, so commits that arrive faster than frames are merged into one repaint. A picture the renderer painted before is repainted only where it changed (damage repaint, built 16 November 2026):

1. Lays the scene out as a list of steps, each one drawing's contents replayed at one place, and compares it with the list the picture was last painted from. The damaged area is one rectangle: it holds where the base's pixels differ and everything the steps that differ can write, before and after.
2. Copies the base pixels into that area.
3. Replays the steps that can write inside it, in depth order, writing only pixels inside the damage and paying only for that part.

- **How far a drawing reaches** is measured once at its commit, with its work: the rectangle of every position its contents write, before clipping and wherever it is placed.
- **Which steps differ:** the lists are matched from their starts and from their ends; every step between is taken as changed. A drawing that moved, changed, appeared or vanished, and every drawing that uses it as a source or a look, falls between.
- **A partial repaint costs what was repainted**, and a picture in which nothing changed costs only the walk over its drawings.
- **A scene of more than 16,384 steps** is painted whole each time.
- **Measured** (16 November 2026, chunko, release build): moving a square of 20 pixels over a filled screen, 30 microseconds against 4.2 milliseconds painted whole; 9,337 work units against 783,497.

- **Required property:** the result is identical, pixel for pixel, to rebuilding the whole screen from the base and all numbered drawings.
- **Drawing on the base** takes effect immediately, as in v1. If numbered drawings lie over the affected area, they are repainted on top. The renderer need only bring the screen up to date before it next presents a frame, so a long run of base commands does not cause a repaint for each one.
- **Further optimisation** (tiles, spatial indexes) comes only if measurement calls for it.

* **Validation:** at commit the renderer checks the whole batch against the limits. If any operation fails, none is applied, the screen is unchanged, and the failure is reported to the caller as described under Failed commits.
* **Reused drawings:** when a drawing changes, every drawing that uses it as a source, directly or indirectly, is damaged and repainted too.

- **Presentation:** the renderer builds the committed picture apart from the base, in a picture the caller owns, and gives it with its pick record, its commit count and the work it cost as one frame. A commit is atomic on the visible screen as well as in the scene. The renderer says when a frame is wanted: an event at each commit applied, and a mark on the screen when base drawing changed it. A picture also says which rows differ from the one before.
- **Staged batches** survive leaving and re-entering ReGIS mode. Only a definition left open is discarded.

## Repaint budget

A commit of a dozen bytes, or a movement of the viewer's pointer, can cause a repaint that costs up to the cap on one repaint, so repaint work cannot be bounded by the bytes received. It is bounded by time. Added on 16 November 2026.

- **The rule:** a receiver spends at most 300,000,000 work units a second repainting one picture, about 30 % of one of oldvga's cores, and holds at most 300,000,000 in hand (TODO-8205). A repaint may start while anything is in hand, is paid for in full, and what it overdraws is earned back before the next.
- **Held back, never dropped:** while nothing is in hand the receiver keeps showing the picture it has. However many commits and changes of viewer state arrive meanwhile, it makes one repaint when the budget allows, of the latest scene. Bytes are still read as they arrive and commits still succeed or fail in order; only the picture is late.
- **The bound:** over any `t` seconds, one picture's repaints cost at most 300,000,000 + `t` × 300,000,000 + 150,000,000 work units.
- **Who keeps it:** the receiver, since the renderer has no clock. The renderer supplies the meter (`RepaintBudget`), which is told how much time has passed.
- Both figures are starting values, to be confirmed by measurement on real pages.

## Viewer state

The program that shows the picture (the receiver) can change how drawings look according to what the viewer's pointer is doing, with no byte of ReGIS arriving and no message to the application. Added on 16 November 2026.

- **The state** is three drawing numbers the receiver sets, each 0 for none: the *hovered* drawing, the *pressed* drawing and the *hidden* drawing. It is the receiver's alone: nothing in the stream can read or set it, so an application learns where the pointer is only through input.
- **Hover look and pressed look:** while a drawing is the pressed drawing and its pressed look names a drawing that exists, that drawing is drawn in its place; otherwise, while it is the hovered drawing and its hover look names a drawing that exists, that one is. "In its place" means what it means for a source: at this drawing's position, under its clip rectangle, from a fresh context, followed by this drawing's own children. The pressed look wins. A look that names no existing drawing leaves the ordinary look.
- **The hidden drawing** is not drawn, with its children, as if its visible attribute were 0. A receiver blinks a cursor the application drew by hiding it for half of each period.
- **Only the drawing itself:** a drawing drawn as another's source or look does not use its own looks, since it is not the drawing under the pointer.
- **Picking:** the pixels a look writes belong to the drawing it stands for, as a source's do. A look that covers fewer pixels than the ordinary look can therefore put the pointer outside the drawing it was over; give a look at least the ordinary look's pixels for a steady hover.
- **References:** looks are links between drawings like sources: no drawing may reach itself through sources and looks in any mixture, and chains of them count toward the nesting cap of 1,000.
- **Work:** the cap on one repaint holds whatever the viewer state. A commit counts, for each drawing, the dearest of its ordinary look, its hover look and its pressed look.
- **A look is usually kept hidden** (`V0`), so that it is drawn only where it is named.

Example: `D(S10(I1,H11,A12),S11(V0),S12(V0))` makes drawing 10 detectable, shows drawing 11 in its place while the pointer is over it and drawing 12 while it is pressed.

## Animation

Added on 18 November 2026, by the owner's decision DEC-6524; the requirement is REQ-6530 and the specification is neoteletext-common's `docs/animation.md` (ANIM-9, ANIM-10 and ANIM-12 to ANIM-16). The receiver animates numbered drawings itself: nothing is sent again, and nothing outside the damaged rectangle is replayed.

### Layers

Every picture has four layers, drawn in this order:

| Layer | Name | What is in it |
| --- | --- | --- |
| 0 | Background | The base, and every top-level drawing with `G0` |
| 1 | Scene | Drawings that seldom move. The default |
| 2 | Sprites | Drawings that move |
| 3 | Overlay | What must lie over everything: a cursor, a pointer's mark, a caption |

- The attribute `G` names the layer of a top-level drawing. A child is drawn with its parent, in its top-level ancestor's layer, and its own `G` is not used.
- Within a layer, top-level drawings are drawn by depth, lowest first, then by number.
- **The background is kept as a raster of its own:** the base with the drawings of layer 0 painted over it, with their part of the pick record. It is repainted only where one of those drawings or the base changes. Layers 1 to 3 are composed over a copy of it, so a drawing that moves in a layer above never causes a background drawing's contents to be replayed: the damaged rectangle is filled by copying the background's pixels.
- A picture with no drawing in layer 0 keeps no background raster; the base is its background. A v2 application puts what never moves, such as a chart's axes or a game's playfield, in `G0`.
- **Measured** (18 November 2026, chunko, release build): moving a square of 20 pixels over a filled screen costs 8,977 work units with the filled drawing in layer 1 and 2,509 with it in layer 0, against 783,497 painted whole; the time, 25 to 35 microseconds, is the same in both, being the comparison of the base and the walk of the scene.

### What is drawn in a drawing's place

In order of precedence:

1. a forced look, set by the receiver's animation state: the drawing's hover look (`H`), pressed look (`A`) or alternative look (`N`);
2. its pressed look, while it is the pressed drawing of the viewer state;
3. its hover look, while it is the hovered drawing;
4. the entry of its frame list (`F`) that the frame in force names;
5. its source (`R`);
6. its own contents.

- A look that names no existing drawing leaves the next in the order. A frame or a source that names no existing drawing draws nothing.
- **The frame in force** is 0 unless the receiver's animation state sets it. An entry beyond the end of the list draws the last. A drawing with no frame list ignores the frame.
- "In its place" means what it means for a source: at this drawing's position, under its clip rectangle, from a fresh context, followed by that drawing's children and then this drawing's own; the pixels belong to this drawing in the pick record.
- A drawing drawn in another's place does not use its own looks, forced or not, since it is not the drawing the pointer or the receiver named. It does use its own frame list and source, which are part of how it looks.
- Looks, frames and sources are all references between drawings: none may form a cycle, in any mixture, and chains of them count toward the nesting cap of 1,000.
- **Work:** a commit counts, for each drawing, the dearest of its ordinary look, its three looks and every entry of its frame list, so no frame or look the receiver chooses can make a repaint cost more than the commit allowed.

Examples: `D(S40(G2,F(41,42,43,44)),S41(V0),S42(V0),S43(V0),S44(V0),C)` makes drawing 40 a four-frame sprite on the sprites layer whose frames are the hidden drawings 41 to 44. `D(S10(I1,H11,A12,N13))` gives drawing 10 its three looks.

### Animation state

The receiver can set, for any committed numbered drawing, an animation state (`Terminal::set_animation`, `clear_animation`). Each part that is set is used in place of the committed attribute:

| Part | Stands in for |
| --- | --- |
| Shown or hidden | `V` |
| Position, x and y, signed 16-bit, relative to the parent | `X` and `Y` |
| Layer, 0 to 3 | `G` |
| Order, −128 to 127 | The depth, `L` |
| Frame, 0 to 255 | — it chooses the entry of the frame list |
| Forced look: none, hover, pressed or alternative | — it chooses a look whatever the pointer does |

- **The picture is, pixel for pixel and in the pick record, that of a scene committed with those values.** It is made by damage repaint under the repaint budget.
- **It is the receiver's alone**, like the viewer state: nothing in the stream can read or set it.
- **The last writer wins.** A commit that sets a drawing's `X` or `Y` forgets the state's position for that drawing; `V` its shown part; `L` or `G` its layer and order. Deleting a drawing forgets its whole state, even if the same batch makes a drawing of that number again. A commit that fails forgets nothing.
- **The moved drawing's own contents are replayed** inside the damage. No cache of its pixels is kept, because a drawing's pixels depend on what lies beneath it (rule 2).
- **Showing a drawing the stream hid** is refused when it would take a repaint over the cap on rendering work, since a commit does not count hidden drawings: the rest of the state is kept (see `SOLVEDSECURITYISSUES/014`).
- **Bounding rectangle** (`Terminal::bounds`): for a drawing as its state stands, the rectangle of the screen its contents were measured to reach at its commit, with its shown children's and that of the look or frame in force, moved to its screen position and cut by its clip rectangles and the screen; none while it does not exist, is not shown or reaches no pixel of the screen. Collision and region tests are made on these rectangles, never on pixels.
- **Frame cycling** is the receiver's: it sets the frame each tick. The renderer has no clock.

### Paint rate

The attribute `T<rate>` makes the receiver paint a drawing gradually, as a v1 picture appears while its bytes arrive (the owner's request of 16 November 2026; DEC-6382, accepted on 18 November 2026).

- **The rate:** 0 paints the drawing at once. A rate from 1 to 32,767 paints what is drawn for the drawing itself (its own contents, or the source, look or frame drawn in its place, with that drawing's children) at `rate` × 1,200 work units a second: `T1` is a pen moving 100 pixels a second, 100 points of line at 12 units a point, `T50` 5,000 pixels. Every other kind of drawing paints at the speed its own weight gives beside a line's.
- **What a work unit is here:** about a nanosecond of drawing on the reference machine, oldvga (Intel Core i3-4130), each kind of drawing weighted by its measured time (TODO-8205): 12 a point of a line or curve, 8 a pixel shaded to a line (17 with a shading character), 15 a degree of an arc and 21 a chord, 56 a straight piece of an interpolated curve (one piece for each 6 pixels of a span, at least 4), 250 a character and 4 a pixel of its cell (8 when its blank pixels are written too), 400 a fill and 1 a pixel of its box (3 with a shading character), 2 a corner on each of its rows, 27 a crossing of an edge with a row and 2 a pixel of its outline, 16,500 an erase, 3 a pixel scrolled, and 23 for each byte a macrograph call expands to; `limits.rs` gives each weight's measurement. The 27 units a repaint pays for each byte of the contents themselves, and the 544 for each drawing painted, are not charged to the rate, so that a line's speed does not depend on how many digits its coordinates were written with.
- **In order, and whole things whole:** the contents are painted from their start up to the first thing the work earned so far cannot pay for. A line appears pixel by pixel; a filled area or a character appears at once when all of its cost has been earned.
- **When painting starts:** at the commit in which the drawing is new, its contents are defined again, its rate changes, or it becomes visible (itself or a drawing above it); and when the receiver's animation state shows it. A commit that only moves, re-parents, clips or reorders it does not start it again, and a drawing that has finished stays whole.
- **Children wait.** A child of a drawing still being painted does not appear until the parent has finished; then each child starts, at its own rate, or at once if it has none. When a drawing's painting starts, that of the drawings below it starts with it. Drawings with no common ancestor paint at the same time.
- **Unset is not `T0`** (DEC-7031 item 2; REQ-7025; 21 November 2026). A drawing the stream has given no `T` has no rate of its own: it is told apart from one given `T0`, which says "at once" and means it. A drawing deleted and made again is unset again. No operation of the stream unsets a rate once given; `Terminal::committed_drawing` gives the rate as committed, none for unset.
- **The default paint rate** is the receiver's, set from the page's own data and never by a byte of the stream (`Terminal::set_default_paint_rate`; 0, as at first, for none; a value above 32,767 is taken as 32,767). A drawing's rate in force is its own `T`, or the default when it is unset; every rule of this section reads the rate in force. So a page sets one speed for all its drawings, `T0` still paints one at once, and any other `T` keeps its own speed. Changing the default starts the painting of every unset drawing, and of the drawings below each, as a commit that changed their rate would; setting the default it already has starts nothing. A receiver that wants the default to hold from a picture's first commit sets it before feeding the picture. With no default, a stream paints exactly as it did before there was one. The base picture is not a numbered drawing and has no paint rate; it is paced by a replay (below).
- **A drawing drawn in another's place** is paid for at the rate in force of the drawing that placed it; its own rate is not used there, nor the default in its place.
- **The receiver supplies the time**, in ticks of a sixtieth of a second (`Terminal::advance_ticks`). After `n` ticks a drawing has earned `n` × rate × 1,200 ÷ 60 work units, rounded down, counted from the total of its ticks so that nothing is lost to rounding. Ticks left over when a drawing finishes go to its children. The call says whether anything shown is still being painted.
- **What does not change:** the finished picture is exactly the picture painted at once. The pick record follows the pixels painted so far, so a part not yet drawn cannot be clicked. The commit's checks are unchanged, since a part-painted drawing never costs more than a whole one. A stream that sets no `T`, shown by a receiver with no default rate, paints exactly as before.
- **Each step is a damage repaint** of the drawing's rectangle. A part-painted drawing's contents are metered whole at each repaint, wherever the damage lies, so that the part painted is the same part; once finished it is repainted as any drawing is.

Example: `D(S7(T50))` paints drawing 7 at 60,000 work units a second, 5,000 pixels of line. With a default rate of 20, `D(S1(X10),S2(T0),S3(T4),C)` paints drawing 1 at 24,000 work units a second, drawing 2 at once and drawing 3 at 4,800.

### The painted report

A receiver can be told when a drawing has finished painting, so that a page's rule table can play a sound, show a caption or start the next drawing then (DEC-7031 items 2 and 4; REQ-7026; 21 November 2026).

- **Watching.** `Terminal::watch_painted` names the drawings to report, at most 1,024 different numbers (`MAX_WATCHED_PAINTINGS`; 32 before 16 December 2026, DEC-8338), in place of those named before; a longer list is refused whole and the watched drawings stay as they were. A number need not exist yet. Only watched drawings are reported, so a scene of thousands of drawings reports no more than 1,024 at once.
- **Whole.** A drawing is whole when it exists, it is shown with every drawing up its parent chain (the animation state counted), and neither it nor a drawing above it is still being painted or about to be. A child waiting for its parent is therefore not whole until the parent has finished and the child itself has.
- **Episodes.** Each watched drawing is reported once for each episode. An episode opens when the drawing is newly watched (so a drawing already whole is reported once after it is named); when a commit makes it new, defines its contents again, changes its rate in force or makes it visible; when the animation state shows it or a drawing above it; when a change of the default rate changes its rate in force; and when the painting of a drawing above it starts. It closes, and the drawing is reported, at the first commit, `Terminal::advance_ticks`, `Terminal::set_animation`, `Terminal::clear_animation` or `Terminal::set_default_paint_rate` after which the drawing is whole.
- **At once is reported too.** A drawing with no rate in force is whole as it appears, and is reported by the very call that made it appear, so a page's sequence runs the same whether or not anything is painted gradually.
- **Hidden and deleted.** A hidden drawing's episode waits until the drawing is shown. A deleted drawing's episode is dropped; a drawing made again under the same number in a later commit is new and opens one.
- **Taking the reports.** `Terminal::take_painted` gives the watched drawings that became whole since the last call, in ascending order of number. A drawing that became whole and was deleted, or whose painting started again, before the receiver asked is still reported; one no longer watched is not.
- **Memory.** The watched drawings are counted in `Terminal::held_bytes` and in `MAX_HELD_BYTES`.

### Replay at a pace

A page may state a line speed at which its picture is painted, as if its bytes were arriving over a serial line (DEC-7031 items 1 and 2; REQ-7024; 21 November 2026). The speed is the page's own data, outside the stream. The renderer knows nothing of line speeds: `Replay`, beside the terminal, holds a stream's bytes and feeds them at a `Pace` of so many bytes in so many ticks, and its caller turns a speed into a pace (1,200 bits a second at ten bits a byte is 1,200 bytes in 600 ticks).

- **A run** begins when bytes are pushed (`Replay::push`) while none are held. After `n` ticks of a run (`Replay::advance`), `n` × bytes ÷ ticks bytes of it have been fed, rounded down and counted from the total of the run's ticks so that nothing is lost to rounding, or all there were. Bytes pushed during a run join its end.
- **Credit is not saved.** When the last held byte is fed the run is over and what the pace had left unspent is forgotten: bytes pushed later begin a new run and wait their full time, as bytes arriving on an idle line do.
- **The hold is bounded** at 8,388,608 bytes (`MAX_REPLAY_HELD_BYTES`; 262,144 before 16 December 2026, DEC-8338). A push that would hold more ends the pacing: the pace is set to none and everything held and pushed is fed at once.
- **No pace**, as at first, feeds every push at once, exactly as feeding the terminal directly. Setting the pace to none during a run feeds what is held at the next push or advance. A pace part given as 0 is taken as 1.
- **The whole stream is paced**, ReGIS v2 operations with the rest: a numbered drawing appears when its commit has arrived, and is then painted at its rate in force.
- **What does not change:** the terminal takes its bytes in pieces of any size, so the picture at each tick is the picture of the bytes fed so far, and the picture at the end is the picture of the stream fed at once.
- **The caller's part.** `Replay::ticks_to_next` says when the next byte is due and `Replay::idle` that nothing is held; the caller still calls `Terminal::advance_ticks` for the paint rates, and takes a picture's replay as finished when the stream has ended and the replay is idle.

`regis-render --frames` shows both: `--default-rate N` sets the default paint rate, and `--pace BYTES/TICKS` feeds the input at that pace from tick 0, where otherwise all of it is read before tick 0.

### Animation bounds

Animation is bounded by the repaint budget (`REPAINT_WORK_PER_SECOND`, REQ-6368), which paces it: a frame whose turn passes unpainted is skipped (ANIM-16), and the viewer's input is never slowed. The per-tick pixel and work figures once listed here were enforced nowhere and were removed on 4 December 2026 (DEC-7745). The constants (`regis::limits`):

| Constant | Value |
| --- | --- |
| `LAYERS` | 4 |
| `MAX_FRAME_ENTRIES` | 256 entries in a frame list: as many as the one-byte frame number names; the list is held at its length against the records cap |
| `PAINT_RATE_UNIT` | 1,200 work units a second for each unit of `T`: 100 points of line |

The renderer enforces the first two; the third is the paint rate's unit. Animation state is held for any committed drawing and charged as memory (`ANIMATED_ENTRY_BYTES`, counted in `MAX_HELD_BYTES`).

## Provided character sets

Added 19 November 2026 (renderer-parity.md PAR-12 and PAR-13; REQ-6764; the owner's DEC-6669 item 4, that only NeoTeletext's provided character sets are used for text, in every renderer, selected by each format's own means). It changes no v1 behaviour: a v1 page selects only alphabets 0 to 3.

- **Selecting one.** The text command's alphabet option, `T(A n)` ([chapter 7](https://vt100.net/docs/vt3xx-gp/chapter7.html), "Select Character Set"), selects alphabet 0 (built in) or 1 to 3 (loadable, [chapter 8](https://vt100.net/docs/vt3xx-gp/chapter8.html)) on the VT340. ReGIS v2 adds alphabets 100 to 154: alphabet `100 + n` is set `n` of NeoTeletext's 55 provided sets, in the engine's `FONT_SETS` order (the order of the NAPLPS renderer's private designations, REQ-6668), listed below. An alphabet from 4 to 99 or past 154 is ignored, as an unknown one always was: the alphabet in force stays.
- **What a string draws in one.** A string's byte 0x20 to 0x7E draws the set's position `byte − 0x20`. Every other byte a string keeps (0xA0 to 0xFF; DEL and the controls other than the four text controls are left out of a string, chapter 7, "Control Characters in Text Strings") draws the empty character cell and advances. Position 7/15 of a set cannot be reached. The text controls BS, HT, LF and CR act as in any alphabet.
- **The glyphs are the caller's.** The renderer compiles no font (DEC-6346): the caller passes each set as a `ProvidedSet`, a glyph for each of the 96 positions, each at most `MAX_PROVIDED_GLYPH_WIDTH` (16) by `MAX_PROVIDED_GLYPH_HEIGHT` (32) pixels, with `Terminal::set_provided_set(number, set)` for a number below `PROVIDED_SETS` (55). NeoTeletext's are the engine's Noto Teletext glyphs, 12 by 20. A provided alphabet whose set was not given draws empty cells; so does a position the set leaves blank.
- **Drawn as a built-in character.** A glyph is scaled into the unit cell by the rule of the built-in strikes: each unit pixel takes the glyph pixel its share of the cell starts in, so a glyph is stretched by repeating pixels and shrunk by leaving some out (the default unit cell of 8 by 20 shows columns 0, 1, 3, 4, 6, 7, 9 and 10 of a 12-pixel glyph). Size, direction, italic, the writing mode and shading by a character apply as to any character.
- **Not loadable.** The load command `L` refuses a provided alphabet, as it refuses any alphabet past 3 (DEC-6669 item 4: DEC-6295's exception for `L` is not widened). A page brings no letters of its own.
- **Joined letters.** For a set the caller gives joining data (`ProvidedSet::set_joining` and `set_form`: each position's joining type, none, right-joining, dual-joining or transparent, and its final, initial and medial glyphs), which NeoTeletext gives the plain Arabic-script sets 44 to 51, each letter of a string is drawn in the form its neighbours in that string give it, by the teletext renderer's rule (REQ-CHR-015). A string is in visual order, so the letter that follows a letter in reading is the one before it in the string, on its left. A letter joins leftwards when it is dual-joining and the nearest code on its left that is not a mark is dual- or right-joining; it joins rightwards when it is dual- or right-joining and the nearest code on its right that is not a mark is dual-joining. Joining both ways gives the medial form, leftwards only the initial, rightwards only the final, neither the isolated form, the set's own glyph; a form the caller did not give draws the isolated glyph. A mark takes no part and keeps its own glyph. Joining ends at the string's end and at a text control character; since a string is one alphabet's, it ends at a change of alphabet too.
- **Numbered drawings.** The provided sets are the caller's, not the stream's, so every numbered drawing draws them as the base does; they are not among the tables of rule 4 of Rules for contents.
- **Compatibility.** A renderer built before this work ignores `T(A100)`, so it draws the codes in the alphabet that was in force: wrong letters, nothing worse. NeoTeletext's server sends a ReGIS picture only to a receiver that says it draws ReGIS.

| Alphabet | Set | Name | Alphabet | Set | Name | Alphabet | Set | Name |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 100 | 0 | `G0-Latin` | 101 | 1 | `G0-Latin-English` | 102 | 2 | `G0-Latin-German` |
| 103 | 3 | `G0-Latin-SwedishFinnishHungarian` | 104 | 4 | `G0-Latin-Italian` | 105 | 5 | `G0-Latin-French` |
| 106 | 6 | `G0-Latin-PortugueseSpanish` | 107 | 7 | `G0-Latin-CzechSlovak` | 108 | 8 | `G0-Latin-Polish` |
| 109 | 9 | `G0-Latin-Turkish` | 110 | 10 | `G0-Latin-SerbianCroatianSlovenian` | 111 | 11 | `G0-Latin-Rumanian` |
| 112 | 12 | `G0-Latin-Estonian` | 113 | 13 | `G0-Latin-LettishLithuanian` | 114 | 14 | `G0-Cyrillic-1` |
| 115 | 15 | `G0-Cyrillic-2` | 116 | 16 | `G0-Cyrillic-3` | 117 | 17 | `G0-Greek` |
| 118 | 18 | `G0-Arabic` | 119 | 19 | `G0-Hebrew` | 120 | 20 | `G2-Latin` |
| 121 | 21 | `G2-Cyrillic` | 122 | 22 | `G2-Greek` | 123 | 23 | `G2-Arabic` |
| 124 | 24 | `G0-Latin-HausaFula` | 125 | 25 | `G0-Latin-WestAfrican` | 126 | 26 | `G0-Latin-Ewe` |
| 127 | 27 | `G0-Latin-KabyleTamazight` | 128 | 28 | `G0-Latin-Azerbaijani` | 129 | 29 | `G0-Latin-KanuriMossi` |
| 130 | 30 | `G0-Vietnamese` | 131 | 31 | `G0-Igbo` | 132 | 32 | `G0-Cyrillic-Ukrainian` |
| 133 | 33 | `G0-Cyrillic-Belarusian` | 134 | 34 | `G0-Cyrillic-Macedonian` | 135 | 35 | `G0-Cyrillic-Serbian` |
| 136 | 36 | `G0-Cyrillic-KyrgyzMongolian` | 137 | 37 | `G0-Cyrillic-Tatar` | 138 | 38 | `G0-Cyrillic-Tajik` |
| 139 | 39 | `G0-Georgian` | 140 | 40 | `G0-Armenian` | 141 | 41 | `G0-Tifinagh` |
| 142 | 42 | `G2-Vietnamese` | 143 | 43 | `G2-Armenian` | 144 | 44 | `G0-Arabic-Persian` (joined) |
| 145 | 45 | `G0-Arabic-Urdu` (joined) | 146 | 46 | `G0-Arabic-Pashto` (joined) | 147 | 47 | `G0-Arabic-Sindhi` (joined) |
| 148 | 48 | `G0-Arabic-Sorani` (joined) | 149 | 49 | `G0-Arabic-Uyghur` (joined) | 150 | 50 | `G0-Arabic-Balochi` (joined) |
| 151 | 51 | `G0-Arabic-Plain` (joined) | 152 | 52 | `G0-Latin-JapaneseRomaji` | 153 | 53 | `G0-Hiragana` |
| 154 | 54 | `G0-Katakana` |  |  |  |  |  |  |

The constants are in `crates/regis/src/limits.rs`: `FIRST_PROVIDED_ALPHABET` (100), `PROVIDED_SETS` (55), `PROVIDED_SET_POSITIONS` (96), `MAX_PROVIDED_GLYPH_WIDTH` (16) and `MAX_PROVIDED_GLYPH_HEIGHT` (32). Every program that links both this renderer and the engine asserts `PROVIDED_SETS` equal to the engine's `FONT_SET_COUNT`. `regis-render --teletext ENGINE` loads the 55 sets, with the joining data, from the engine's checkout, and `regis-minify` keeps every alphabet selection it finds.

## Picking

The renderer can say which numbered drawing lies under any screen position. How input reaches the application, and in what messages, is outside the language.

- **What v1 does:** a position is reported on request, or on a button press in multiple input mode, and always as coordinates only ([chapter 10](https://vt100.net/docs/vt3xx-gp/chapter10.html)). v2 leaves `R` on the base as v1 defines it; what is done with its replies is the caller's choice.
- **What a lookup gives:** for a screen position, the number of the drawing picked (0 for none) and the position within that drawing.
- **How the renderer knows:** during repaint it records, for each pixel, its pick target. This record is allocated only once a detectable drawing exists; at 16 bits per pixel it is 768 KB. It holds the drawing number directly, with 0 for none.
- **Reused drawings:** a reused subtree counts as part of the drawing that placed it, so the lookup names that drawing, and only if it or a drawing above it is detectable.

* **Picking rule:** for each drawing that writes a pixel, walk up from it through its parents to the first detectable drawing; that is its pick target. The pixel belongs to the pick target of the last drawing to write it, whether or not the colour changed. Drawings with no detectable drawing at or above them do not affect picking, so a click on them reaches whatever detectable drawing lies beneath. To stop that under a panel, mark the panel detectable. So a detectable group reports hits on its plain children, and a detectable child inside it reports itself.

- **Identity inside a reused drawing:** reuse gives appearance, not identity. Anything that must be clicked separately has to be its own numbered drawing. A panel of ten buttons placed twice should be two groups whose buttons are separate drawings, each reusing a button master. Reusing the whole panel would report only the panel and a position within it.

* **Text and thin lines:** picking follows drawn pixels, so a tap between the letters of an overlay-mode label misses. Give the detectable drawing or group a replace-mode background, so every pixel of its area is written. If that proves insufficient for touch, it is the case for the deferred hit rectangle.

- **Revision:** the renderer counts the commits it has applied; a failed commit is not counted. A caller that stamps input with this count lets the application tell which scene the user saw, and discard input aimed at a number that has since been deleted and reused. It is a 32-bit counter that starts at 0 and wraps to 0, so it is compared for equality only. Counting commits is enough, because numbered drawings change only at a commit.

Gestures, focus and routing are not part of the language.

## Grammar

This section fixes the syntax of `D`. It follows v1 conventions: options in parentheses, decimal numbers, commas between options. It was checked against the renderer's lexer (`crates/regis/src/lexer/scan.rs`), which implements the manual's chapter 1 rules on letters, control characters and resynchronisation.

- **Letters are case-insensitive**, as every v1 command and option letter is: `d(e)` is `D(E)`.
- **Spaces and control characters are ignored** inside a `D` operation, as everywhere outside a quoted string in v1.
- **A semicolon resynchronises** wherever it appears outside a quoted string, including inside parentheses and brackets, as in v1.

### D operations

| Form | Meaning |
| --- | --- |
| `D(B<n>)` | Begin the definition of drawing *n*. The contents follow. |
| `D(E)` | End the definition. |
| `D(S<n>(<attributes>))` | Set attributes of drawing *n*. |
| `D(K<n>)` | Delete drawing *n* and its children. |
| `D(Z)` | Delete all numbered drawings. |
| `D(C)` | Commit. |
| `D(T'<text>')` | Set the picture's title; `D(T'')` removes it. |

- *n* is a decimal number from 1 to 65,535.
- `B` or `S` on an unused number creates that drawing with default attributes.
- `S`, `K`, `Z`, `T` and `C` may be combined in one command, separated by commas and carried out left to right: `D(S12(X240),S13(X260),T'Score board',C)`. `B` and `E` always stand alone.
- A malformed `D` operation makes the current batch fail at commit (code 7). Parsing resumes at the next semicolon, the v1 resynchronisation character.

### Definitions

- The contents are everything between `D(B<n>)` and `D(E)`, stored as received. Macrograph calls are stored, not expanded.
- `D(E)` is recognised only where the v1 lexer reads `D` as a command letter. A `D` inside a quoted string, inside parentheses or brackets (such as `T(D90)`), naming a macrograph (`@D`), or in the hexadecimal cell data of an `L` command (where `D` and `E` are digits) is part of the contents. The renderer therefore scans contents with the v1 lexer in its v1 modes, not with a plain text search.
- Any other `D` operation before `D(E)` makes the batch fail. Definitions do not nest.
- A definition still open when ReGIS mode is exited is discarded, and the batch fails.

* A macrograph definition inside the contents (`@:A … @;`) is skipped as a unit, because v1 stores every character of a macrograph body ([chapter 9](https://www.vt100.net/docs/vt3xx-gp/chapter9.html)). A `D(E)` inside it does not end the drawing.
* `D` operations are honoured only in the stream as received, never from a macrograph expansion.
* A malformed `D(B…)` still takes its contents up to `D(E)` and discards them, so they are never drawn on the base.

### Attributes

| Letter | Attribute | Value | Default |
| --- | --- | --- | --- |
| `X`, `Y` | Position | Signed integer | 0 |
| `L` | Depth (layer) | Signed integer | 0 |
| `V` | Visible | 0 or 1 | 1 |
| `P` | Parent | Drawing number, or 0 for none | 0 |
| `R` | Source (reuse) | Drawing number, or 0 for none | 0 |
| `I` | Detectable (input) | 0 or 1 | 0 |
| `H` | Hover look | Drawing number, or 0 for none | 0 |
| `A` | Pressed look (active) | Drawing number, or 0 for none | 0 |
| `C` | Clip rectangle | `C(X<int>,Y<int>,W<int>,H<int>)`, or `C0` for none | None |
| `G` | Layer (group) | 0 to 3 | 1 |
| `N` | Alternative look | Drawing number, or 0 for none | 0 |
| `F` | Frame list | `F(<n>,<n>,…)`: 1 to 256 drawing numbers from 1 to 65,535, with commas between; or `F0` for none | None |
| `T` | Paint rate (time) | 0 to 32,767 | None (unset) |
| `U` | Label (utterance) | A quoted string, as v1 quotes one (`'…'` or `"…"`, the quote doubled inside): at most 1,024 bytes of plain text (`MAX_STRING_BYTES`), or `''` for none | None |

- Attribute values are 16-bit signed integers, the size v1 uses for coordinates ([chapter 1](https://vt100.net/docs/vt3xx-gp/chapter1.html)).
- A sign is part of the value and never means a relative move. Bracketed coordinates are not used in `D`, because in v1 a signed number in brackets is relative.
- Attributes not named in an `S` are left unchanged.
- The letters were chosen among those `D` had left: `G` for group, since `L` is the depth; `N` for the alternative look, since `A` is the pressed look; `T` for time; `U` for the label, what a screen reader utters, since `L` is the depth.
- **Labels and titles are plain text** of at most 1,024 bytes, the bound of every quoted string (`MAX_STRING_BYTES` in `regis::limits`), each held and charged at its length (a label against the records cap): the bytes a v1 quoted string keeps (printable ASCII and 10/0 to 15/15; the lexer drops other control characters and 8/0 to 9/15 as v1 does in any string), read as ISO/IEC 8859-1, with no backspace, tab, line feed or carriage return. A longer one, or one holding those four, is malformed and fails the batch with code 7, as does a string after any other letter. Text in other scripts waits for the Unicode text runs of DEC-6638 item 5.
- Out of range, a value is malformed and fails the batch with code 7: a label or title as above, a layer above 3, a rate above 32,767 or below 0, a reference above 65,535, `F` with any number but 0, an empty `F()`, a frame of 0 or above 65,535, a 257th frame, or anything in `F(…)` but numbers and commas.

### Failed commits

A failed commit cannot happen when the sender works correctly, because a sender can check every batch with the same rules, caps and code before sending it (the validator). A failure therefore means the two have diverged. The renderer discards the batch, leaves the screen as it was, and reports the failure code and *n* to its caller. What the caller does with it is outside the language.

| Code | Meaning | *n* |
| --- | --- | --- |
| 1 | Stored contents cap exceeded | The drawing being defined |
| 2 | Staged operations cap exceeded | 0 |
| 3 | Chain deeper than 16 | A drawing in the chain |
| 4 | Cycle through parent, source, look and frame links | A drawing in the cycle |
| 5 | Parent does not exist | The drawing naming it |
| 6 | Rendering work cap exceeded | 0 |
| 7 | Malformed `D` operation | The drawing concerned, or 0 |
| 8 | Drawings' records cap exceeded | The drawing that would have been made |

## Lifetime and memory

There is no garbage collection. Lifetimes are explicit and memory is bounded by fixed caps, the model v1 already uses for macrographs ([chapter 9](https://www.vt100.net/docs/vt3xx-gp/chapter9.html)).

**Lifetime**

- A numbered drawing lives from creation, by define or set, until delete, delete all or terminal reset. Hiding does not free it.
- Redefining or deleting releases the old contents when the commit succeeds, not when the operation is received.
- Deleting a parent deletes its current children. A drawing moved to another parent beforehand survives.

* A terminal reset clears everything: numbered drawings, the staged batch, the committed table copy and the commit count.

**References**

- A source that does not exist draws nothing and is not an error, as calling an empty macrograph is not an error in v1.
- Deleting a drawing that others use as a source is therefore allowed. They go blank, and reappear if that number is defined again. No reference counting is needed.
- No drawing may be reachable from itself by following parent, source, look and frame links in any combination. For example, drawing 1 with child 2, where 2 uses 1 as its source, is rejected. Chains of parent, source, look and frame links, counted together, are capped at 1,000 levels: what the stack painting recurses on allows, measured on the reference machine with half of the smallest stack left to the caller (REQ-7743; 16, the figure v1 uses for macrograph nesting, before 5 December 2026). Cycles are checked at every commit, because a later definition can close one.

**Bounds**

- Six caps: number of drawings, total bytes of stored contents, total bytes of the drawings' records, bytes of staged operations awaiting commit, chain depth, and rendering work per repaint. A commit that would exceed a cap is rejected whole and the failure reported to the caller.
- No pixels are kept per drawing. The renderer holds contents as text plus fixed-size bitmaps (base pages, screen, pick record), the staged batch, an off-screen frame and the committed table copy. Its memory is bounded by the contents cap and the records cap, each held at most twice (the committed and the staged scene), and a constant: `MAX_HELD_BYTES` in `regis::limits`, about 24 MB on a 64-bit target, besides the font and provided sets the caller gives. `Terminal::held_bytes` and `Validator::held_bytes` report what one holds, as an upper bound, for a caller that keeps many to count.
- An application that creates and never deletes reaches the cap and its commits are rejected. It cannot harm the renderer.

Starting values, to be confirmed by measurement. They are derived from the platform proposal's figures: paintings of 30 to 150 KB, and a full repaint of a 53 to 88 KB painting in 27 to 53 ms (roughly 0.5 to 0.6 ms per KB).

| Cap | Value | Reasoning |
| --- | --- | --- |
| Drawings | 65,535 | Fixed by the number range |
| Drawings' records | 4 MB, each drawing charged the memory its record holds (281 bytes on a 64-bit target, 64 more once it has a label or a frame list, and a frame list's entries and a label's bytes at their length): about 15,000 drawings at once | What a drawing holds besides its contents is held to the figure the contents are, so that a stream of empty drawings holds no more than a stream of contents could. Without it, 65,535 empty drawings, 447,643 bytes of stream, held 55 MB (`SOLVEDSECURITYISSUES/015`). Added 19 November 2026 |
| Stored contents | 4 MB | About 25 times the largest measured painting |
| Staged operations | 8 MB | Sending a whole scene at once is one commit holding: the contents plus up to about 3.4 MB of wrappers and attributes (65,535 drawings at roughly 50 bytes each) |
| Chain depth | 1,000 | Parent, source, look and frame links counted together: the nesting reached while drawing. Set by the stack each level takes, 496 bytes measured, within half of a 1 MiB stack (`MAX_DRAWING_DEPTH`) |
| Rendering work | 150,000,000 work units per full rebuild, about 150 ms on oldvga (TODO-8205), counting 27 for each byte of contents replayed and 544 for each drawing painted beside the drawing's own work | Bytes are a poor measure: a few bytes can fill a large circle or draw size-16 text, so the cap is in the renderer's own work units (pixels visited). Measured on the corpus (14 November 2026, M1 Mac mini): full paintings take 12 to 19 million units at the median and 67 million at most (a 274 KB painting); dashboard and game screens take 2 to 4 million. Rendering runs at about 0.7 million units per millisecond, so the cap covers every measured picture with half again in hand and bounds a full rebuild at about 140 ms on that machine. A drawing's work is metered independent of position and clipping, so it is a fixed number per definition. A reused drawing counts each time it is drawn, and macrograph calls count expanded |

Hidden drawings cost storage but no rendering work at a commit. A hidden drawing the receiver's animation state shows is counted when it is shown (see Animation state).

Each byte of contents replayed costs 64 units, what a byte out of a macrograph costs in v1, and each drawing painted costs 64 units whether or not it has contents. Without the second, empty drawings that reuse one another many times over would cost nothing to check and unbounded time to walk. Inside a drawing, shaded and filled areas are paid for whole, seen or not, which is what makes a drawing's work the same wherever it is placed.

Nothing limits how often a rebuild happens. A commit of a dozen bytes can cost a rebuild, so work is not bounded by the bytes received as it is in v1. The receiver reports the work each rebuild cost, and for now that is all (decided 15 November 2026).

**Checking before sending**

- A sender can check a batch with the validator, which is the renderer's own code and caps, so it rejects exactly what the renderer would. Rendering work is computed by the same code, once per definition, and summed over visible uses; a separate calculation would drift and cause spurious failures.

## Left out

Each of these was considered and excluded, either because an existing mechanism already does the job or because it changes graphical capability.

| Left out | Reason |
| --- | --- |
| Separate instance, group, viewport, text and series types | One kind of drawing covers all of them (see Model) |
| Content offset for scrolling | Moving a child group does the same |
| Colour remap per drawing | Redefining, or pointing at a differently coloured source, gives the same result. Its meaning under complement and plane select would also need defining. Cost of leaving it out: more bytes for recoloured symbols. |
| Character sets and macrographs local to a drawing | Every dithered drawing would carry its own tiles. Global tables, as in v1, are shared. |
| Hit rectangle | Deferred until a touch application shows that picking by drawn pixels is not enough |
| Scaling, rotation, mirroring | Changes graphical capability; undefined for line width, patterns and text cells |
| Masks | Changes graphical capability beyond the clip rectangle |
| Binary encoding | A second encoding of the same thing |
| New primitives, pattern libraries, new coordinate system | v1 already has arcs, interpolated curves ([chapter 6](https://vt100.net/docs/vt3xx-gp/chapter6.html)) and display addressing ([chapter 2](https://vt100.net/docs/vt3xx-gp/chapter2.html)) |
| Bindings, parameterised drawings | Logic on the client |
| Client-side animation | Left out until 18 November 2026; now built, without logic on the client (see Animation) |
| Keeping the base picture in the scene | Erase does not reset the colour map or cursor, so rebuilding the base would need the full history of base commands. v2 applications keep their background in a numbered drawing. |

The clip rectangle is the one item kept that v1 cannot do. It adds nothing that can be drawn; it limits where existing drawing appears, and panels and scrolling lists are not possible without it.

## Tests

Four tests gate the work, and none is traded for performance.

1. **Compatibility.** Every existing renderer test produces the same pixels as before.
2. **Repaint equivalence.** For random sequences of `D` operations and base drawing, the screen after incremental repaint equals a full rebuild from the base and all numbered drawings, in pixels and in the pick record. The sequences must mix parent changes, source redefinitions, complement writing, clipping and macrograph changes.
3. **Isolation.** A numbered drawing produces the same pixels on a blank base whatever other drawings were defined or repainted before it.
4. **Failed commit.** For each failure code, a commit that fails leaves the pixels, the pick record and the committed table copy exactly as they were, and reports the matching failure code.

Animation added these (18 November 2026), in `crates/regis/tests/animation.rs`, `damage.rs` and `measure.rs`, `crates/regis-fuzz/tests/regis_animation.rs` and `crates/regis-render/tests/golden.rs`:

5. **Animation equivalence.** For random scenes and random animation states, the picture and the pick record equal those of the same scene committed with those attribute values.
6. **Repaint equivalence under animation.** Test 2's sequences also set layers, alternative looks, frame lists, paint rates, animation states and ticks.
7. **Paint rate.** The picture after `k` ticks holds exactly the pixels the allowance buys; the finished picture equals the picture at once; the pick record at each step.
8. **Background.** Moving a layer-2 drawing over a costly `G0` drawing replays none of that drawing's contents.
9. **Bounding rectangles.** Every pixel a drawing writes lies inside its rectangle.
10. **Golden image sequences.** `regis-render --frames` plays five fixtures (the attributes' examples, the same drawings in each layer and order, a four-frame cycle by both formulas, a drawing with two children painted at their rates), and each image's checksum is held to `crates/regis-render/tests/golden/sequences.txt`, which carries a format version.
11. **The cost of a move.** Moving a 20-pixel drawing 4 pixels over a background drawing and 30 others, measured on 18 November 2026: 1,178,384 work units and 5.4 ms (release build) by a commit with the whole picture rebuilt; 8,965 work units on average, 10,996 at most, and 37 microseconds by animation state. The work is held to 12,000 units a move.
12. **Labels and titles.** `crates/regis/tests/labels_and_titles.rs`: a label and a title are kept at the commit and change no pixel and no pick; they can be changed and removed; a label is read as ISO/IEC 8859-1; one of 100 bytes and one of 1,024 are kept and one of 1,025, or holding a tab or a line break, fails the batch with code 7; the title survives `D(Z)`; the validator gives the same. `crates/regis-minify/tests/rewriting.rs`: the rewriter copies them as written and the rewritten stream commits the same labels and title.

## Open decisions

- [x] Clip rectangle kept, colour remap left out. Confirmed 14 November 2026.
- [x] Cap values: starting figures set in Lifetime and memory, to be confirmed by measurement.
- [x] Transport, input messages and server behaviour are out of scope: this document covers the language and the renderer only. A failed commit changes nothing and is reported to the caller with its code. Decided 15 November 2026.
- [x] Rendering work budget: 150,000,000 work units per full rebuild, from the time a work unit was measured to take on oldvga and the gallery's dearest repaint (TODO-8205; see Lifetime and memory).
- [x] Grammar checked against the renderer's lexer: letters are case-insensitive, spaces and control characters are ignored, a semicolon resynchronises outside strings, and `D(E)` is found by the v1 lexer, which also keeps it out of `L` hexadecimal data.
- [x] Grammar fixed; no longer a draft.

- [x] The picture is rebuilt when the caller asks for one, not at each commit; the work each rebuild cost is reported, and nothing limits how often one happens. Decided 15 November 2026.

All decisions are made. Every figure marked as a starting value is confirmed or changed by measurement during implementation.

## What building changed

The renderer was built on 15 November 2026 (`crates/regis/src/scene/`, `machine/numbered.rs`). Where it departs from the text above as first written, the text has been changed to say what was built. The departures:

1. **Rebuild on demand.** The proposal rebuilt at every commit. The renderer rebuilds when its caller asks (`Terminal::compose`), so that commits faster than frames are merged.
2. **Two costs added to rendering work**: units for each byte of contents replayed and for each drawing painted (27 and 544 since TODO-8205 measured them in time). The proposal counted pixels visited only.
3. **A drawing pays for shaded and filled areas whole.** The proposal said a drawing's work is independent of position and clipping; v1 pays only for the part on the page, so inside a drawing the whole area is paid for.
4. **Nesting is counted as painting nests.** A drawing nests its source and its children; the cap of 1,000 and the search for rings follow those links. A drawing whose parent names it as a source is not a ring, because painting it ends: the ring is a drawing that reaches itself by being painted.
5. **`D` inside a polygon fill is not recognised**, as no command but `V`, `C`, `P` and `W` is; nor is `D(E)` inside any parenthesis when a definition is being received.
6. **A background colour set by `S(I)` does not reach a drawing**, since `S` has no effect inside one and each starts from a fresh context: replace and erase writing inside a drawing write colour 0.
7. **Damage repaint was built on 16 November 2026** (REQ-6329), a day after the rest, as one rectangle found by comparing lists of painting steps; the proposal's bounds of each changed drawing are the steps' areas. The equivalence test is `crates/regis/tests/damage.rs`. *Amended 19 November 2026:* the damage is up to eight rectangles, one for each place apart that changed, each put back and repainted on its own, so that a key pressed at one side of a picture and a meter lit at the other repaint those two places and not every drawing between them (the browser's timed test of page-rules.md RULE-66 found the one rectangle taking 11 milliseconds of the 4 its frame has); rectangles that one drawing's step meets are joined, so a repaint still costs no more than painting the picture whole.
8. **The staged cap counts** the bytes of `D` commands and of definitions received since the last commit.
9. **A validator keeps no pixels**: what the stream draws outside numbered drawings is read and not drawn.

10. **Viewer state, added 16 November 2026** (DEC-6366, REQ-6367): the hover look and pressed look attributes, `H` and `A`, and the hovered, pressed and hidden drawings a receiver sets (`Terminal::set_viewer_state`). The proposal had no receiver-drawn response to the pointer.

11. **Repaint budget, added 16 November 2026** (DEC-6366, REQ-6368): the proposal bounded one repaint and not how often one is bought.

12. **Animation, added 18 November 2026** (DEC-6524, DEC-6382; REQ-6530; neoteletext-common `docs/animation.md`): the attributes `G`, `N`, `F` and `T`, the receiver's animation state, the four layers with the background raster, bounding rectangles, and the paint rate on ticks. The proposal carried over "no client-side animation", which the owner withdrew. Where what was built reads the specification one way among several, or adds to it:
    1. **The paint rate does not charge the bytes of the contents.** DEC-6382 says `rate` × 100 work units a second and that `T1` is a pen moving 100 pixels a second; since a point of line was weighted at 12 units (TODO-8205) the unit of the rate is 1,200, which keeps the pen. A repaint's work units include 27 for each byte of contents replayed, which would make a short line of ten bytes take more than two seconds at `T1`; so the rate pays for everything but those.
    2. **"Given a rate" is a rate that changes.** A commit that sets the rate a drawing already has does not start its painting again; to play it again, define its contents again or hide and show it.
    3. **When a drawing's painting starts, that of the drawings below it starts too**, since they wait for it and then start "in their turn".
    4. **A drawing drawn in another's place uses its frame list and not its looks or its paint rate.** The specification says a frame is drawn "as a source is" and that looks belong to the drawing under the pointer; the rate follows the drawing that placed it.
    5. **Showing a hidden drawing can be refused** (`SOLVEDSECURITYISSUES/014`): the specification's "no animation state can make a repaint cost more than the commit allowed" did not hold for the shown part, because a commit does not count hidden drawings.
    6. **A drawing still being painted has the bounding rectangle it will have when finished**, so that collisions do not change as it appears.
    7. **A part-painted drawing is metered whole at every repaint**, where a finished one pays only for the part repainted.
    8. **`Terminal::animation` and `Terminal::drawing_position`** were added beside the four calls the specification names: a receiver reads the first after a commit to learn what the stream wrote over, and a relative move adds to the second.
    9. **Property testing drives the target `regis_animation`** (DEC-6603, under DEC-6579): `crates/regis-fuzz/tests/regis_animation.rs` runs it on every kept input, then on inputs the library proptest makes anew on each run, reduces an input that fails and keeps it. The library is a development dependency of the crate `regis-fuzz` alone; the renderer has none. cargo-fuzz's engine is C++ and is not used.
    10. **`Terminal::committed_drawing` and `Terminal::visible_drawing`, with the same two on `Validator`,** were added for the page rule table and the server (neoteletext-common `docs/page-rules.md`, RULE-26; `docs/animation.md`, ANIM-17). The first gives a drawing's shown part, layer and depth order as the stream committed them, apart from the animation state, and `None` when it does not exist. The second names the lowest-numbered top-level drawing that is shown and has a bounding rectangle on the screen; a server refuses a sprite sheet that leaves one. A shown drawing that writes nothing on the screen is not one, and the rectangle is the one measured at the commit, so a drawing whose rectangle touches the screen while its pixels do not is named too. `Validator::base_work` gives the work units spent drawing outside numbered drawings, 0 when the bytes drew nothing on the base picture, which a sheet must not do either.

13. **Labels and titles, added 18 November 2026** (DEC-6638 items 3 and 6; the requirements are recorded in rdm under DEC-6638): the attribute `U` and the operation `D(T'...')`, with `Terminal::label`, `Terminal::labels` and `Terminal::title` and the same three on `Validator`. They give ReGIS v2 what the NAPLPS renderer's objects and pictures were given at the same time, so that a screen reader and a page list can treat the three renderers alike. `regis-minify`'s check compares the labels and title a rewriting commits, as it compares pixels.

14. **Provided character sets, added 19 November 2026** (REQ-6764; renderer-parity.md PAR-12, PAR-13). Where what was built reads the specification one way among several:
    1. **The scaling rule is the built-in strikes' own**, each unit pixel taking the glyph pixel its share of the cell starts in. PAR-12 names that rule and also describes it as the pixel "nearest the middle" of the share; the two differ when a glyph is shrunk, and the rule the built-in characters use was kept, so that a provided character is drawn exactly as a built-in one is.
    2. **"Any other byte" is any other byte a string keeps**: the lexer leaves DEL and the controls other than BS, HT, LF and CR out of every string (chapter 7), so only 0xA0 to 0xFF reach a provided alphabet to draw the empty cell.
    3. **Joining follows string order**, the order in which a string's characters are drawn, as visual order, whatever the string direction.
    4. **A form the caller did not give draws the isolated glyph**, and the engine's join-causing tatweel is given as dual-joining, which is how it joins; PAR-13 lists four joining types.

15. **A cap on the drawings' records, added 19 November 2026** (`SOLVEDSECURITYISSUES/015`, TODO-6843, DEC-6850). The proposal bounded memory by the contents cap, the staged cap and a constant; the constant grew with every drawing a stream made, about 841 bytes for each empty one, so 447,643 bytes of `D(S1,S2,...,S65535,C)` held 55 MB. Where what was built reads the proposal one way among several:
    1. **A sixth cap, on what the records hold** (`MAX_DRAWING_RECORD_BYTES`, 4 MB, failure code 8): each drawing is charged the memory its record holds, so about 15,000 drawings can exist at once and not 65,535. The number range is unchanged; a drawing past the cap is not made, and its batch fails, as one past the contents cap is.
    2. **A label and a frame list are kept apart** and charged only once given, since together they are larger than the rest of a record and most drawings have neither.
    3. **The figure is reported**: `Terminal::held_bytes` and `Validator::held_bytes`, an upper bound of what one holds, and `MAX_HELD_BYTES`, the most one can hold besides the font and provided sets its caller gives. The resident size the issue's stream causes is now 2.5 MB, against 4.2 MB reported and the 22.8 MB bound.

The measured cost to v1 of the drawing window every pixel now passes through: 1,600 renders of the seven example pictures took 6.24 s before and 6.70 s after, 7 % more, with the same pixels.

16. **Painting as a show, added 21 November 2026** (DEC-7023, DEC-7031 item 2; REQ-7024, REQ-7025, REQ-7026): the unset paint rate, the receiver's default paint rate, the painted report and replay at a pace (see Paint rate, The painted report and Replay at a pace). The default of the attribute `T` was 0 and is now unset, which with no default rate paints as 0 did. Where what was built adds to DEC-7031 item 2 or reads it one way among several:
    1. **`Terminal::clear_animation` closes episodes too**, being a change of the animation state as `set_animation` is. Naming drawings to watch does not: a drawing already whole when it is first watched is reported at the next of the five calls.
    2. **A change of the default rate opens an episode** for each watched drawing whose rate in force it changes, as a commit that changed the rate does.
    3. **A drawing that became whole and was then deleted before the receiver asked is still reported**; "a deleted drawing's episode is dropped" is read of an episode still open.
    4. **A drawing deleted and made again with the same contents, rate and visibility inside one batch** is, after the commit, the drawing it was: no episode opens and no painting starts, as was already so for the paint rate.
    5. **`Replay::framed`** was added beside `Replay::new`: the first feeds a terminal data stream as `Terminal::feed` does, the second bare ReGIS commands as `Terminal::feed_regis` does.
    6. **A pace's bytes given as 0 are taken as 1**, as its ticks are, so that no pace holds its bytes for ever.
    7. **Passing the hold's cap sets the pace to none** until the caller sets one again, so that a stream too long to hold is not paced in part.

## Sources

DEC, VT330/VT340 Programmer Reference Manual, Volume 2: Graphics Programming ([contents](https://vt100.net/docs/vt3xx-gp/contents.html)). Chapters 1 to 3, 5 to 12 and 15 were read through page summaries, not the raw text. The lexical rules the grammar relies on were checked against the renderer's lexer, which was written from the manual and is tested against screen captures from a real VT340.

- [Chapter 1, Introduction to ReGIS](https://vt100.net/docs/vt3xx-gp/chapter1.html): command letters, persistent state, defaults
- [Chapter 2, Screen Control](https://vt100.net/docs/vt3xx-gp/chapter2.html): erase, scroll, display addressing, pages
- [Chapter 3, Write Control](https://vt100.net/docs/vt3xx-gp/chapter3.html): writing modes, plane select, patterns
- [Chapter 6, Curve](https://vt100.net/docs/vt3xx-gp/chapter6.html): arcs and interpolated curves
- [Chapter 8, Load](https://vt100.net/docs/vt3xx-gp/chapter8.html): three loadable sets of up to 96 characters
- [Chapter 9, Macrographs](https://www.vt100.net/docs/vt3xx-gp/chapter9.html): 26 macrographs, nesting to 16 levels, empty call is no error
- [Chapter 10, Report](https://vt100.net/docs/vt3xx-gp/chapter10.html): input modes and position reports
