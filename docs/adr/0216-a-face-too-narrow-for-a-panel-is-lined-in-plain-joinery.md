# 0216 — A face too narrow for a panel is lined in plain joinery

Status: accepted (2026-12-18)

## Context

A room's walls take their lining by where each face looks (ADR 0004): in an oak-lined hall or a
panelled room, every upright face is painted with the panelling, a pattern of framed panels
2.1 m to the repeat, laid in metres along the wall. A doorway's reveal is the end of a wall, 0.2
to 0.3 m across. It was painted with a 0.2 m slice of that pattern: a strip out of the middle
of a panel, its rails crossing it as smeared bands. The same on a pier between two doorways.

## Decision

A `MeshBuilder` may hold a `Reveal`: a width, two lined paints and a plain one. A flat upright
face (no steeper off the upright than a dado's wall) narrower on the level than that width,
sorted indoors and coated in either lined paint, takes the plain paint instead.

Her body is drawn with one (`ship_drawing::REVEAL`): under 0.45 m, the panelling and the oak
panelling give way to the joinery of her balustrades (ADR 0203), plain dark wood. A reveal reads
as a door case's lining.

The width is the whole face's as it is handed to `quad`, before it is cut at a dado or at seams:
a wide wall's pieces stay panelled however small.

## Consequences

- Faces not coated (a cornice, a deckhead beam) and floors and deckheads are untouched, as are
  a painted wall's reveals: white boarding has no pattern to slice.
- A dado rail crossing a reveal, where it is panelling too, is plain with it.
- No golden of the drawing crate moves.
