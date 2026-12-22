# 0117 — Her spaces lead somewhere: four ships reworked, the reference's goldens on its own fleet

Status: accepted (2026-12-12); revised by 0122 (the reference holds a ship the game dropped), 0134 (the Titanic is reworked), 0139 (Steady reworked), 0142 (Undertow reworked), 0146 (the sinking scenarios and the pacing are ours) and 0166 (the tug is reworked)

Summary: Her spaces lead somewhere: the trawler's, steamer's, barque's and freighter's dips, stairs side by side and dead ends reworked into ways through (the freighter's middle hold a room); a lower deck needs two ways up, stairs within 3 m one way, a deck under 20 m² one; the reference's goldens read its own fleet, frozen in `game/sim/tests/fixtures/reference` (`common::on_reference`)

Changes: revises 0059 (the reference's goldens read the reference's data, not `data/`)

## Context

The owner found "useless stairs and rooms" aboard the smaller ships. Most of them came from the
Godot game's issue #148 ("every part of her a place you can be"). It made the hull's voids
walkable so the iceberg's gash opens a room a player can stand in, but nobody designed them as
places:

- the trawler's and the steamer's wing passages were dips: down one stair, back up another to the
  same deck;
- the trawler's fore stores and the steamer's aft peak and forepeak were dead ends reached by
  two stairs side by side, or by a chain of them;
- the freighter's holds, which the gash crosses most often, were voids nobody could enter.

The pairs side by side came from the reference's lint, `every_lower_deck_has_two_stairs_up`. It
counted stairs, not ways, so its generator met it with a 2 m wide stair into a 10 m² store.

The JSON in `data/ships/` is the source of these ships now: no generator in this repo writes it.
The goldens copied from the Unity port (`game/sim/tests/golden/`) read `data/` too, so any change
to a ship moved the reference's answers.

## Decision

1. **The owner chose to rework them, not remove them.** A space the gash can open stays a space
   someone can be in, but it leads somewhere. The tug and the ferry were reviewed and left as
   they were; the Titanics are out of scope.
   - **Trawler.** Each wing passage has one stair down from the working deck and a watertight
     door at its after end into the fish hold. The fore stores have one stair and a watertight
     door aft into the fish hold. The new doors are walk-through but watertight (shut, never
     leak), so her flooding is the same. The double bottoms stay crawl nooks, one stair each: a
     manhole between them was tried, but neither the walk graph nor a body could pass it.
   - **Steamer.**
     - Where two stairs touched (into the lower aft stores and into the chain locker) there is
       one.
     - The poop's two stairs into the steering gear stand at her sides, 7 m apart.
     - A short stair and a watertight door join the aft stores to the aft port cabin, a loop
       from the poop to the cabins.
     - The wing passages are crawl niches with one stair and their bonus spot. The rail across
       the stair's foot is gone: from the deck it guarded the far edge of a hatch the stair now
       fills, and from below it kept every body out of the niche.
     - The three scraps called "engine room" are named as the galleries they are.
   - **Barque.** Watertight doors join the hold to the engine room and the sail locker (as the
     ferry's door: open, shut at the hit, sometimes jammed), making the lower hold a way through.
     One of the hold's two stairs side by side is gone.
   - **Freighter.** Her middle hold (cell `hold_2`) is a room, "hold":
     - a floor on the tank top at -9;
     - two 9 m stairs at opposite ends and sides, heads 36 m apart;
     - a bonus spot, and cargo dressing.
2. **A lower deck needs two ways up, not two stairs**
   (`ship_layout_lint::every_lower_deck_has_two_ways_up`):
   - stairs whose heads stand within 3 m of each other are one way;
   - a deck under 20 m² of floor needs one way.

   The Titanics, left as the reference laid them out, keep the old count, side by side or not.
3. **The reference's goldens read the reference's fleet.**
   - `game/sim/tests/fixtures/reference/` is `data/` with the four ships as the reference had
     them; Git stores each file that matches once.
   - A test held to `tests/golden/` runs its body in `common::on_reference`, and every data
     helper on its thread reads that folder. So do two ported tests that pinned the old ships'
     counts and one barque flood (`data_loaders::a_ship_loads_part_for_part`,
     `flood_invariants::a_pocket_leaked_under_its_floor_is_let_go_not_lost`).
   - `reference_data::the_reference_is_the_games_data_but_her_reworked_ships` keeps every other
     file of the copy equal to the game's. A change to the rules' data still shows in the
     goldens and must be made in both places.
   - Every other test reads the reworked ships: the lints, floating level, foundering on her sure
     hit, bonus spots, headroom, walking every stair.
4. **Ours moved with them** (ADR 0059): the whole matches, the walk graph, the floor ways, the
   drawing's snapshots and the soak's digests were rewritten. So were the default match's data
   hashes (`survival.rs`), and the bot tests that named the old pieces (`walk_graph`,
   `walk_graph_spaces`, `swimming`, `bonus_spots`, `hold_dressing`).

## Consequences

- A replay recorded on one of the four ships before this change is refused as data that changed:
  her data hash is no longer the one it was recorded under.
- A ship's change is judged by the fleet's checks and the soak. The reference's goldens no longer
  see the four ships as they ship.
- Reworking a Titanic means taking it off `LAID_OUT_BY_THE_REFERENCE` and adding it to the
  reference test's `REWORKED`.

## Soak

The four ships, seeds 1 to 8, 8 and 2 seats (64 matches), before and after: no hard finding
either way. Reports of a stuck seat (soft):

| | barque | freighter | steamer | trawler |
|---|---:|---:|---:|---:|
| reference | 12 | 0 | 2 | 0 |
| reworked | 1 | 0 | 13 | 2 |

None of the reworked ships' is at a place this change made. The steamer's are 11 reports of one
crowd brawling over a bonus in deckhouse cabin 1, on seed 4 with 8 seats, and two bots, one on the
boat deck and one bracing in a gallery. The trawler's two are one bot on seed 3 with 8 seats,
pressing against the rail beside the galley's stair to the engine room. All of those places are as
the reference laid them out, as is the barque's charthouse. The soak's first run of the rework
found bots held at a steamer niche's stair and at the trawler's manhole; both were fixed as
above. The quick set's digests were accepted.
