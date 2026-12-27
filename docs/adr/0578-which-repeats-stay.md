# 0578 — Which repeats stay

Status: accepted (2026-12-27), amended 2026-12-27

Summary: repeated code is joined where it is one rule written twice, the sim included (its goldens and the soak's digests hold it), and left where only its shape is shared; every repeat of three lines or more in Rust and four in WGSL that holds more than arguments and data was read, joined or of a kind named here with why it stays, and so was every function and stretch of four lines or more of one shape whatever its names; shorter ones are joined when met, not hunted; the sim's long functions stay as the reference has them, and the long ones elsewhere were read one by one, split where they did several jobs in turn, or left for a reason named here

## Context

The owner asked for the code and its architecture to be improved until nothing more was worth it. Ranking functions by length, and
then copied blocks by a scan, kept finding the same rule in several places: which cell is on an opening's other side stood ten times
in the flooding, the sRGB curve four times in the renderer's crates and the asset's. A scan sees only runs of the same lines, so a
short rule hides in it.

## Decision

- One rule, one place: if a change to one copy would have to be made to the other, they are joined. That holds in `game/sim` too: it
  answers as the reference does (goldens, digests), which does not need its repeats kept.
- Alike in shape only, left:
  - `has`, `dress` and the `Placed` of each fittings module: a module's own interface, its parts and its order its own.
  - `reach`, `holds` and `add_contacts` of `DoorLeaves` and `FallenFunnels`, `grab` of `BotBonuses` and `BotProps`: the same questions
    asked of different things.
  - The order on `Way` in `RoomDaylight` and `RoomSound`: what a heap asks of a type, on types of their own.
  - The mixer's `Layout`s and argument lists: its per-sample step, inlined.
  - `GpuModel`'s two uploads, a hit's gash and a cause's in `IcebergHit`: the same fields read from different types.
  - `Grain`s pushed in `GashFx`, `Spot`s in `HoldDressing`, the feed's sentences, two pipelines' descriptions: data.
  - Arguments handed on: `capture`, `transfer`, `piece_pose`, `prop_stood`, `placements`, `put`.
  - `Neighbourhood` made where none is given (cornices, beams): an idiom of Rust's borrows.
  - `round_half_away` and `round_half_even`: one ends as the other does, and each is read against its C#.
  - Threads sharing out work in `bodywork` and in `net`'s room: `net`'s goes on where a thread cannot be had.
- Kept apart by their crates: `shoal_ui` depends on neither the meshes nor the renderer, so its sRGB curve and its bind entries are its
  own; `drawing` does not know the renderer, so its `Wave` is its own.
- The loops over the lamps in `lights.wgsl` share an opening WGSL has no way to hand a body to.
- In the tools: the two command hooks read here-documents each for itself, so one broken does not take the other; `flip.py`'s kernels
  are Warp's, each compiled alone; `noise` in `pack.py` and `film_berg.py` round differently, and what they made is committed; the
  figures' two cap peaks differ in every measure.
- `game/sim`'s long functions stay whole: they are read beside the reference's.

## Consequences

- A new repeat is judged by the first rule, not by its length.
- The scan is a way to find candidates, not a number to bring to nought.

## Amendment (2026-12-27): down to four lines

The first reading stopped at eight lines, and the scan it leaned on had printed only its first 45 finds. Read on to four lines, it gave
some seventy more rules written twice or more, small ones with no name: how fast a body moves while a blow holds it
(`PlayerState::moving`), what a plan covers along one axis (`Rect2::span`, nineteen places, most written differently enough to hide
from the scan), C#'s order of doubles (`SimMath::compare`, three), a menu's scroll bar (three). They are joined.

What stays at that length is of the kinds above, and:

- Tables that only look alike. The lamps' cube faces and the probe's differ in three rows of six, as the probe's cube is mirrored: joined,
  one of the two would be drawn wrong. Read a table to its end before joining it.
- `exact_math`: the C library's own functions, line by line.
- The first lines of loops that then do different things (a seat passed over, a zone's corners, a boil gone).
- `needless_pass_by_ref_mut` in the client: `&mut` there says that a call changes something.
- `Spring` in `arm_life` and in `figure_spring`: one keeps its frequency, the other is given it at each step.
- Structs copied across crates that do not know each other, as `Wave`: `Sprite`, `Stir`, a corner of a mesh, a cloth's pattern.

## Amendment (2026-12-27): three lines, and the shaders

Three lines gave some twenty more: how what a body or a crate touches holds it (`Contact::hold`), the xorshift written four times
(`Draws`), a stagger, a moment read as `MM:SS`. What is left at three lines is chains of calls, fields and the heads of loops, so the
reading ends there: under it a repeat is a statement.

The scans had read Rust only. In the shaders the fog had its own copy of the lamps' grid and falloff and of the sun's cascades, and the
Milky Way's angles, the Catmull-Rom weights, the screen's dither and the harmonics' basis stood two or three times each.

The nine harmonics' sum was kept apart until timed, as a shared function takes the array by value for every pixel. Timed, it costs
nothing (`sh_sum`; Titanic at 1600x900 on an RTX 5070 Laptop, four runs each way in turn, the lit pass): 6.385 ms against 6.391 in a room under the
probe, 3.053 ms against 3.065 from over the sea.

What stays:

- `noise` in `film_water/pack.py` and in `models/film_berg.py`: each picks its corners' slopes otherwise, and each has made a film's
  asset that is committed. `flip.py`'s kernels too: joined, they could be proved the same only by simulating the film's water again.
- `strip_heredocs` in the two hooks: each hook is one file that must run alone, and each reads a here-document as strictly as it needs.
- The Blender scripts' heads: each is run by itself, and finds `kit` from there.
- `Placed` fields, the snapshot's seats asked for, `text` and `json` (a line feed is written otherwise): under a line of rule each.
- A copy may lack a condition the other has. A house's windows and ports do not keep off its ends as its doors do: joined with them,
  the Titanic lost 32 windows, and the drawn goldens said so.

## Amendment (2026-12-27): one shape, whatever the names

Every scan above compared words, so a rule written again in other words hid from all of them. Read by shape alone (each name replaced by
its place in the order they come in), 10,039 functions fell into 115 groups and the bodies of functions into 98 stretches of five
lines. Some forty were one rule: the bots' open set, a binary heap written twice; a smoothstep's curve, 25 times (`ease`); whether a plan
covers a point, its edges with it, eight times (`Rect2::covers`); union-find, four times; the sim's vectors as the drawing's, a dozen; a
whole hull, three; the player's keys and the pad's buttons, given and exchanged alike. They are joined.

The strict lints (`pedantic`, `nursery`) were read for faults: three of the joins above came of them and the rest is taste. No
public item is named only where it stands, and no crate depends on one it should not.

What stays of one shape:

- Numbers read as kinds (`from_i32`), lists of kinds (`matches!`), events and fittings made field by field, getters, `min` beside `max`,
  a trait written for two types, and readers told apart by the type they give.
- Two things alike today for reasons of their own: `is_seat` and `over_legs`, a vent's openings and a flood's, the plates of two menus.
- Where an edge crosses the sea: `hydrostatics` has it plain, `ship_motion` within the inmost loop of her flooding.
- `spatial_index`'s two walks over its cells: one gathers, the other stops at the first, and the bots ask it at every step.
- The sRGB curve in `shoal_mesh` and in `shoal_ui`, which do not know each other.

A small function moved to a module of its own is no longer inlined in the `play` profile. With the heap and `covers` so moved, the
slowest hundredth of the Titanic's ticks took 3.34 ms and not 3.15 (five runs each in turn); marked `#[inline]` they took 3.18, within what
two runs of one build differ by. Time a join in the bots' search or in what the sim asks at every step.

Read once more one by one, each remaining repeat given its reason, ten that the kinds above had covered were rules after all: the shoelace
(`Shoelace`, written five times), the boxes round a hull's runs, equal bays along a wall, a gash's equal lengths, points spread over a
room, a cell's bounds, a stereo sample between two, what a search has reached nearest first (`Nearest`). A kind excuses nothing by
itself: name the reason for the pair.

## Amendment (2026-12-27): the long functions, one by one

Thirty-nine functions ran past 150 lines. Those outside the sim had only been measured; read, seventeen did several jobs one after
another and are steps with names now, in the order they were in: her body (decks, walls, ladders, hull), the settings' pages, a
house's face, a sinking's plan, a frame's instances. `Movement::move_` was not as the reference has it: slams (ADR 0294)
and a body's coming to rest (ADR 0264, 0271) were ours, after its loop, and are steps of their own.

Length alone is no fault. What stays whole outside the sim, each for its own reason:

- `Renderer::made`: near half is the renderer's fields given their first values; the rest makes some thirty parts, most from the views
  of those before, so any part of it taken out is handed them all.
- `AirGpu::new`: the nine passes' bindings, each a list read beside its shader; its textures are made apart now.
- `PourPlan::plan`: one sheet worked out from two heads, with five ways to be none at all; what a door leaves open is asked apart now.
- `FloodMesher::corner`: run for every corner of the water every frame; which neighbours share the corner decides its place, its height and
  its slope alike.
- `script::parse` and `Playtest::obey`: one arm a command, most of one line; the first is the list of the commands and how each is
  written, the second what each does.
- Two of the client's tests, `a_match_played_is_kept_and_its_replay_plays_it_again` and
  `the_replays_list_and_a_replays_plate_are_drawn_and_heard`: a player's way through, each step from the state the last one left; in
  parts, each part would play the match again.

The sim's thirteen were found whole in the reference's C# one by one: `gather`, both `problems`, `pow`, `kernel_rem_pi_over_2`, `lifted`,
`shoves`, `stepped`, `downhill`, `newton_with`, `forces`, and the makers of `SinkSchedule` and `SinkStepper`. `gather` holds rules of
ours too, but within the reference's two loops, not after them.
