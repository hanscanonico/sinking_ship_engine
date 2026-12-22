# 0312 — Her water has ripples of its own near the eye

Status: accepted (2026-12-21); extends 0159

Summary: Near the eye her water has ripples: waves and foam stepped on the GPU over the field's currents, a window of 512 by 512 texels of 4 cm a level, waves by a polynomial of the walled Laplacian (never unstable by a wall), foam's picture carried by the water and not by flow-map phases, the field's mesh cut 4 a side to stand by them; no rule reads them

Changes: extends 0159

## Context

Her water runs over her decks as a field of 25 cm columns (ADR 0159): its currents, heads and
fronts are right, and nothing smaller than half a metre moves in it. What was drawn finer was
a pattern: summed sines for ripples, and foam read from a tiling picture at two flow-map
phases, each begun again every half second. Watched, not only looked at, it did not flow:

- between the field's lumps and the sines there were no waves a hand to a metre long, so
  close to it was poured glass;
- the foam throbbed: the share of the water it covered beat twice a second by 29 % of its
  mean (court of the Titanic, from the floor), because each phase set its patches elsewhere;
- a body left a round patch of foam where it had been, and rings that ran on through walls;
  no wake, nothing thrown back.

33 rounds on its shading had stopped winning blind reviews (ADR 0218 to 0233, 0247, 0253). ADR
0253 left the way on: for her water to rise it must be the field's own mesh that does.

## Decision

Near the eye her water has **ripples**: waves and foam stepped on the GPU, over the field's
currents. The field stays the authority for where the water is; no rule reads the ripples.

1. **A window a level** (`shoal_render::ripples`, `ripples.wgsl`): 512 by 512 texels of 4 cm,
   20 m round the eye, in her own space, for the three levels nearest the eye's floor, 60
   steps a second. `drawing::flood_ripples` gives each its columns' current, depth, churn, foam
   and walls. A level is every compartment whose floor lies within 0.3 m, joined at the
   doorways that stand open, with the halls from below whose water has come up to it: one
   window a compartment, as first built, drew a dead calm in a corridor through four of them.
2. **Waves by a polynomial of the walled Laplacian.** Deep water's waves need the square root
   of a Laplacian. The usual 13 by 13 kernel (iWave, as the sea's wakes) grows without end
   beside walls: its least eigenvalue was -0.40 to -0.67 in five layouts. `2.383 L - 0.809 L²
   + 0.073 L³`, `L` taken between a texel and those no wall parts it from, is never under 0
   whatever stands in the water, and keeps deep water's speed within 30 % from 1 m to 12 cm.
   Waves are thrown back by walls and run through doors.
3. **Carried by the water**: waves and foam ride the current, its eddies and nothing else.
   Broken water beats its own face; bodies push it (a wader's two legs, a swimmer's chest) and
   what falls in it plunges.
4. **Foam's picture rides too.** Each texel holds how far its foam has come since its picture
   was last begun, twice over, 0.8 s apart, each begun again where none of it is seen. Where a
   current shears, the two are evened out, or the lace is drawn out into hair. Its patches are
   the carried foam's, never the picture's.
5. **The mesh stands by them**: within 5.5 m of the eye a column's face is cut 4 a side, along
   curves through the field's corners, and its corners rise by the ripples' height; they lie
   down under a ceiling and close to the eye. Farther out, and past the window's rim, the old
   pattern takes over by degrees.

Held to main by blind reviews, as ADR 0253 asks: 16 pairs of three frames 0.1 s apart, their
rows shuffled, from four films (the Titanic's court from the floor and behind a wader, a
corridor by the eyes and beside a swimmer), two reviewers a round. The first round chose the
ripples 24 times of 32 and lost the rest to foam like hair and to glass heaped on walls. So
drifts are evened wider and sooner, a steep wave breaks and falls, a swimmer pushes less, and
waves lie down by the eye. The second round, by two others, chose them **30 times of 32**.

Tried and taken back: soft froth between the lace's threads, which spotted the water like a
leopard and hid the floor and the waves under it.

## Consequences

- Foam's beat fell from 29 % to 3 % of what it covers, in the same film.
- About 1.1 ms more of the GPU a frame (21.9 against 20.9 ms busy, RTX 5070 laptop, 1920 by
  1080, alone) where her water fills the view: 0.3 the ripples, 0.8 the see-through pass, more
  of it under foam. None where no water is near.
- The looks: 18 of 19 shots the same to the pixel, under 10 pixels of `freighter-flooding` changed.
- The rings of what touches her water (`water_rings`) are drawn only where no ripples are.
- Texels under the finest level carry the slopes' mean square, so far water keeps its gloss
  from the waves it can no longer show.
- A run sought to (`--at`, a jump of the clock) begins from rest and gathers over 0.8 s.
- Not done, as the reviewers named it: foam is still a web of threads (the lace's picture, as
  main's), a shallow sheet has no lip at its front, water throws no spray at walls and doors,
  and the field's steep slope at a corridor's far end stands like a wedge. The sea keeps its
  own wakes; ripples do not wet walls or light the ceiling.
