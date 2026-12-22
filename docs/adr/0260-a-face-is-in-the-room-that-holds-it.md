# 0260 — A face is in the room that holds it

Status: accepted (2026-12-19)

Summary: A face is in the room that holds it: among her rooms' boxes one that holds a point comes before one that only reaches it by its 0.3 m margin, whatever their decks (the squash court's upper walls took the light of F deck's passages beyond them, lilac by day); and a court's line lies on the wall as it stands at the line's height, runs its whole side and takes a trunk's face for a wall (its lines lay inside its walls, its back had none)

Changes: revises 0072 (the higher deck first among every box reaching the point)

## Context

The Titanic's squash court is two decks high: its floor on G deck, its deckhead E deck's.
Walked by day it did not read as a court. Its walls changed colour 2.4 m up, cream below and
lilac above, on three sides out of four; and of its 34 lines only the last piece of one
showed.

**The light.** A face inside her is lit as the room whose box holds it (ADR 0045), looked up
0.1 m off the face, each box reaching 0.3 m past its sides so a wall's own face is found.
Among the boxes that hold a point, one whose floor is a deck higher comes first (ADR 0072):
a lower room's box may reach up through the deck into the room above. The court's box runs
its whole height; F deck's passages lie beyond its upper walls. A point on those walls is in
the court's box and within the passages' margin, and the passages' floor is the higher: the
upper walls took the passages' light, at half weight, the rest the sky that leaks into no
room. Hence lilac by day and nothing wrong at night. The back wall, a trunk with no room
beyond, stayed cream.

**The lines.** A wall run's face is taken at the thinnest piece along it (`RoomWalls::of`,
after the Godot game). The court's front wall is 0.2 m thick, but the end of a side wall,
0.14 m across, lies in its line: the face was taken 3 cm inside the wall. Its side walls are
0.06 m thick to F deck and 0.2 m above, 7 cm proud: the side lines, all above, lay inside
them. And its back, a trunk's face and no wall, had no run and so no line.

## Decision

1. **A box that holds a point comes before one that only reaches it by its margin**
   (`rooms.wgsl`'s `room_before`, `rooms.rs`'s `before`, for a face and for a lamp's room).
   A point up to 5 cm past a box's face still counts as held (`IN_BY`, `ROOM_IN_BY`), so a
   lamp on the wall between two rooms of one deck goes the same way every frame, as ADR
   0072 has it. Then as before: a floor stood on, the higher deck, the deeper.
2. **A court's line lies on the wall as it stands at the line's height**
   (`WallDresser::stands_out`): the solid in the wall's line at that height, its face no
   more than a wall's thickness into the room; no piece where none stands. Each line runs
   its whole side, over a doorway on the wall of the deck above, and a side with no wall of
   its own, a trunk's face, takes its line too.

Only the higher-deck rule changes its answers: a point in a lower-floored box and within
0.3 m of a higher-floored one it is not in. That is a tall room's wall beside a room a deck
up, which is the fault; or a space of hers that is no room, beside a room over a tall box,
now lit as the room below and no longer as the room beside it at part weight.

## Consequences

- The court's walls are one colour by day, and its front wall shows its tin, service line
  and out line, its sides their falling lines, its back its line: 40 pieces for 34.
- A lamp hung in a tall room within 0.3 m of a higher room's box now lights the tall room.
- The looks: 18 of 19 the same. `steamer-deck` moved, accepted with this: her stokehold's box
  is the tall one, the engine room and its galleries a deck up round its well, and a rail on
  a gallery's edge and a beam over the well, in the stokehold's box and past the galleries',
  are lit as the stokehold, dimmer and warmer, where they took the galleries' light. Two
  other forms were tried and dropped (a margin denied only to a face looking away from its
  box, or kept only for one looking back into it): the first left strips at the court's
  corners, the second moved that rail the same way and is a rule the lamps cannot share.
- A wall run's face is still its thinnest piece's for every other family that dresses
  walls: a part hung on a wall thicker than a neighbour's end in its line sits up to that
  much inside it. Only the court's lines, flat on the wall, were lost to it.
