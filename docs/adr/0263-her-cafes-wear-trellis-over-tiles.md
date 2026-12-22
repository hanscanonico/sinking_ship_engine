# 0263 — Her cafés wear trellis over tiles

Status: accepted (2026-12-19)

Summary: Her cafés wear trellis over tiles: a trellis panel made here (green laths, ivy in leaf) fills every clear stretch of a café's walls side by side, the café style's floor is chequered tile, and a third-class table is laid with a cloth only where its room dines; drawn only

## Context

The Titanic's Verandah café and palm court and her Café Parisien are public rooms of the café
style (`public_fittings::Style::Cafe`). Their dressing was baskets of fern hung from the
deckhead, nothing else: cream walls over the same boards as a third-class room. Nothing in
them said café. Hers were trellised from skirting to cornice, ivy grown up the laths, over a
floor of chequered tiles.

Her third-class smoking room's tables wore white cloths: a table is laid where its room's
name says passengers dine or sit (`Says::Laid`), and "smoking" is among those words.

## Decision

1. **A trellis on a café's walls.** A panel is made here (`tools/models/furnishings.py`,
   headless Blender, nothing generated): `trellis`, a metre wide, from 0.1 to 2.1 m, green
   laths crossed in a frame and a stem of ivy climbing it in leaf. `PublicFittings` finds each
   stretch of a café's walls clear from the panel's foot to its top (no doorway, no glass, the
   furnisher's pieces left out: a settee stands before its trellis) and fills it with panels
   side by side, each drawn out to share the stretch evenly. A stretch under 0.5 m is left
   bare. Flat on its wall, drawn only.
2. **Chequered tiles underfoot**: the café style's lining takes `FloorTile` for its floor.
3. **A third-class table is laid only to dine.** `furniture_fittings::laid` refuses a room
   whose name says third class unless it says dining too.

## Consequences

- On the Titanic: 77 panels in her three café rooms; the third-class smoking room's tables
  are bare boards as its general room's are. No other ship has a café.
- Drawn only: her data, the sim and the bots are as they were.
- The cafés' chairs are still her armchairs: wicker ones wait on a model and on her data.
