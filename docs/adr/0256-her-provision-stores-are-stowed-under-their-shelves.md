# 0256 — Her provision stores are stowed under their shelves

Status: accepted (2026-12-19)

Summary: Her provision stores are stowed under their shelves: a service room named a vegetable or potato store, bread room, larder or cold store is stowed as a cargo hold is, no higher than the foot of the room dressing's wall shelves (1.6 m: two crates, not three); six Titanic rooms, bare tiled floors till now, hold goods; drawn only

Changes: extends 0046, 0254

## Context

A room named a store is a hold, and holds are stowed (ADR 0046, 0254). The stores her galleys
draw on are named otherwise in `room_kinds` and are service rooms: "vegetable store", "larder",
"cold store", "bread room" are read before "store", so that the room dressing tiles them and
hangs a shelf of tins on their walls. Nothing stood on their floors: the Titanic's larder
(14 m²), her vegetable stores (24 and 8 m²), her egg and potato store and her fruit and
vegetable store were tiled rooms with one shelf each.

## Decision

1. A service room whose name says provisions (`Says::Provisions`: a vegetable or potato store,
   a bread room, a larder, a cold store) is stowed as a cargo hold is: crates, sacks, covered
   stacks along its walls, clear of its doorways. A room for washing or preparing them
   ("potato washing place", "vegetable preparing room") is not a store and stays as it was.
2. Where the room dressing shelves a room's walls, its goods are stowed no higher than the
   shelf's foot, 1.6 m: two crates, not three. Without that a stack of three stood up through
   the larder's shelf (seen by the test before it was seen in a still).
3. The room stays a service room for everything else: its tiles, its shelves, its sound.

## Consequences

- The Titanic: six rooms newly stowed (the larder 18 pieces, the cold store 4, the vegetable
  stores 15 and 4, the egg and potato store 18, the fruit and vegetable store 18); rooms
  holding goods 169 to 175, the stowage's placements 1,280 to 1,357. No other room of hers and
  no other ship changes: the names are hers alone.
- Her two bread rooms are named but stay empty: both are under 2 m wide, and no slot clears
  their doors.
- A test holds every provision store over 2.5 m wide stowed, and every piece within reach of
  a shelf under it. Stills of four of the stores show the stacks under the shelves and the
  doors free.
- Drawn only: no match plays otherwise. Room check 229 as before.
