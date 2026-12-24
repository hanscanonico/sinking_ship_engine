# 0458 — Spray hides behind the waves before it

Status: accepted (2026-12-24)

Summary: Once what is seen through is drawn, her indoor water's depth is laid 15 cm behind its face (`vs_hides`, `HIDES_PAST` in `clear.wgsl`, the `hides` pipeline), so the sprites drawn after it, spray above all, are hidden by a wave that stands before them; the water's own picture is drawn as before, and what reads the depth after, TAA's motion among them, finds water where it lay on the floor under it

Changes: revises 0028 (sprites over water: tested against its depth too)

## Context

Her water wrote no depth (ADR 0028), harmless while it lay flat. Waves in a corridor now stand half a metre
high, and spray thrown behind one was drawn over it, cut off only where a wall began: a straight line down the
wave by a door's jamb, and flecks strewn on dark water that had thrown none. It was found by painting the water
one colour: the spray went on showing on it.

## Decision

- After glass and water, and only if there are sprites and water in view, the batches are drawn once more with
  no colour. Corners not of the field's water are put off the screen; a face seen from under hides nothing.
- The depth is laid 15 cm further along the look. At the face itself, each drop leaving the water would be cut
  where its card goes under.

## How it was judged

By eye, as the mending of a plain fault (ADR 0253's bar is for a change of look): the corridor's three films,
a swimmer in it, the squash court and the tug's engine room, each beside main.

## Consequences

- Her water's corners are worked out twice in a frame with spray. The `clear` pass took 5.95 ms on average with
  it and 5.80 without, over the corridor's wave (1600x900, three runs each, alone, the order mixed), where one
  build's own runs lie up to 1 ms apart. A first build that threw away back faces in its fragment shader, not by
  culling, took 5.8 and 6.9 against 5.5 and 5.6.
