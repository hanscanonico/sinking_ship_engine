# 0533 — Near water tells its room's low walls from its deckhead

Status: accepted (2026-12-25)

Summary: The room's light that water near the eye mirrors goes by where the look meets the room's box (`lining_met` in `rooms.wgsl`, `LINING`): 0.45 of its mean low on a wall, 1.1 high on it, 1.5 overhead; of one tone all round, it lay on the crests as flat ribbons; 26 of 32 blind

Changes: extends 0530 (what near crests mirror) and 0045 (a room's bounce, for a face that mirrors)

## Context

With the frame's mirror gone from near crests (ADR 0530), they took the room's own light, and reviewers named matt
ribbons of one tone that do not brighten toward a lamp. That light is the mean of the room's lining, and leans by
less than a third from floor to deckhead, so a crest had nothing to show but its outline.

Shading it by the look's rise alone was built twice first, and neither was put to a review:

| Rise over which it lightens | Seen |
|---|---|
| Slow (0.6) | no ribbons, and no crests: haze |
| Fast (0.28) | thin dark lines along the crests again |

## Decision

- A look is followed to the box of its room. Across a corridor it meets the low wall at once; along it, it climbs to
  the high wall and the deckhead. So a crest changes tone as it turns.
- Only water asks for it (`lining_told`), within 4 m of the eye and by degrees to 8. All else is lit as before.
- Her lamps are not looked up in it: overhead stands for them.

## Consequences

- 26 of 32 blind (12 and 14), 16 of 22 in the views not opened while it was made; realism 5.8 of 10 to main's 5.3.
  A narrower win than ADR 0520 to 0530 had. The tug's one pair was split.
- The streaks are fainter, not gone: both reviewers still name them first, in both versions.
- The freighter's hold is as it was. The tug's still water is a little darker near a doorway.
- The water's pass took 5.9 ms on the GPU, for 5.8 to 6.9 of the five builds before it: no cost to be seen.
