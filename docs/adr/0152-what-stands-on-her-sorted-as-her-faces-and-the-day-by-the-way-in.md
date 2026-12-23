# 0152 — What stands on her is sorted as her faces are, and the day reaches a room by the way in

Status: accepted (2026-12-15); revised by 0153; extended by 0412 (a stair lit from its foot and its head)

Summary: What stands on her is sorted as her faces are, and the day reaches a room by the way in: figures, arms, rings and bonuses lit as `ship_drawing::indoors` sorts the faces round them (`cover::Indoors`), so not black on a roofed promenade; an alcove no room holds, off a deck, is the open air; rooms meeting with no wall between open onto each other (`room_daylight::seams`); the rooms lit are the nearest by the way through her openings, a deck counting 6 m, not in a straight line; 64 rooms and 256 openings (32, 128)

Changes: revises 0004 (what stands in a cell under her eaves is in the open air), 0045 (seams; the rooms chosen by the way to them; 64 rooms)

## Context

Three faults showed by day in the owner's Titanic match of 2026-12-15 (a replay sampled every
2 s, then opened paused at each moment).

- **Arms and figures black on her roofed promenade** (00:37, A deck). Her faces are sorted
  indoors or out by `ship_drawing::indoors`, which takes a cell's strip under its eaves and a
  promenade open to the sea for the open air (`eaves`). Figures, arms, scuffs, life rings,
  bonuses and loose leaves asked `cover::covered` instead: in any cell but an open well. On
  the promenade the deck was lit by the sky and what stood on it by her lamps alone.
- **A black alcove where the boat deck's stairs land** (00:35). The alcove is in her A deck's
  house line, in no room, with no wall before it. The promenade rule wants the way out to
  leave every roof over her side. There the boat deck is cut for the stairs, so the way comes
  out under the sky over a deck, and the rule took the alcove and the strip of deck before it
  for indoors, unlit.
- **Half her reception room a night's blue** (01:01, 01:25). The day lights the rooms nearest
  the eye (ADR 0045), 32 of them, nearest in a straight line. A Titanic has 2,304 room
  rectangles and 450 to 740 lie within 30 m of an eye indoors. From the reception room 28 of
  the 32 were rooms on the decks over and under it, none of them seen, and the room's own
  port rectangle was left out. Light also crossed only doorways, a gap between two walls in a
  line. The reception room is three rectangles with no wall between: its middle one had no
  opening at all.

## Decision

1. **What stands on her is lit as her faces there are sorted** (`drawing::cover::Indoors`). It
   is covered and `ship_drawing::indoors` holds it. Each answer is kept by the 0.125 m cube
   it falls in, as a promenade's costs 34 µs and a crowd asks every frame. It is made off the
   frame, once with the people's surfaces and once in the sinking plan, and asked once in
   each cell there, as the first answer costs 15 ms. Till it is made a figure is sorted by her
   cells alone, as before.
2. **An alcove off a deck is the open air.** `Eaves::promenade` says where the way out from
   under her roofs comes out: over her side, over a deck, or nowhere. Over a deck counts only
   where no room holds the way to the cell's side (`roomless`), so a room's doorway onto a
   deck stays indoors.
3. **Two rooms that meet with no wall between open onto each other** (`room_daylight::seams`).
   Rectangles within 0.25 m of each other, floors within 0.3 m, sharing 1 m of height: each
   stretch of the seam 0.6 m long or more that no blocker stands on (one reaching from under
   1 m to over 1.5 m above the floor) is an opening both ways, floor to the lower deckhead. A
   doorway already found between the pair is kept as it was.
4. **The rooms lit are the nearest by the way through her openings** (`RoomDaylight::nearest`).
   From the rooms holding the eye (those within 3 m where none does), the shortest way from
   opening to opening, through those letting light now; a way through a deck counts 6 m
   longer, as little is seen down a stairwell. What is left of the table goes to the nearest
   in a straight line, as before.
5. **64 rooms and 256 openings** (`MAX_ROOMS`, `MAX_APERTURES`, `room_daylight::MOST`), from
   32 and 128.

## Consequences

- At 00:37 the arms are lit as the deck is; the alcoves and the strip before them are lit by
  the sky, as is a black box of a nook on her boat deck. 1,869 of 1.39 million points
  sampled in the Titanic's cells change sorting, all to the open air; 18 on the freighter;
  none on the other five ships.
- From the reception room 17 of the 64 rooms lit are on the eye's deck (4 of 32 before): all
  three of its rectangles and the dining saloon aft. The Titanic gains 1,618 seam openings
  beside her 3,311 through doorways; the steamer 12, the trawler 2.
- The lit pass walks 64 boxes a pixel indoors. Frame time at three indoor moments of the
  replay, RTX 5070 Laptop, 1600×900: 10.5 → 10.6 ms, 15.0 → 15.5 ms, 13.0 → 13.3 ms.
  Choosing the rooms takes 60 to 120 µs a frame. Up to 231 openings were shown at six places
  tried.
- Each pixel still takes its light from one room's box, so where two rectangles of a room
  meet, a lamp-lit middle and a daylit side still show a line on the deckhead. It is fainter
  now that the middle takes the sides' light through the seam.
- Six looks shots change, all the Titanic's: her aft A deck's strip no longer black from
  outside (menu, crowd, sinking, night), the deck past the smoking room's door, and slivers
  past her engine room. Her door fittings' fingerprint changes: the alcoves' are out of doors.
