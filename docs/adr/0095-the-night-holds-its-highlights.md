# 0095 — The night holds its highlights

Status: accepted (2026-12-11)

Summary: The night holds its highlights: the engine's meter may put the brightest share of a frame no more than so many stops over grey, stopping down by a limited amount (`shoal_render::Highlights`); the game's night holds its brightest twentieth 3.5 stops over grey by at most a stop and a half, so lamp-lit hands, faces and rooms on a small ship are not burnt out and the seats in the dark beside them still read

Changes: revises 0042 (the night's exposure also holds its highlights)

## Context

The meter (ADR 0002, 0037) averages the middle of the frame's histogram and puts that
average at middle grey. At night (ADR 0042) most of a frame is dark sea and sky, so on a
small ship, where a deck lamp lights the hands, a face or a wall a few metres from the eye,
the meter opens up for the dark and what is lit burns out: paper-white fists and faces, a
wheelhouse washed pale, her lamps' haze lifted to beige. On the trawler at night 5.6% of a
frame from the seat was clipped white. The Titanic's wide decks keep her lamps further from
the eye and it shows less.

Holding the highlights fully (the brightest twentieth of the frame put 3.5 stops over grey,
whatever the average asks) cures the burn, and loses the game: a lit wall filling a quarter
of the view stops the eye down four stops, and the seats standing in the dark beside it
become black shapes.

## Decision

1. **The engine's meter may hold a frame's highlights** (`shoal_render::Highlights`, on
   `Exposure::Auto`; none by default): the luminance that `share` of the frame lies under,
   counted as the meter counts it and placed within its histogram bin, is put no more than
   `stops` over middle grey, by stopping down at most `most` stops from what the average
   asks (`exposure.wgsl`'s `under_share`, `average`; mirrored for the tests in
   `exposure.rs`'s `under_share`, `aimed_ev`).
2. **The game's night holds its own** (`dusk::NIGHT_HIGHLIGHTS`, `applied::exposure`): the
   brightest twentieth, 3.5 stops over grey, by at most a stop and a half. By day and at
   dusk the meter is as it was.

## Consequences

- The trawler at night, the same bot match off and on: fists, faces and the wheelhouse's
  wood keep their colour; at 02:10, a lit wall across a quarter of the view, the seats in
  the dark beside it still read (at two stops they still do; with no limit they do not).
- The Titanic's night from the seat is unchanged in the moments compared. Of the fleet's
  17 shots one changes, `titanic-night` (her glow on the sea a little less bright: 2,268
  pixels over the tolerance, the most 42 of 255), accepted with this.
- From the free eye outside a small ship her lamps' haze still reads beige: there what is
  lit is too small a share of the frame to be held. Left.
- Lit panes are still white: they are a lamp's globe to the meter, and too small a share.
