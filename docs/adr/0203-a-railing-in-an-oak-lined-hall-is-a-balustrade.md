# 0203 — A railing in an oak-lined hall is a balustrade

Status: accepted (2026-12-18); revised by 0404 (her grand staircases' are the kit's)

Summary: A railing in an oak-lined hall is a balustrade: a span standing in a landing or an entrance (her grand staircases, her first- and second-class entrances) is drawn as an oak handrail on newels over iron grilles with gilt bosses (`drawing::balustrade`), in two paints of our own, its remains dark iron

## Context

Every railing of hers was drawn alike: a white pipe rail, three bars on posts, as on her open
decks. So were the railings round the stairwells of her grand staircase and her entrances, halls
panelled in oak under chandeliers: the room she is known for was fenced like a boat deck. The
Titanic's own stood an oak handrail on newels over wrought-iron grilles with gilt ornaments.

A railing is the sim's: a span between two points on a deck, which a shove can break, drawn by
the client in bins and redrawn as its remains when it goes. So what replaces the pipe rail has to
be drawn span by span from her data, by the same code, not hung as a model.

## Decision

1. **A span standing in a room lined in oak is drawn as a balustrade** (`drawing::balustrade`):
   a room whose style is a landing or an entrance (`public_fittings::style_named`: her grand
   staircases, her first- and second-class entrances; not third class's), at the railing's deck,
   holding the span's middle. On the Titanic 70 spans of 1,229, 118 m in all. No other ship has
   such a room.
2. **The balustrade**, at the rules' railing height:
   - a newel at each end of the span: a square oak post on a plinth, a cap over the rail;
   - an oak handrail, a cap on a narrower neck;
   - an iron bar under the rail and one over the deck, and between them bays of about 0.42 m: an
     upright, an oval of iron bar, a stem through it, a gilt boss at its middle and two gilt
     collars on the stem.
3. **Two paints** for it, `ShipPaint::Joinery` (the kit's polished `joinery` wood, darkened) and
   `ShipPaint::Gilt` (gold paint, glossy), of our own and with no Unity material (the paints'
   test exempts them, as it does her carpet). The iron is `ShipPaint::Steel`.
4. **Its remains are dark iron**: a broken span's stubs and shreds (`railing_remains`) take the
   paint of the railing they were.

## Consequences

- The sim is untouched (a railing is where and what it was), and no golden moves: her drawn
  snapshot does not hold her railings.
- Two spans meeting at a corner each stand a newel there, one inside the other: the same box
  twice. A span that breaks takes its own newels with it, and its neighbour's still stands.
- About 220 triangles a bay, 530 a metre: some 60,000 for her 118 m, in the railings' bins.
- A stair's own rails in those halls are still the kit's brass tubes on stanchions
  (`stair_fittings`), and her dome is still grey glass in a rusty frame.
