# 0259 — Her crawl spaces are lit and plated

Status: accepted (2026-12-19)

Summary: Her crawl spaces are lit and plated: a double bottom has lamps as any room (`ship_lamps::plan` passed it by), hung under its own low deckhead (`lamp_places::CRAWL_HEADROOM`, 0.4 m, where any other room's lamps want 1.7 m of headroom) and lighting from where they hang; a tank is plated underfoot (`room_lining::TANK`), not boarded as a hold (the Titanic: 66 of her 2,838 lamps)

## Context

The owner, crawling the Titanic's double bottom under boiler room 4 (report
`2026-12-19_16-50-22`): "It looks like I am below the floor". They were where the sim had them:
in a crawl space 1.4 m high, their eye ducked to half a metre (ADR 0079). But nothing drawn said
so. A crawl space had no lamp (`ship_lamps::plan` passed it by, as the port did), so its tank
top, an arm's length over the eye, was black and read as a void; and it was floored with the
boards of a hold. An eye at floor height, boards, darkness overhead: under the floor.

## Decision

- **A crawl space has lamps**, as any room has: `ship_lamps::plan` no longer passes it by.
- **They hang under its own deckhead.** A lamp's deckhead was the lowest leaving 1.7 m of
  headroom (`lamp_places::HEADROOM`), which in a double bottom is the room's over it: its lamps
  hung in the boiler room. A crawl space's leaves 0.4 m (`CRAWL_HEADROOM`: the steamer's tank
  top lies 0.7 m over her double bottom's floor).
- **Their light is where they hang.** Where no fitting says otherwise a room's light is 2.12 m
  over its floor (`ship_lamps::HEIGHT`), over a crawl space's deckhead; a crawl space's is its
  lamp's own place.
- **A tank is plated all round** (`room_lining::TANK`): her plating underfoot, not a hold's
  boards. A locker keeps its boards.

## Consequences

- The Titanic's double bottoms and side passages hold 66 of her 2,838 lamps, the caged
  bulkhead lamp every unlived room has, under their tank tops; the steamer's and the trawler's
  theirs. Lit, a double bottom shows its plating overhead, its frames and the hatch it is
  entered by.
- They go dark with their cell as any lamp does: a double bottom holed below is soon unlit.
- The drawing's own goldens move for the steamer, the Titanic and the trawler (rooms' linings,
  lamps).
