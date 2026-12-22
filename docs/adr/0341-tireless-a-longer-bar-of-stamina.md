# 0341 — Tireless: a longer bar of stamina, full again as soon

Status: accepted (2026-12-22)

Summary: Tireless, a twelfth kind of bonus: a copy holds half as much stamina again (`stamina_mult` 1.5, `SeatRules::stamina`) and regains it as much faster, so a longer bar is full as soon; the bar keeps its share as one is taken or lost; the HUD and the seat's breath read the share of its own bar; a water flask of its own, bots want it at 0.5; the field optional, hashed only off 1

Changes: extends 0076, 0109, 0111

## Context

The owner asked for an item that gives more stamina. Stamina is what jumping (10), bracing (20 a
second), charging (25), scrambling (8 a second) and hanging (6 a second) spend, out of 100; no
bonus touched it. A seat that runs dry is exhausted, and may not brace, charge or jump until its
bar is full again.

## Decision

1. **A twelfth kind, Tireless**, a power as ADR 0109's are: nothing to press, every copy adding
   the whole of what one gives (ADR 0104), as likely to come as the others. Its `stamina_mult`
   (1 or more) is 1.5: one copy holds 150, two 200, three 250.
2. **It is full again as soon.** The multiple moves `stamina_regen` with `stamina_max`. With the
   bar alone longer, an exhausted seat would wait 6 s for its brace in place of 4: a bonus that
   makes something worse. What each act costs is unchanged.
3. **The bar keeps its share** as a copy is taken, knocked loose or lost (`MatchSim::rerule`): half
   a bar stays half a bar. Taking one at full gives its 50 at once, and dropping one and taking it
   again gains nothing.
4. **What is shown and heard of stamina is the share of the seat's own bar**
   (`SeatRules::stamina_share`): the HUD's gauge, and the seat's own breath. A figure still breathes
   hard at 25 left, whatever it holds.
5. **The bots want it at 0.5**, as they want Slide tackle. They need no rule of their own:
   they brace, charge and jump until they are exhausted, which now comes later.
6. **It has a model, a picture and a colour of its own**: a round water flask in a serge cover
   (`bonus_flask`), its strap and rings in a yellow green. A plainer lime was tried first: round a
   chest in sunlight it read as Sure footing's green.
7. **The field is optional in a bonus's file, and in the data hash only where it is not 1**, as the
   burst's fields are (ADR 0311): the eleven other files, and the reference's, stay as they were.

## Consequences

- With the eleven kinds' data under this code the quick soak's 20 digests are main's: a seat without
  it plays bit for bit as before, and every reference golden passes unchanged.
- With the twelfth kind every match draws other bonuses: the data hash moves (no replay recorded
  before plays), and the survival hashes, our own goldens and the quick soak's digests are retaken.
- The bots play as they did: over 384 matches of the tug and the trawler, on this data and on main's,
  11 and 10 of them stuck, shoves landed +0.2%, bonuses taken -2.2%, seats out equal, none of it
  past the noise. Four looks past 8 s change, for the seats in them stand elsewhere.
- `rules/bonuses.json` and `bots/*.json` are no longer the reference's (`reference_data.rs`).
- Tested in `game/sim/tests/powers.rs` (`tireless`).
