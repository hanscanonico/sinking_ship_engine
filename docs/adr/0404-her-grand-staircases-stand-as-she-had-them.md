# 0404 — Her grand staircases stand as she had them

Status: accepted (2026-12-23)

Summary: The Titanic's two grand staircases are laid as her 1912 plans draw them, forward from E deck to the boat deck and aft from C deck to A: a storey is a middle flight up to a half landing and a flight on from it to either side; they are drawn from a model of their own (`tools/models/staircase.py`, `drawing::grand_stair`), a gallery's balustrade in bays that lose only their broken spans; a landing is lit by the well over it, and a dome of milk glass is a light box of its own; the clock is carved as heights over a grid (`tools/models/carving.py`), and so fine a model is shaded at its corners, off a ramp in the wear atlas

Changes: revises 0068 (a model of fine carving is shaded at its corners, with no cell), 0203 (her grand staircases' balustrades are the kit's, their broken spans cut out), 0204 (their domes are milk glass over a lit drum) and 0402 (the clock hangs over the top half landing), extends 0045 (a dome is a light box) and 0293 (feet find the modelled steps)

## Context

The owner asked for a Titanic that looks like the real one, and her grand staircase is the part of her most people
know. She had a straight flight from each deck to the next, each at a place and a heading of its own, between brass
tubes. The dome was a flat disc of glass, the clock a panel on a bare wall.

## Decision

- **Laid as drawn in 1912.** Between two decks a middle flight, widening to its foot, climbs forward to a **half
  landing**; from there a flight climbs along the wall to port and one to starboard. Forward there are five such
  storeys, E deck's narrower with the flight down to F beside it; aft there are two. The boat deck's **well** is
  bowed, and so is the after staircase's on A deck.
- **A flight is two ramps with a tread between.** A ramp is solid down to its foot, and a whole one would have shut
  the flight under it.
- **What the model draws, the data only names.** A stair's rail, its spandrel and a dome are blockers of those names
  (`ShipBlocker::in_a_stair`), which nothing else draws, furnishes, or counts as a wall.
- **Modelled from the plans and from photographs of the Olympic's**: linoleum treads, oak strings and newels, iron
  scrolls with gilt, the bronze boy with his torch, two leaded domes.
- **The clock is carved in heights.** Honour and Glory, the garlands and the scrolls are shapes laid over one another
  on a 3 mm grid, measured off the photograph squared up, then thinned to 59,000 triangles. Built leaf by leaf it was
  two stiff dolls under a bare arch.
- **Shaded at the corners.** The wear atlas has no cell left, and a carving's corners stand closer than a cell's
  texels would. Each looks about it as the model is exported, and its second UV is the place on a small ramp in the
  atlas's neutral cell that reads as dark.
- **A balustrade breaks where it is struck.** A railing breaks span by span, and a bay stands for several. Each face
  of a bay's model belongs to the span nearest it on her plan, and goes with it. Drawn plain where one span had
  gone, the rest of a bay came back as a row of dark posts.
- **Nothing thrown from inside her falls overboard.** A railing broken in a hall sent two planks out to sea.
- **A deckhead beam ends at its deck's edge.** It poked out into the well, and so it did on other ships.
- **Lit by its own openings.** A half landing past its hall's end takes its share of the well over it. A dome is a
  box from its ceiling to its crown, with a pane at its glass, so its drum is white by day and dim by night. No lamp
  hangs in a well; the boy's flame and the candelabrum's are a lamp each.

## Consequences

- `grand_stair.rs` (tests) holds the model to her data: every railing round a well in a bay, every tread within
  1.5 cm of the feet on it, no lamp in a well, the landings and the drums lit.
- The staircases take 380,000 triangles and 30 MB. A dense model needs no cell from now on: its name in
  `gltf_art.WEAR_BY_CORNER`.
- The bay behind the after landing on C deck is gone, so later rooms are one number lower and some stowage picked by
  number lies otherwise.
- The `public` kit's `clock_panel` and `dome` are drawn by nothing now.
- Her walk graph, drawn snapshot and looks are written again; older replays aboard her play out otherwise.
- Her first class's lamps, windows and furniture are still those of every class.
