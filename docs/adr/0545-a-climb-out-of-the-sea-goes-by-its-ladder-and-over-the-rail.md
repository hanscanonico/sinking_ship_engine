# 0545 — A climb out of the sea goes by its ladder and over the rail

Status: accepted (2026-12-25)

Summary: A climber slides onto its ladder and rises over the railing or bulwark at its head, legs drawn up, before it steps in (`Movement::climbs_by`, `Surfaces::stands_over`, `ladder_to`; ours only); others see its hands on the rungs by turns, then on the rail, and its feet lifted over it (`climbs_by` in `people.rs`); ladders are drawn down to the sea from any deck

Changes: extends 0457 and 0471 (others see a climber's hands where it has them), 0461 (the climb over her side)

## Context

Filmed close by on the ferry and the trawler, someone climbing out of the sea had four faults.

- A ladder is taken from up to a body's reach past its end, and the climb went straight up from
  there: up bare plates, a metre beside the rungs.
- Their hands waved at nothing. Only one's own hands, seen from one's own eyes, held rungs.
- They rose to the deck's height and then slid in through the railing at the ladder's head, or
  through the bulwark.
- The ferry's ladders hang from a raised deck and were drawn to a length from it: they stopped
  about 2 m over the sea.

## Decision

1. **A climb ends on its ladder**, a body's radius within its ends, and the body slides along to it
   by `PART_STEP`, 0.1 m, a tick at most as it rises. Where no one can stand there, it ends where it
   did.
2. **It rises over what stands on the edge.** The feet go up to 0.35 m under the top of the railing
   or the bulwark (`KNEES_UP`: the legs are drawn up), then in and down to the deck. The climb takes
   the ticks it took. A railing already broken off is not gone over.
3. **Hands as others see them**: on a ladder, each on its rung by turns, as one's own are; then,
   one after the other, on the rail. By no ladder, flat up her side, then on the edge.
4. **An ankle is lifted over the rail** as it goes by it, 0.6 m at most.
5. **A ladder is drawn from its deck to under the waterline**, whatever its deck's height.

1 and 2 hold by `foot_round`, ours only: the reference's rules keep theirs.

## Consequences

- The bots' recorded matches and the soak's digests change: every climb moves.
- Over 3,840 matches (five ships, seeds 1 to 768, 8 seats), before and after: seats thrown 18 and
  15, out 29,175 both, shakes 382 and 434, findings of a stuck bot 11 and 27. Shuffled between the
  two sets, no ship's shakes or stuck bots differ by more than chance: 11 of the 27 are one match,
  behind the steamer's funnel. The tug, 1 match with a stuck bot to 5, was played 1,536 matches
  more a side: 11 and 7. Her contacts: 363 findings both.
- Left as it is: the gap between the tug's stair and her rail, where a bot that walks down into it
  is held as she lists, before and after.
- Known on her first piece, on her own decks. Elsewhere a climber's figure is as it was.
- `a_climber_goes_up_on_its_ladder_and_over_the_rail_at_its_head` climbs every ladder of six
  ships; `a_climbers_hands_are_on_the_rungs_then_on_the_rail_its_feet_go_over` holds the figure to
  the ferry's.
