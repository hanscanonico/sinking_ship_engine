# 0646 — A floor is not the top of the room under it

Status: accepted (2027-01-01)

Summary: a layer of the wet map ends 3 cm under the floor over it (`SHORT_OF_TOP` in `wet_map.rs`): every floor of every ship lies exactly at the top of the room below, so which of the two rooms it was wet by was told by the rounding of her matrix, anew each frame, and a dry floor over a room flooded to its ceiling blinked wet, a mirror from wall to wall for one frame

Changes: revises 0159 (where a layer of the wet map ends)

## Context

- The owner saw "blinking and visual glitch" about 7 minutes into a match on the Titanic. Filmed from their replay, with
  the eye standing still in E deck's passage, up to 4.5% of the picture jumped and came back, for a frame or a few,
  several times a second: the planks went glossy and mirrored the lamps.
- The water's face, the depth and the normals were the same in those frames; the roughness was not. So it was the wet map.
- The passage had no wet of its own. The boiler room under it was flooded to its ceiling, its mark 5 mm under the floor.
- `soaked_at` leaves a layer out where `p.y >= top`, and the floor's `p.y` is `top`, give or take half a micron: -5.9375005
  for -5.9375. She settles a little every frame, so the rounding falls otherwise every frame.
- Counted in the data: 1,262 pairs of a floor and the room under it on the Titanic, 29 to 101 on each of the other six
  ships with rooms, all but a handful at a difference of exactly 0.

## Decision

A layer ends 3 cm short of its room's top as it is told to the shader. Those 3 cm are within the thickness of the deck,
where nothing of the room under it is seen.

## Consequences

- With the eye still, from 6:45 to 7:15 of the owner's replay, 80 of 312 frames had over 1% of the picture jumping and
  coming back; now none has, nor any of 459 from 6:10 to 6:45 and 7:15 to 7:50.
- A test holds a floor at the top of a layer through 4,000 poses of her, by the sums the shader does; without the 3 cm it
  fails at the first.
- `tools/flicker.py` films each frame drawn 17 times. It found this blink, but listed it among the eye's own and edges
  shimmering: a stretch where the eye stands still is where to look first.
