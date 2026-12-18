# 0224 — A fine room's walls stand on a skirting

Status: accepted (2026-12-18)

## Context

Her fine rooms' walls met their floors in a bare line: panelling straight onto tile, plank or
carpet. Their deckheads have a cornice (`cornices`), their floors had nothing.

## Decision

`skirtings`: a polished wood skirting (`ShipPaint::Joinery`, 0.13 m high, 22 mm proud, its top
chamfered) along the full walls of every room that has a cornice (`cornices::has`), drawn with
the cornices in her body's runs.

It follows `RoomWalls`' runs, the walls her pilasters stand on, not `room_sides` as the
cornices do: a hall's great walls have a void or her side beyond them, which `room_sides` leaves
out. A stretch is kept where the room's floor lies before it, no stair stands on it, and a
blocker stands right behind its face (a run's face is its thinnest wall's, centred on the
room's edge: a wall off that line would leave the skirting standing clear of it).

## Consequences

- No doorway is crossed: a run of full walls has none.
- Her side where it is a room's own wall (no blocker on it) has no skirting.
- The drawn snapshots hold no body faces: the skirtings are held by their own tests.
