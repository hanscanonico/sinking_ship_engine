# 0350 — The water in her machinery spaces is fouled, and a wader's legs push it harder

Status: accepted (2026-12-22); revised by 0353 (its colour), revised by 0378 (its clear rooms, while their water is beaten); revises 0223 in those rooms, extends 0312

Summary: The water in her machinery spaces is fouled, and a wader's legs push it harder: brown with oil and rust in cells of kind `Machinery` (`inner_water::fouled`), in the running water, the sheets and round an eye under it, thinner there so a man is still seen; all other rooms stay clear, as a swimmer was lost in a fouled corridor; legs 16 cm wide pushing 1.6 times as hard; 27 of 32 blind

Changes: revises 0223, extends 0312

## Context

All four reviewers of ADR 0347 named the tug's engine room as too clear for a flooding one: the floor
plates show through half a metre of water, so it reads as wet steel. A wave shows only where it
catches a lamp, as the rest is clear water over a dark floor. They named, too, a wading man who
leaves no wake.

ADR 0223 halved the scatter of her water inside, as its murk lay as a pale veil over the drowned.

## Decision

1. **Water in a cell of kind `Machinery` is fouled** (`inner_water::fouled`) with its bilge's oil and
   rust: brown, and a floor under 50 cm of it is lost (`FOULED_ABSORB`, `FOULED_SCATTER`). It is so
   wherever it is drawn: running over the decks, as a sheet further off (`FOULED_PAINT`), and round an
   eye under it. An air pocket keeps its own look.
2. **An eye under it sees through it at 0.4 of that** (`FOUL_THICK`): at 0.55 a man 3 m off was
   too faint to fight.
3. **All her other rooms stay clear.** In a corridor it read as flood water too, but the swimmer in
   it was all but lost, and this is a brawl.
4. **A wader's legs are 16 cm wide in the water, not 10, and push it 1.6 times as hard** (`LEG_WIDE`,
   `LEG_PUSH`).

Held to main by a blind review as ADR 0253 asks, in the tug, sixteen pairs to each of two reviewers:
**27 of 32** (13 and 14), the bar being 24. Realism of ten, new and main: 5.6 and 4.7.

| Scene | Chosen over main |
|---|---|
| a man wading | 10 of 10 |
| by a wader's eyes, flooding | 7 of 8 |
| by a wader's eyes, later | 7 of 8 |
| the door to the mess | 3 of 6 |

The two changes were judged together: which of them won is not known, but nearly every reason given
was the brown water. The sheets and the eye under water came after the review, and were
looked at in the Titanic's boiler room 6 beside main, not judged.

## Consequences

- One flood mesh and one sheet mesh more per piece, empty where she has no water in such a room. No
  frame was timed.
- One look of 19 changes and is accepted: `freighter-flooding`, water rising over her engine room's plates.
- At the door the brown water ends where the clear begins, along the door's line; the pour hides it
  while it runs. Real water would mix.
- Named by both reviewers in the brown water, and next: it mirrors too little at a low angle (real silty
  water shows the wall and the stairs in it), and its line at the far wall is soft.
- Named in both versions still: foam as a flat white print; the wader's wake, better and still short of
  a bulge before each leg and waves to the walls.
