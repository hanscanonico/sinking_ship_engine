# 0112 — A band a power, and the Finder's arrows and rows

Status: accepted (2026-12-12)

Summary: A band a power, and the Finder's arrows and rows: a glowing band round the chest for every kind held, deeper for copies, closer and thinner for many; the seat looked through, holding N Finders, shown an arrow through walls to its N nearest bonuses, and over every other seat within 30 m a row of the badges of what it carries; the powers' feed lines where the own seat is in them; a playtest's `give`

Changes: revises 0109 (what a player is shown of the Finder)

## Context

The owner asked (spec "more items", Q15, Q17) for a glow on every player for each power it
carries, so others see who carries what, and for the Finder (ADR 0109) to show its holder an
arrow through walls to the N nearest items for N copies, and what the others carry. Unity's
`SeatCharge.Wear` already put a glowing band round the chest per kind held, three at most, a
copy the same as one. Eleven kinds may now be held, any number of each (ADR 0104).

## Decision

1. **A band a kind, every kind** (`charge_look::bands`, `seat_charge::band_rows`). Each kind a
   seat holds is a band round its chest in the kind's mark, glowing as before; the cap of three
   is gone. Up to three lie `BAND_STEP` apart as Unity's did; more close up toward the hips
   (`BAND_LOWEST`, 0.08 of the spine); past that, all are drawn thinner alike so none touch.
   Copies make a band deeper: half as deep again a copy past the first, three times at most
   (five copies; `COPY_DEEPER`, `MOST_DEEPER`), the deepest keeping its lead when squeezed.
   The bands hang square to the posed figure's hips-to-neck line, so they follow a crouch, a
   crawl, a scramble on hands and feet or a hanger's climb (ADR 0106) as they did a swim.
   Stacked bands were chosen over one ring cut in arcs or halos over the head: a band reads the
   same from every side, while an arc or a halo shows only the kinds on the side facing the eye.
2. **The Finder's arrows** (`finder_marks::nearest`, `arrow`). The seat whose eyes the view is
   in (the local seat's, or the seat followed when watching; none flying free), holding `finds`
   in all (one a Finder), is shown that many of the bonuses nearest its eye, straight-line,
   through decks and walls: every bonus her sinking draws (at a spot, loose, afloat). One in
   view gets its kind's badge over it with a chevron down at it and its distance in metres
   beside; one out of view (or within 24 px of the edge) gets the badge 56 px in from the
   screen's edge where the line from the middle toward it meets it, a chevron beyond it the way
   to turn, the distance inside it. Behind the eye, the side it lies on; straight behind, down.
   **Clear of the HUD** (`finder_marks::clear_of`): the marks are laid after the HUD, which
   returns the boxes it drew (seats left, the clock and its banner, the dials, the feed's room
   for its four lines whether or not they stand, the readouts' plate, the middle's countdown,
   goal and keys, chips, the breath, the prompt). An edge arrow whose badge, chevron or distance
   would cover one slides along the edge's frame to the nearest place clear, still pointing the
   way to turn; one in view stands aside to the nearest place clear and points at its bonus from
   there; arrows keep clear of each other alike; one with nowhere clear is not drawn, nor is a
   row over a box. The sizes the HUD draws them at are `finder_marks`' (`ARROW_R`, `ROW_R`…),
   so the boxes tested are the ones drawn.
3. **The Finder's rows** (`finder_marks::rows`). The same seat sees over every other seat within
   `finder_seat_range` (30 m, the finder ping's range; in `data/rules/bonuses.json`, outside the
   data hash, as the sim never reads it) that holds a bonus and whose head is in view, through walls, a
   row of its kinds' badges on a dark plate (over its head standing or hanging, lower over one
   scrambling or swimming: `finder_marks::head_over`), a tally stroke a copy past one (five at
   most), smaller farther off (0.6 of its size at 30 m), the nearest drawn last.
4. **The audio finder is left as it is** (ADR 0103): every seat hears the ping to the nearest
   bonus on its floor, as Unity's BonusSeeker; the Finder adds sight, not sound.
5. **The powers in the feed**: a slide tackle, a brace kick and an undertow's pull (events 49–51)
   are said, inked in the colour of the kind giving the power, but only when the own seat is in
   them: the feed stands four lines, and a crowd's kicks would push out who went into the sea.
6. **A playtest may give bonuses**: `give KIND [N] [SEAT]` (dev only) puts them in a seat's
   hands before the next tick, through the wish (`Wish::give`, sixteen at a time); the replay does
   not hold them. To frame what they show, `near SEAT [M]` puts the free eye M metres before a
   seat's chest looking at it (the bands up close; the Finder's marks are not drawn flying free),
   and `face [SEAT]` turns the local seat's look to a seat, or to the way most others within the
   rows' 30 m stand (the rows in first person).

## Consequences

- The sim does not change; the drawing reads the snapshot's held kinds and the bonuses where
  her sinking draws them (`Frame::bonuses`). The marks are laid on the overlay, under every
  screen, from the frame's camera (`finder::FinderSeen`, `hud::draw_finder`).
- A look shot with a seat holding two of a kind or more than three kinds shows other bands; no
  shot shows the Finder's marks unless its eyes hold one.
- Tested in `game/drawing/src/finder_marks.rs`, `seat_charge.rs`, `game/drawing/tests/people.rs`,
  `game/shell/tests/session.rs`, the playtest's parser and `face`, and the overlay (arrows off
  the lower left drawn with none of their distances in a HUD box). `scripts/playtests/finder.txt`
  shows it on the GPU, on the steamer: on the titanic eight seats spread past the rows' range.

## Confirmed

Confirmed by the owner, 2026-12-12: the powers' feed lines only where the own seat is in them,
and the Finder's rows only within 30 m (`finder_seat_range`, a data number since).
