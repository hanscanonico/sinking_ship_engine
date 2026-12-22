# 0072 — A room's light kept to its own deck

Status: accepted (2026-12-10); revised by 0260 (a box that holds the point first)

Summary: A room's light kept to its own deck: a point in the room whose floor it stands over, a box stopped at the deck over it

Changes: revises 0045 (a face's room, its box's top)

## Context

ADR 0045 lights a face inside her from the room it is in: each room of her layout a box
(`eye_reflection::box_of`), and a face in the box it lies deepest in. That box runs from the
room's floor to its structure cell's top, and her cells are watertight compartments, often
decks tall: an F-deck passage's box on the Titanic reaches 3.7 m over E deck's floor, a
double bottom's up through the tank top, an engine room's through the orlop. In 595 pairs of
her rooms, the lower's box reaches more than half a metre into the room over it.

A floor over such boxes was lit in their plans' shapes. The owner saw it in a match: across
a panelled room's floor a white strip (a narrow passage under it, its lamps' light over its
small box) and paler patches either side (the cabins under it), dark where their walls are.
The looks' Titanic engine room had dark rectangles across its floor the same way, and the
doorways of rooms over a tall box, 280 of them, let the day into the room under them.

## Decision

1. **A point is in the room whose floor it stands over, a deck higher first**
   (`rooms.wgsl`'s `room_before`, `rooms.rs`'s `room_of` for a lamp's room): of the boxes
   holding it, one whose floor is under it before one whose floor is over it, then one whose
   floor is more than `FLOOR_OVER` (1 m) higher before the lower, else the deepest as before.
   A doorway's side takes its room the same way (`room_daylight`, `FLOOR_OVER` repeated).
   A tie goes to the room given first unless another is deeper by a millimetre (`DEPTH_TIE`,
   `ROOM_TIE`): a lamp as deep in two boxes went to one or the other by a frame's float noise,
   and a room's walls blinked between two brightnesses frame to frame.
2. **A box stops at the deck over it** where nothing is open over any of it
   (`room_daylight::deck_over`): the room's plan looked at every 0.4 m, at each point the
   lowest platform over it at least half a metre over the floor, and the box topped at the
   highest of those undersides; not topped where any point is open to the sky. A slot open
   into a casing keeps the box up to the casing's deck.

Each alone leaves a hole: boxes kept tall still light a deck over them where no room's box
is (a space of hers that is no room, a wall's gap); boxes topped at the lowest deck over any
part of them cut a room open up into a casing and lit the slot as the open air.

## Consequences

- The looks' Titanic engine room (its floor even), steamer engine room (no dark band on its
  wall), trawler hold and barque deck moved, accepted with this.
- Three doorways (their side in a wall's gap over a tall box) still let the day into the room
  under them: `room_daylight` tests hold the count to three.
- The room probe's box (`eye_reflection`, unused by the game) is left as it was.
