# 0105 — Loose bonuses: knocked loose, dropped going out, spilled by her sinking, afloat

Status: accepted (2026-12-11); revised by 0113, 0116, 0139

Summary: Loose bonuses: a bonus lies at a spot or loose on a piece of her, on a deck or afloat (`BonusState` id, piece, pos, afloat); a landed shove knocks one out of the shoved seat's hands, a seat going out drops all, her funnels, parting, pouring and openings giving way and her cargo lifted spill some, a few come afloat alongside her late; afloat they drift and are lost far off; swimmers take them; bots go for them, swimming bots for those afloat

## Context

A bonus lay at a bonus spot until a seat took it or the water reached it, and a seat kept every
bonus it took until it went out, when they went with it. Nothing changed hands in a fight, and
nothing was left lying about her decks or the sea once she began to go. The owner asked for
bonuses to come loose (Q8, Q9): knocked out of a seat's hands, dropped by a seat going out,
spilled by what happens to her, and some afloat beside her late in a match, for swimmers too.

## Decision

1. **Where a bonus lies.** `BonusState` gains `id` (a match-wide counter, `MatchState::bonus_ids`),
   `piece`, `pos` (in her space on that piece, as a seat's position) and `afloat`. One at a
   room's spot keeps its `spot`; a loose one has `spot` -1 and lies at `pos` on `piece`, on a deck
   or afloat. `BonusState::point` and `point_of` give where any one lies.
2. **Knocked loose.** A landed shove knocks `knocked_loose` (1) of the shoved seat's bonuses out
   of its hands, drawn from a stream of its own per shove (`"bonus loose {tick} {seat}"`), and
   throws it `knock_flight` (1.5 m) along the shove, down to the floor under it
   (`BonusKnockedLoose`, its credit the shover).
3. **Dropped going out.** A seat going out drops every bonus it holds (`drop_on_out`) where it
   stands (`BonusDropped`, one each), afloat if it went out in the sea.
4. **Spilled by her sinking.** The plan draws spills from her schedule's timeline: a funnel
   falling (`spill_funnel`), her hull parting (`spill_parted`, at the cut), the water pouring in
   (`spill_pour`) and an opening giving way (`spill_gave_way`, at the opening), each with its
   chance and at most `spill_most` bonuses spread over `spill_spread` metres; and a crate or other
   cargo going afloat (`spill_cargo`, per prop). A spilled bonus comes as `BonusCame` with spot -1.
   It falls from `spill_lift` (1.5 m) over the event's point (a parting's from `parted_from`,
   100 m over her keel; a funnel's between `spill_along_near` and `spill_along_far`, 0.3 and 1,
   of its length), landing on the floor found `fall_lift` (0.5 m) over where it falls from.
5. **Afloat.** A loose bonus on her open deck that the sea takes goes afloat; it drifts with her
   currents inside her and `sea_drift` away from her outside, is set down again where the water
   leaves it aground (`aground_depth`, 0.05 m), and is lost beyond `adrift_at` (30 m) off her footprint or under a ceiling.
   Past `sea_from` (0.4) of her sinking, a planned bonus comes afloat `sea_off` (3 m) alongside
   her while fewer than `sea_least` (2) are afloat.
6. **Taken by swimmers too.** A seat takes a bonus on its piece that it reaches on its feet,
   or one afloat that it reaches swimming (not while it climbs out).
7. **Bots** go for loose bonuses as for spotted ones, by id, and a swimming bot swims for one
   afloat within `bonus_swim_m` (6/10/14 m by tier) before it climbs out. Their aggression is
   unchanged (Q21): no bot shoves to knock a bonus loose.

## Consequences

- Two events, `BonusKnockedLoose` (47) and `BonusDropped` (48); the transcript says them, and a
  bonus come, taken or lost says "loose" for spot -1. The feed says each (six new texts in the
  port's own catalogues).
- The snapshot's bonus rows carry `id`, `piece`, `pos` and `afloat`, and the match's `bonus_ids`:
  `MatchSim::SNAPSHOT_VERSION` 13. A replay of a match with bonuses from before is refused (its
  data hash differs, ADR 0104).
- The client draws a loose bonus on its own piece (`BonusPlace::piece`, read in
  `game/client/src/sinking/scene.rs`'s `place_bonuses`); `game/drawing/src/loose_view.rs`
  reads where each lies. Its hum keys a loose one by its id past the spots
  (`sound::readings::aboard`).
- The rule knobs default to off, so a test building bonus rules by hand plays the reference's
  rules; the shipped data turns them on.
- Tested in `game/sim/tests/bonus_loose.rs`.
