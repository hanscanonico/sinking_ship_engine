# 0265 — A café's armchairs are of cane

Status: accepted (2026-12-19)

Summary: A café's armchairs are of cane: an armchair in a room of the café style is drawn as a wicker chair made here, in the same box, its piece in her data and how it moves as they were; drawn only

Changes: extends 0263

## Context

Her cafés wear trellis over tiles (ADR 0263), and the chairs at their tables were still the
lounge's armchairs, red plush on mahogany. Hers were basket chairs of cane. The chairs are
solids in her data (`armchair`, 0.8 by 0.8 m, 0.45 to the seat), loose as her other
free-standing furniture is (ADR 0255).

## Decision

An armchair in a room of the café style is drawn as a wicker chair, in the same box: the piece
in her data, its kind and how it moves are as they were. The model is made here
(`tools/models/furnishings.py`, headless Blender, nothing generated): `wicker_chair`, woven
cane round a drum to its seat, a back curving round into its arms under a rolled rim, three
hoops, a green cushion. `room_furniture::wickered` reads the room's style;
`FurnitureFittings` draws the armchair where a kit lacks the model.

## Consequences

- On the Titanic 22 chairs in her three café rooms are of cane; no other ship has a café.
- Drawn only: her data, the sim and the bots are as they were.
- A café's settee, should her data give it one, is still the lounge's.
