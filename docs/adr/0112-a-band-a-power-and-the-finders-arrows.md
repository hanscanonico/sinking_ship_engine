# 0112 — A band a power, and the Finder's arrows and rows

Status: accepted (2026-12-12)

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
3. **The Finder's rows** (`finder_marks::rows`). The same seat sees over every other seat within
   30 m (the finder ping's range) that holds a bonus and whose head is in view, through walls, a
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
   not hold them.

## Consequences

- The sim does not change; the drawing reads the snapshot's held kinds and the bonuses where
  her sinking draws them (`Frame::bonuses`). The marks are laid on the overlay, under every
  screen, from the frame's camera (`finder::FinderSeen`, `hud::draw_finder`).
- A look shot with a seat holding two of a kind or more than three kinds shows other bands; no
  shot shows the Finder's marks unless its eyes hold one.
- Tested in `game/drawing/src/finder_marks.rs`, `seat_charge.rs`, `game/drawing/tests/people.rs`,
  `game/shell/tests/session.rs` and the playtest's parser. `scripts/playtests/finder.txt` shows
  it on the GPU.
