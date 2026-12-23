# 0154 — Her lamps lit by the way to their rooms

Status: accepted (2026-12-15); revised by 0412 (a lamp seen only down a stair's own hole)

Summary: Her lamps lit by the way to their rooms: a room is seen from the eye's by the way through her openings that let light through, out to 40 m (`RoomDaylight::seen`); unseen, a lamp or a room giving back is ranked three times as far among the 96 and the 24 (`ship_lamps::UNSEEN`), its reach unchanged; a hall 10 m down a passage among cabins no longer black by night; each room eased to seen in 1.5 s and from it in 3 s, so no lamp blinks as the eye walks

Changes: revises 0073 (the nearest lamps by the way, not the straight line)

## Context

Her 96 lamps nearest the eye are lit (ADR 0073), each fading in over the last quarter of the
way to the 97th. Nearest meant along her deck to the lamp, with the height between the eye
and the lamp's room counted four times, and what is behind the eye up to three.

On the Titanic's E deck that is not far. From a passage among her cabins 360 lamps hang
within 16 m, and the 96 nearest are mostly in the cabins round the eye and on the decks over
and under it. The cut fell at 8.5 m. In the owner's match of 2026-12-15, played back by night,
a stair hall 10 m down the passage stood black with its globes glowing (02:05), and the hall
round her forward hatch likewise (02:11). By day the rooms' daylight hid it.

## Decision

1. **A room is seen by the way to it** (`RoomDaylight::seen`): from the eye's room through
   her openings that let light through, as the rooms the day lights are chosen (ADR 0152),
   out to 40 m of way, her lamps' reach. Each room of her layout gets 0 to 1: the least let
   through on the way (a watertight door half shut, a half), fading over the last quarter of
   the 40 m. With the eye in no room, nothing is said and every room counts as seen.
2. **Unseen, a lamp or a room is ranked three times as far** (`ship_lamps::UNSEEN`, by
   `ShipLamps::see` before `shade`), less as it is more seen. Its light reaches as far as it
   did: only its place among the 96 lamps and the 24 rooms giving back changes.
3. The search is one for the lamps and the rooms' daylight alike (`RoomDaylight::ways`), by
   a heap: 20 µs a frame on the Titanic.
4. **A room comes to be seen over time** (added the same day, after the first version was
   merged). Which rooms are seen changes all at once: at a step onto a stair, into a stair
   well's box or between two decks. Along the owner's walk from 01:50 to 02:40 the first
   version moved a lamp by more than a quarter of its light on 36 ticks of 1500, up to 90
   lamps on one tick, most of them whole. So `ShipLamps` eases each room towards what `see`
   tells it, by the frame's seconds: up in 1.5 s (`SEEN_RISE`), down in 3 s (`SEEN_FALL`), so
   a room seen on and off stays seen. When the eye jumps (`JUMP_METRES`, a cut, the first
   frame) it takes what it is told at once. And a lamp fades short of the cut over its own
   metres, as a seen one does: ranked three times as far, it faded three times as fast as
   the eye moved.

## Consequences

- At 02:05 and 02:11 the halls are lit. From the passage, 79 of the 96 lamps lit are on the
  eye's deck (36 before), the furthest 15.7 m off (10.8 m).
- Her cabins' wooden doors stand open (ADR 0149), so a cabin off a passage is seen: what
  goes unseen is mostly the decks over and under the eye, and rooms with no way in.
- A room reached only by a way the search does not know (a stair with no opening in her
  data) counts as unseen. With lamps to spare it is lit as before; where more than 96 are in
  reach it is lit after those seen.
- Along that walk no lamp moves by more than half its light in a tick; 4 ticks move one by
  over a quarter (0.27 at most), on her stairs taken at a run, where the ranking before this
  ADR moved one by 0.18. A hall newly seen is fully lit a second or so after the eye comes
  to its passage.
- One looks shot changes: a room past a doorway of the Titanic's engine room is lit a little
  more.
