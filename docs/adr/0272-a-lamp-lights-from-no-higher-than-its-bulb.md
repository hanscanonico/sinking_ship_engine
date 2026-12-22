# 0272 — A lamp lights from no higher than its bulb

Status: accepted (2026-12-20)

Summary: A lamp lights from no higher than its bulb: planned with no fittings, a lamp lit from 2.12 m over its floor, so under a lower deckhead from over its own bulb (290 lamps of the fleet), and the trawler's side passages and wheelhouse from a cell the sim leaves dark; it now lights from `ship_lamps::HEIGHT` or its bulb, whichever is lower

Changes: extends 0259

## Context

The game plans her lamps with no fittings (`ship_lamps::plan(layout, false)`): each lights
from `ship_lamps::HEIGHT`, 2.12 m, over its room's floor, wherever its bulb hangs. Under a
deckhead lower than that, the light stood over its own bulb: 290 lamps of the fleet (the
Titanic 261, the trawler 12, the barque 9, the steamer 7, the tug 1), 285 of them over the
very place they hang from, in the deckhead or over it.

A lamp is lit by the power of the cell its light stands in (`ShipLamps::lit_at`). The
trawler's side passages are 1.88 m high, so their four lamps lit from 0.25 m over her working
deck, in a cell that holds no room and that the sim leaves dark; her wheelhouse's lamp stood
over its own roof. The passages were black by day (EV 0 with a sunlit ladder in view), their
lamps hanging there unlit. In her fish hold the light stood 8 cm under the deck, over its own
mount, so a deckhead beam shaded the upper half of the hold's wall.

ADR 0259 had put this right for crawl spaces alone.

## Decision

With no fittings a lamp lights from `HEIGHT` over the floor or from its own bulb, whichever
is lower.

## Consequences

- No lamp of the fleet lights from over its bulb; the trawler's side passages and wheelhouse
  light from their own cells (`no_lamp_lights_from_over_its_own_bulb`). The port passage
  meters at EV 1.1 by day, its plating and lamp to be seen.
- Looks: `trawler-hold` (her hold's wall lit to the deckhead, no longer shaded from the beam
  down) and `steamer-deck` (a lamp's pool on her grating, a few centimetres lower) are accepted.
- The steamer's steering gear still lights from a cell that lists no room: that is her data.
- Drawn only: the sim's own lamps, which short when the water reaches them, are where they were.
