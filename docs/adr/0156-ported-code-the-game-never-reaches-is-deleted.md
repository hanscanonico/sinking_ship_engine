# 0156 — Ported code the game never reaches is deleted, not listed

Status: accepted (2026-12-16); loose props drawn again by 0173

Summary: Ported code the game never reaches is deleted, not listed: what no binary, example or tool reaches goes with the tests that held only it; a missing feature is ported again, or taken back from commit `32ef4161`, in the change that draws it (the ADR's table says where each was)

## Context

`game/drawing`, `game/shell` and `game/sound` were ported from Unity ahead of the client that
calls them. `drawing_reached.rs` holds each `pub fn` to being reached by the game or listed
with a reason, and the lists had grown to 165 lines. Most named functions Unity draws with and
our client never called, or had replaced by other code. They were still compiled, tested,
linted and read on every change. `rustc` says nothing of them, as they are `pub` in a library.

## Decision

1. **What no binary, example or tool reaches is deleted**, with the tests that held only it.
   It was found from `rust-analyzer scip`'s references, flooded from every `main`, example and
   trait implementation, and the compiler and the tests confirmed it.
2. **A missing feature is not kept as unreached code.** It is ported again, or taken back from
   history, in the change that draws it. The lists keep read-outs and fixtures that tests hold
   live code with, and a few superseded functions the tests still check it against.
3. Small accessors that tests read live code through stay, and so do the examples: they are run
   by hand.

## What went, and where it is

Each is whole in commit `32ef4161`, beside Unity's own in `../sinking_ship_unity`.

| Feature never drawn | Our port, under `game/drawing/src` unless said |
|---|---|
| The bake's countdown and bar | `bake_hold.rs` |
| The cells overlay (`--observer-cells`) | `cell_overlay.rs`, `cell_shapes.rs` |
| Lids keeping the sea off open decks and waists | `deck_lids.rs`, `waist_lids.rs` |
| Murk, fog and exposure with the eye under a cell's water; the swimmer's veil | `eye_water.rs`, `swim_veil.rs` |
| Drops on the lens | `lens_drops.rs` |
| Chevrons and names over brawlers | `seat_marks.rs` (`chevrons`, `Mark::name_at`) |
| The hands' glow as a shove comes | `seat_charge.rs`, `charge_look.rs` |
| Loose crates, tables and chairs drawn | `ship_drawing.rs` (`props`), `game/client/src/prop_models.rs` |
| The observer's and the follow cameras | `view_cameras.rs`, `observer_camera.rs`, `free_camera.rs` |
| Watertight leaves sliding shut | `door_fittings.rs` (`slide`) |
| A door lamp's caged fitting | `lamp_fittings.rs` (`hang`) |

Superseded by the client's or Shoal's own: `eye_reflection.rs`, `wetness.rs`, the lamps' bounce
and day per room in `ship_lamps.rs`, `game/shell/src/match_arguments.rs`, the replay clock and
timeline in `game/sim/src`, the sound events in `game/sound/src/events.rs` (the client plays
`CuePlanner`'s cues), and the reader of a baked sinking's bytes in `sink_timeline.rs`.

## Consequences

- Nothing the game draws, plays, sends or simulates changes: the goldens, the soak's digests
  and the looks are held as they were.
- The lists are down to about 50 lines, each a read-out, a fixture or a superseded function
  with its reason.
