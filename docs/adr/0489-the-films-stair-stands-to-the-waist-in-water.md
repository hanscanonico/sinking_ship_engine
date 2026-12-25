# 0489 — The film's stair stands to the waist in water

Status: accepted (2026-12-24); revised by 0505

Summary: intro film: the hall at the grand staircase's foot is under 0.65 m of water, waded and not run through, as wide as the hall is, with her own furniture afloat in it; a simulated water's faces turned about by thinning are turned back; the lens gathers a near thing's blur from as far as its widest disc and keeps taps for what lies under it; a funnel's smoke at speed is one torn trail (`plumes::LAID_OUT`); a starched collar goes as a lifebelt's strap goes where that covers it; the stokehold is cut on the sea at the lens

Changes: extends 0398 (the staircase's water and what packs it), extends 0483 (the stokehold's cut, near blur), extends 0368 (near discs), extends 0162 (smoke at speed), extends 0480 (linen under a strap)

## Context

Watched whole at its own size, the film had faults no sheet of small pictures had shown. In the staircase hall they ran
in 0.30 m of water: their black shoes came up out of it at every step and they seemed to walk on it. It ended at an
invisible wall short of the hall's own, with a dry white floor beyond, and the match's wicker chairs lay half sunk in it
like paper boats. A trail of smoke behind a ship at 22 knots was a string of beads. A flower's soft edges were cut
along squares, his white collar came through his lifebelt in rags as she hauled him up, and the stokehold's flood, once
over the lens, was looked at for half a second too long.

## Decision

- **Water to the waist.** 0.65 m stands in the hall before the sea comes in, they wade (`Wade`) and have waded for a
  second before the shot begins (`warms`), so their wakes are there. The surge is lower for it, and the water that
  has him in `climbs` is the same as before.
- **The hall is simulated as wide as it is**, with both its wings and the two metres of corridor the lens sees into.
- **What floats, floats by the slab of it that lies in the water's face**: a chair by its seat, a table by its top. The
  solver bears a thing at eight corners, and a whole chair heavier than half its box sank through the deck in a second.
  Her own wicker is cleared from the hall.
- **The sea is lit from beyond as her lamps fail**: a cold light behind the wave comes on in the dark between two
  flickers, for the crests and the spray.
- **The lens stays with him.** As the sea drags him back down the steps it follows his face to the water and up again.
- **A face thinning turned about is turned back** (`pack.py`): up to 200 of a frame's 26,000 were, in folds, and the
  game draws a face from its front alone: small black holes in white water. Every simulated water is packed again.
- **A near disc is looked for as far as the widest reaches**, not 24 half-size pixels: short of it a blur was cut off
  along the tiles. Where a nearer thing's wide disc covers a small one, a third of the taps stay within the small one:
  spread over the wide one hardly any hit it, and it was seen through.
- **Smoke at speed is laid out along its way.** At a stand puffs rise one after another; at 11 m/s they lay 9 m apart.
  Four more are let between two as she gathers way, they stray less along the trail, and slow gusts thicken and throw
  it. A match's ship has no way on (`past` is nought), and her smoke is as it was.
- **Linen under a strap goes as the strap goes**: a man's starched collar and front went with his neck even there, and
  came through the canvas at every nod.
- **The stokehold is cut as the sea strikes the lens.** All that happens in it comes half a second later in the same
  2.6 s, its sound and the score's third act with it.

## Consequences

- The staircase's simulation holds 12.8 million particles at its end, not 10.9, and takes 93 s; its file is 27 MB.
- `lens.wgsl` looks at 11 by 11 tiles a tile at 1080p, not 7 by 7, only where a shot has a lens.
