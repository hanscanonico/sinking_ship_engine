# 0059 — The bots' answers are ours; the sim's rules stay the reference's

Status: accepted (2026-12-09); revised by 0106, 0117, 0160

Summary: The bots' answers are ours; the sim's rules stay the reference's

Changes: revises 0020 (stuck bots no longer kept; the soak's digest baseline and replay check)

## Context

`game/sim` was ported file for file from the Unity port's C#, bots included (`sim::ai`), and
held to its golden answers. ADR 0020 found bots stuck in the soak, walking into walls and
waiting behind crowds, and kept them: they matched the reference line for line, and any fix
would have broken the goldens that play whole matches of bots.

The owner has decided that the bots may now part from the reference. The sim's rules and
physics stay held to the Unity port's goldens; the bots get golden answers of our own.

## Decision

1. **Two folders of goldens.** `game/sim/tests/golden/` keeps the reference's answers for the
   sim's rules and physics, unchanged, never rewritten. `game/sim/tests/ours/` keeps every
   golden whose answer hangs on what the bots decide or on the code under `sim::ai`:
   - `golden_1701_8`, `fast_hit_digests`, `survival_1_8`: whole matches of bots
     (`tests/whole_matches.rs`);
   - `walk_graph`: the bots' walk graph of her decks, its zones, portals and searches
     (`tests/walk_graph_golden.rs`);
   - `bot_floor_way`: the bots' ways round over the floor (`tests/bot_floor_way_golden.rs`).

   They moved with their values unchanged. `walk_graph` and `bot_floor_way` still hold the
   points Godot kept in 32-bit vectors to within a share, as before.
2. **One command writes ours anew:**
   `REWRITE_OURS=1 cargo test --release -p sim --test whole_matches --test walk_graph_golden --test bot_floor_way_golden`.
   The commit that rewrites one says why its answers changed.
3. **What else hangs on the bots is checked against itself, not a recorded answer**: a match
   replayed from its log, side by side on any thread count, continued from a snapshot. The
   soak keeps a baseline of its own of every quick match's digest (`--accept` rewrites it).
4. **Bot behaviour tests** ported from the C# (`tests/bot_*.rs`) stay as tests. Where a fix
   to a bot changes what one asserts, the test changes with the fix and says why.
5. **The bots' code is no longer a translation.** Functions under `sim::ai` may be split,
   renamed and changed; the rest of `game/sim` stays file for file (docs/porting.md).

## Consequences

- A change to the bots is judged by the soak (matches end, no hard finding, fewer stuck) and
  by the bots' own tests, then its goldens are rewritten, not by matching the reference.
- A change to the sim's rules that moves a bots' golden still shows: the rule's own reference
  goldens fail first, and ours are rewritten only by a commit about the bots.
- The reference's whole matches are no longer reproduced: comparing the Rust bots with the C#
  ones means checking out the commit before the first bot change.

## Soak notes (2026-12-09)

Stuck findings (soft) before the first bot change and after the three below, 8 seats unless
said; every match ended, with no hard finding after:

| Set | Before | After |
|---|---|---|
| every ship, seeds 1..3 | 0 | 0 |
| every ship, seeds 1..10 | 10 (6 bots) | 7 (5 bots) |
| the quick set (seeds 1..4) | 5 (1 bot) | 0 |
| Titanic, 64 seats, seeds 1..2 | seed 1: 0; seed 2: a panic at 5:55 | 0; both end (20:01, 14:13) |

1. A seat on another piece of her, once she broke, read by its surface in the bot's own frame:
   out of bounds. Such a seat is no target, and its surface reads as none.
2. A crate sliding beyond a wall read as coming at the bot, whose dodge then held it in a
   corner of the steamer's saloon: a crate it has no line of sight to is not dodged.
3. A crate the slope pins against a bot reads as coming for good: a bot that has stood still
   two thinks dodges none.

Left: a steamer bot dodging crates that slide to and fro past her hatch, two Titanic bots in
one ladderway, and one each on the steamer and the tug.
