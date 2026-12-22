# 0269 — The eye eases over a step

Status: accepted (2026-12-20)

Summary: The eye eases over a step: a step (a rise in a tick on no ramp, `step_rise`) is taken by the feet at once and by the eye over 0.15 s (`StepEase`), within its room; a step no longer ducks it (the look ahead takes a rise only on a ramp); a playtest's state holds `camera`

## Context

A body walks up anything no higher than `step_height` (0.35 m): the sim stands it on the new
floor within the tick. The eye was drawn at its height over the feet, so it went with them:
0.3 m in a thirtieth of a second, 9 m/s. Her weather doors have sills 0.3 m high and 0.2 m
through (the barque's, the ferry's, the freighter's, the trawler's): through one, the eye was
thrown up and, two or three ticks later, down again. Her bots step so once in every 5.5 to
7.8 s they walk on those four ships; a player through a door, every time.

And each step ducked the eye besides. The eye stoops ahead of what is low over its way (ADR
0079), its way being how its feet moved since the tick before: a step read as a climb at 9 m/s,
the way ahead was looked for 0.3 m and more over the floor, and the door's own lintel was found
there. For that one tick the eye wanted to stand 0.23 m lower.

A ramp is not a step: on her stairs the feet rise as they walk, and the eye rightly with them.

## Decision

- **A step is told from a ramp by the floor**: `SeatSeen::sloped`, the seat stands on a ramp.
  `view::step_rise` is the metres a seat's feet rose in the tick, in its frame, while it walked
  (grounded both ticks, on no ramp either tick, the same piece and frame, no more than a step
  and its slack): nought otherwise.
- **The eye rides the step** (`view::StepEase`): it keeps its place as the feet take the
  step, and eases after them with a time constant of 0.15 s (`STEP_TIME`). It is taken evenly
  over the frames that draw the tick, so the same at any frame rate. It is moved along the
  body's upright (`view::raised`), as the step moved the feet.
- **Within its room**: over where it would stand only where nothing is low over it
  (`eye_room` at its full height), under it only down to a step over its feet. Another seat's
  eyes, a tick not the next, a fall, a climb, a swim: a cut, no ease.
- **A step is no way up.** The eye's look ahead takes its going's rise only on a ramp
  (`EyeHeights::of`): off one, it looks ahead along the floor.
- A playtest's state record holds `camera`, where its frame was drawn from, in world metres.

## Consequences

- Over a sill the eye rises 0.11 to 0.14 m and settles, at no more than 1.8 m/s where it went
  0.3 m up and down at 9 m/s; it no longer ducks there. Onto a hatch cover it is up in a third
  of a second.
- Stepping down, the eye is for a moment higher over its feet than it stands: only under open
  room, so never into a lintel.
- Only what is drawn changes: the sim, the bots, replays and the soak are untouched. The looks'
  shots are still (no seat is walking in them).
- Left then, done since (ADR 0277): the people drawn. A body seen from outside still took
  the step in a tick, its feet on the sim's floor.
