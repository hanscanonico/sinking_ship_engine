# 0578 — Which repeats stay

Status: accepted (2026-12-27)

Summary: repeated code is joined where it is one rule written twice, the sim included (its goldens and the soak's digests hold it), and left where only its shape is shared; every repeat of eight lines or more was read one by one, joined or named here with why it stays; shorter ones are joined when met, not hunted; the sim's long functions stay as the reference has them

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
- Kept until timed: nine sky harmonics summed in `common.wgsl` and in `indirect.wgsl`. A shared function takes the array by value, for
  every pixel. The loops over the lamps in `lights.wgsl` share an opening WGSL has no way to hand a body to.
- In the tools: the two command hooks read here-documents each for itself, so one broken does not take the other; `flip.py`'s kernels
  are Warp's, each compiled alone; `noise` in `pack.py` and `film_berg.py` round differently, and what they made is committed; the
  figures' two cap peaks differ in every measure.
- `game/sim`'s long functions stay whole: they are read beside the reference's.

## Consequences

- A new repeat is judged by the first rule, not by its length.
- The scan is a way to find candidates, not a number to bring to nought.
