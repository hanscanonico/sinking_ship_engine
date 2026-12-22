# 0110 — Fine steps for fast bodies

Status: accepted (2026-12-12); amended 2026-12-12 (falls counted, one radius, numbers in data)

Summary: Fine steps for fast bodies: a tick in which any body moves past a radius, any way, falls too (`fast_radii`, 12 m/s), is cut into steps of a quarter radius (`fine_step`), each meeting walls, ceilings and the ground from its own start, so no speed passes a wall, floor, deck edge, box corner or railing; the reference's goldens play without them

## Context

With every copy adding the whole (ADR 0104, 0109), a seat may hold twenty Sprints or twenty High
jumps (spec Q14), and move metres in a tick. Its body must never pass through a wall, a floor, a
ceiling or a railing. A tick's planar move was already cut into steps of at most one body radius,
each ending with walls having the last word, which holds a body out of any wall however thin.
Falls and ceilings, though, were met once a tick, from the feet at the tick's start: a fast slant
could cross a box's top inside one tick and be found under it.

As first shipped, a tick went fine only for a planar move or a rise past two radii (24 m/s). The
review found what that missed: a fall mostly downward was met once a tick at its end, so one
falling past a box's corner or a thin deck's edge, over it as its feet crossed the top and past
it a tick later, fell through to the deck below; and a body at 12–24 m/s (stacked Heavy hands or
Brace kick knockback, five Sprints, a charged re-shove) met a low wall's top at its feet before
the tick, so one knocked at it with its feet sinking past the top went through.

## Decision

1. The planar steps stay as they were: at most a radius each, walls having the last word.
2. When any moving body's whole displacement in a tick, `|vel| · dt`, falling and rising
   included, is past `fast_radii` (1) body radius — 12 m/s — the tick goes **fine**:
   `ceil(move / (r × fine_step))` steps, `fine_step` 0.25 radius, and every step meets walls,
   railings, ceilings and the ground from its own start, as a tick does: the feet before the step
   are the step's. Under a radius a body's end still covers where its middle began, so no thin
   wall, deck edge, box corner or railing lies wholly between two of its places. Both numbers are
   in `data/rules/brawl.json`; `fine_step` must stay under a radius less `body_give`, so a body
   pressed into the thinnest wall never passes its middle (`BrawlRules::problems`).
3. The count follows the displacement, so a body twice as fast takes twice the steps; while one
   body goes fine, every moving body of the tick takes its steps (they meet each other in them).
4. Climbers and seats hanging by a hold (ADR 0106) are out of the move, so out of its steps; a
   scramble is slow (at most `scramble_pace_low`) and never makes a tick fine by itself.
5. The reference had no fine steps: `BrawlRules::default()` has `fast_radii` infinite, and the
   Unity port's goldens play `matches::reference_rules()`, which sets it so; they are unchanged.

## Consequences

- Ordinary play now goes fine too: a fall past 12 m/s (from 3.6 m: overboard from most decks, off
  her stern on end) and the rare charged re-shove. Our goldens (`golden_1701_8`, `survival_1_8`,
  `fast_hit_digests`), every quick soak digest, the data hash pins and `brawl.json`'s
  `data_numbers` line moved with it; `walk_graph` did not.
- In the quick soak's steamer seed 1, 254 of some 19,000 ticks went fine, at 5.6 steps each on
  average; the quick soak's tick times stayed within its noise (p50 0.2–0.7 ms a ship).
- A body at 1200 m/s takes some 400 steps a tick: costly, but only for the ticks it moves so.
- Tested in `game/sim/tests/fast_bodies.rs`: thin walls at 5 to 3000 m/s, twenty Sprints into a
  wall and a railing, five Sprints running and jumping into a railing, twenty High jumps under a
  deck and in the open, a fall at any speed landing on a top it crosses, a steep fall at 13–120
  m/s past a box's corner and a thin deck's edge (both landing on it, which failed before the
  amendment), a knockback at 12.5–23 m/s at a low thin wall (failed before it), and one at 15–20
  m/s into a railing tipping over it.

## Soak

The wide soak (`--ships all --seeds 1..3 --seats 8`, 24 matches, eight ships) on this code: no
panic, no hard finding; every match ended. Soft: 46 stuck reports in three matches, against 7 in
one on the code before the amendment (its own run, same seeds), and 4 eyes in her solids
against 7. Of the 46, 16 are the steamer's seed 1: seven bots brawling over bonuses in deckhouse
cabin 4 for a minute, holding stacked Heavy hands and Brace kicks, so knocked into its walls at
12–22 m/s (fine ticks, every one held inside the cabin) and rarely 0.5 m from where they stood;
29 are the Titanic's seed 1 (7 before), hunters on her open decks late; one a freighter bot
going for a bonus in her mess. The same three matches show the same reports when only planar
moves and rises past a radius go fine, so they follow the matches' changed course rather than a
body held by its steps. ADRs 0109 and 0111 had no soak of their own on record: this one stands for
them. Tick times are not compared: the run shared its cores with the test suite.

