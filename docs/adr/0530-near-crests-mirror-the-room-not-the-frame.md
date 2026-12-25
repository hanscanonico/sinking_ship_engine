# 0530 — Near crests mirror the room, not the frame

Status: accepted (2026-12-25); extended by 0533 (its tone by where the look meets the room)

Summary: Within 4 m of the eye, and by degrees to 8, beaten and rushing water no longer takes the frame's mirror at any look (`AIRY_NEAR` in `clear.wgsl`), only its room's: each crest had met the panelling in one thin strip, brown cords and yellow-rimmed flecks drawn on the water; 31 of 32 blind

Changes: extends 0435 (where its mirror of the frame fades: that was looked down on alone)

## Context

Reviewers of the last three changes named thin brown streaks along the crests, "hair" or "wood grain". In one film the
frame's mirror, both mirrors, and what is seen through the water were each switched off for a quarter of a second in turn:

| Off | Seen |
|---|---|
| The frame's mirror | no brown streaks; a pale sheen from the room's own mirror in their place |
| Both mirrors | no streaks and no sheen: dead water |
| What is seen through it | the streaks stay; the orange strip at a door's sill goes |

ADR 0435 had faded the frame's mirror where torn water is looked down on, for the same reason: a ray meets a thing off
one ripple and misses it off the next. A crest's steep side is seen at a low look, and kept it.

## Decision

- Near the eye the frame's mirror goes at every look, by how much air the water holds or how fast it runs.
- From 8 m on nothing is changed: there a corridor's lamps and doors lie in the water, and should.

## Consequences

- 31 of 32 blind (15 and 16), 20 of 20 in five views not looked at while it was made; realism 6.0 of 10 to main's 5.0.
- The freighter's hold and the tug look nearly as they did.
- The water's pass took 6.6 ms on the GPU, for 5.8 to 6.9 of the four builds before it: no cost to be seen.
- Named in the new water alone: the sheen lies in matt ribbons of one tone, which do not brighten toward a lamp, and on
  one slope in many parallel dashes, "like fur".
- The orange strip at a door is her brass sill, seen through the water. It is left.
