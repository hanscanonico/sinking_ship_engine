# 0266 — A cold room is boarded white and piped with brine

Status: accepted (2026-12-19)

Summary: A cold room is boarded white and piped with brine: her provision rooms and refrigerated holds are named by `Says::Cold`, lined in white boards with no frame or rack showing, and banded with brine pipes under their deckheads; drawn only

## Context

Her provision rooms aft on G deck (mutton, beef, fish, ice, milk and butter, bacon, poultry,
fruit) and her refrigerated cargo holds under them were kept cold by brine pumped through
pipes round their walls, behind cork and boards. They were drawn as any store is: a hold's
rough timber, her frames and stringers bare down her side, cargo racks over them. Nothing in
a mutton store said it was cold.

## Decision

- `Says::Cold` names them: beef, mutton, meat, poultry, fish, ice, ice cream, milk, butter,
  egg, bacon and fruit stores, a cold store, a refrigerated hold. Her thawing store, wine
  and mineral water stores are not among them.
- A hold kept cold is lined `COLD`: boards painted white on its walls and deckhead over a
  hold's floor. A service room kept cold (the cold store by her galley) keeps its tile.
- `HoldFittings` draws no frame, stringer or rack in a cold hold: they are behind its lining.
- `RoomDressing` bands its walls with brine pipes just under the deckhead: each clear
  stretch of wall is shared by whole lengths of `brine_coil` (made here,
  `tools/models/furnishings.py`: five white pipes on an iron bracket, a metre long, half a
  metre high), over the stowage, never across a doorway or a stair. A cold room hangs no
  shelf.

## Consequences

- On the Titanic 29 rooms are piped, some 360 lengths in all; the 27 of them that are
  holds are lined white. No other ship has a cold room.
- Drawn only: her data, the sim and the bots are as they were.
- What is stowed in them is still a hold's cargo: sides of meat on hooks are not drawn.
- Their doors are still a store's panelled leaves.
