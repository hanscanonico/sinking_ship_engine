# 0451 — A band of tile runs the whole of its wall, and no railing pins a body to one

Status: accepted (2026-12-24)

Summary: The Titanic's last odd rooms, found on a walk through sixty of them: a band of tile (dado, frieze, skirting, course) runs behind whatever stands at its wall, up to under the windows' frames and onto the faces of casings (`RoomWalls::cased`), its bays of few widths and lapped so they are drawn in few calls; a seam's blend ends at the seam across the room, so no line crosses the galley's deckhead; two cabins on D deck are parted where bulkhead O steps her floor; and no railing indoors stands 0.40 to 0.45 m from a wall, where a body thrown over it was held with its eye in the wall

Changes: revises 0153 (how far a seam's blend reaches), extends 0412 (two cabins parted, railings by a wall)

## Context

With her outside, linings, halls and boat deck done (ADR 0385, 0402, 0428, 0434) sixty of her rooms were looked at one
by one, from a player's eye.

- In the Turkish bath, the swimming bath and the galley the coloured tiles stopped in the middle of a wall. A bay of
  them was left out wherever anything stood before it, if only a casing's corner 7 cm into the room, and the sides
  that are a boiler's casing had none: too thick to be one of a room's walls. 253 m were laid where 365 m belong.
- A hard line, stepped like stairs, crossed the galley's deckhead. A seam blends its two rooms' light over 1 to 3 m,
  and where a room is narrower than that, the blend was cut off at its other side.
- Two second-class cabins had a step of 25 cm across them, between the bunk and the washstand: a floor steps where a
  bulkhead's top stands over it, and these lay over bulkhead O.
- In a match a body was thrown over the crew stair's railing and stood in the strip behind it, 0.41 m to the wall, its
  eye in the wall: a railing has the last word over a wall (ADR 0415).

## Decision

- **A band is broken by panes alone**, and ends 5 cm past the glass, under the frame. It is thinner than whatever else
  stands at a wall, and goes behind it. It is laid on `RoomWalls::of` and on `RoomWalls::cased`: the faces along a
  room's sides of solids too thick to be walls.
- **A galley's blue skirting and the course at 1.21 m are two parts** (`tile_skirting`, `tile_course`). In one, a small
  ship's low windows broke both, and left dashes of blue between them.
- **Its bays are of few widths.** Every width is a mesh and a draw call of its own, and she had 18 left of 2,000. A
  bay's width goes up in steps (5 cm; the plain course's is always 1.2 m), and each laps the next, every other one half
  a millimetre proud.
- **A seam's blend ends at the seam across the room** (`end_at_facing_seams`), on every ship.
- **A cabin is parted where her floor steps.** The walls beside bulkhead O stand on its line, and what lay aft of it in
  the two cabins belongs to the ones there: two rooms and their bonus spots fewer (2,301 and 1,600). Where the step
  crosses a hall it stays: her second-class dining saloon's is bulkhead N's top, which holds the water.
- **No railing indoors stands 0.40 to 0.45 m from a wall as high as the eye**, on any ship (`shut_off_floor`). Six of
  hers are gone, all on a stair well's side that nobody could walk to: narrower, a strip holds nobody; wider, the eye is
  clear of the wall. A wall that near lines a stair's hole as a railing does (`hole_rails`). Outdoors a deck's edge keeps
  its railing.

## Consequences

- She is drawn in 1,977 instanced batches, 5 fewer than before, with more tiles.
- Five other ships' galleys gain the tiles they lacked (the barque's had none), and their drawn snapshots change; the
  walk graph changes on the Titanic alone. Older replays aboard her play out otherwise.
- The room check finds nothing in her 2,301 rooms; her contacts stay at 226.
- Not seen by the owner.
