# 0104 — Bonus supply: steady, uncapped, stacked whole, on her open decks too

Status: accepted (2026-12-11); extended by 0610 (those that lie below from the start)

Summary: Bonus supply: steady, uncapped, stacked whole, on her open decks too: the first 8 s in, then every 15 ± 5 s; a planned bonus may come to her spawns as well as her rooms' spots; no ceiling aboard (`most_aboard` gone); every bonus held adds the whole of what one gives (`stack_share` gone), clamped only where the physics needs it (slopes to 90°, a shove's share to none); a kind checked for any count; old bonus replays refused

Changes: revises 0076 (no ceiling of two aboard)

## Context

Bonuses came as the reference games had them: the first 20 s in, then every 45 s give or take
15 s, at most two aboard at once (`most_aboard`), only at her rooms' bonus spots. A seat
holding more than one of a kind got a shrinking share of each further one (`stack_share`, half
the one before), and every kind was checked as the most any number of it could give, so the
brawl's numbers stayed within what its physics was tuned for. In a match of a few minutes this
meant three or four bonuses in all, mostly below decks, and nothing to fight over on deck.

The owner asked for bonuses to be a steady part of the fight (Q4), for no ceiling on how many
lie aboard (Q13) or on what a stack gives (Q12), and for no bound on the speeds a stack reaches
(Q14: what goes too fast is a later change's to sub-step).

## Decision

1. **Steady supply.** `data/rules/bonuses.json`: the first 8 s in, then every 15 s give or take
   5 s, on her sinking clock (so the fast clock quickens it as before), about three times as
   many. The plan is drawn once at the start from the seed stream `"bonus"`, as before.
2. **On her open decks too** (`deck_spots`): a planned bonus may come to a place a seat may
   spawn (her layout's spawns) as well as to a room's bonus spot; the pick lands on the open
   places of both, where the open decks are those still dry and standing, no bonus lying
   within `deck_clear` (0.5 m). A bonus on her open deck that the sea takes goes afloat
   (ADR 0105); one at a room's spot is lost when its room is wet, as in the reference.
3. **No ceiling aboard.** `most_aboard` is gone from the rules, the data, the loaders and the
   data hash's text. A planned bonus comes whenever a place is open.
4. **Stacked whole.** `stack_share` is gone, and with it `BonusKind::stacked`, `stacked_most`,
   `next_share` and `SeatRules::at_most`. Every bonus a seat holds adds the whole of what one
   gives over the brawl rules' (`SeatRules::give`): two High jumps are two jumps' worth over the
   rules' jump. High jump stays additive like the rest.
5. **Clamped only where the physics needs it** (`SeatRules::of`): a grip angle and a stand
   limit no steeper than any face (90°, `ANY_FACE_DEG`), a share of a shove no less than none.
   Nothing else is bounded.
6. **Checked for any count.** A kind plays when one of it does (`SeatRules::problems`) and every
   rule it sets moves away from the brawl rules' one way only — a jump, grip angle, stand limit
   or reach no lower than theirs, a ladder pace no slower — and its grip angle rises no faster
   than its stand limit, so a stack of any size keeps the grip under the stand. The fastest
   speed and the brace's hold no longer bound a kind.

## Consequences

- Old replays of a match with bonuses are refused: the rules really change (the plan, the
  places, what a stack gives), so the data hash changes with them. Unlike ADR 0056 point 4
  nothing is kept for them. Replays of matches without bonuses are unaffected.
- The Unity goldens hold: their bonus scenes build their rules by hand
  (`common::matches::bonus_rules_of`), whose new knobs default to the reference's behaviour —
  spots only, nothing loose, dropped, spilled or afloat.
- `data_numbers` (the hash of every data file's numbers) moved for the bonus rules, the five
  kinds and the three tiers; their lines were taken again.
- Bots' worth tables (`data/bots/*.json`) are unchanged: their worth already adds up per bonus
  held, which is now what a stack does.
- **Risk for a later change (slice B):** a tall stack of High jumps throws a body faster than
  the rules' fastest speed, so it could pass through a ceiling or a deck within a tick. Sub-steps
  for fast bodies are left to that change; nothing here bounds it.
- Tested in `game/sim/tests/seat_rules.rs` (stacked whole, clamped), `bonus_rules.rs` (checked
  for any count, the new data), `bonus_plan.rs` (no ceiling) and `bonus_loose.rs` (deck places).
