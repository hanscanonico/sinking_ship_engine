# 0122 — The small Titanic dropped from the fleet

Status: accepted (2026-12-13)

Summary: The small Titanic dropped from the fleet: her ship, sinking, looks, translations, looks shot and trailer shots gone from the game; the reference keeps her for its goldens (`reference_data.rs`'s `DROPPED`), and the tests of the engine on her read the reference's copy (`common::on_reference`); the Titanic stands in as the liner

Changes: revises 0117 (the reference holds a ship the game dropped)

## Context

The owner asked for the small Titanic to be removed. She was the reference's cut-down Titanic,
laid out as the reference had her (ADR 0117 left both Titanics out of its rework). The Titanic
is still in the fleet.

Some tests used her as the cheap liner: a ship with a liner's rooms, funnels and bunkers that
bakes in a fraction of the Titanic's time. The reference's goldens (`game/sim/tests/golden/`)
were answered on a fleet that includes her, frozen in `game/sim/tests/fixtures/reference`.

## Decision

1. **She leaves the game's data.** `data/ships/small_titanic.json`,
   `data/sinking/small_titanic_open_sea.json`, her looks in `game/drawing/data/ships.json`, her
   translations, her hit fixtures (none of which a test read), her looks shot
   (`small-titanic-deck`: the looks are 16 shots now), her trailer shots and the soak's memory
   estimate for her. The menu, quick games and the soak's `--ships all` read the fleet from
   `data/ships`, so they no longer offer her.
2. **The reference keeps her.** Its frozen fleet is never edited (ADR 0117), so the goldens of
   `tests/golden/` that run on her (`sink_bake_golden`'s `small_titanic_open_sea:1701`, the data
   numbers, her structure) are unchanged. `reference_data.rs` lists her two files as `DROPPED`:
   held in the reference, absent from `data/`.
3. **Tests about her part of the engine stay on the reference's copy of her**, through
   `common::on_reference`: the stiff flood group let go (`flood_bake.rs`, ported from Godot's
   `test_flood_released.gd` on her, seed 1), the warm building every frame she turns onto
   (`shape_stock.rs`), and the walk graph's ways out of her double bottoms and passages
   (`walk_graph_titanic_spaces.rs`).
4. **Tests that used her as one ship among the fleet drop her**, and those that used her as
   the liner take the Titanic: her bodywork's runs, her bunkers' coal, the mess tables (56 on
   the Titanic, 40 on her), the side-by-side bake stopped part way, and her big rooms' lamps
   (the floor in reach of a lamp now checked in the Titanic's biggest room, not her third-class
   open space). The funnel standing in a room is the steamer's. The fleet's `ship_of` and a
   variant's looks are checked on other names.
5. **The bots' own walk-graph golden loses her section** (`tests/ours/walk_graph.txt`: the
   golden names its own ships, so her lines were cut, and a rewrite moved no other ship's).

## Consequences

- The Titanic is the only liner, and the drawing and sim tests that took her place cost more
  time.
- The data's hash changes, so an online server must run this build's data (ADR 0118).
- A replay recorded on her names a ship the fleet no longer has. The menu's choice of ship
  falls back to the first when saved choices still name her.
- The trailer `scripts/trailers/fleet.json` says "Seven ships." A trailer already cut from it
  still shows her until it is cut again.
- Earlier ADRs that name her are history and are left as written.
