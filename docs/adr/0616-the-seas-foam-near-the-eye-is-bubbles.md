# 0616 — The sea's foam near the eye is bubbles, and its line on the eye is where it is drawn

Status: accepted (2026-12-31); extended by 0617 (her plating asks it too); revised by 0618 (how the foam is lit), 0619 (where bubbles hang in clouds), 0621 (its bubbles, no longer wall to wall), 0623 (its line on the eye), 0624 (it has height and holes), 0628 (its bubbles are piled, no cells); revised by 0642 (its foam from below)

Summary: where a pixel is under 2.5 to 8.5 mm the sea's foam is a picture of bubbles packed wall to wall (`froth.rs`): tiny in the heaps, wide at the rims, one deep past them and then threads, each a dome with a wet film, lit by the sun and by her lamps; bubbles hang in clouds in the water between, and from below it is a dim ceiling; the line of the sea on the eye is found in the frame's depth, her wash and all (`sea_wash.wgsl`), for the near plane cut the water open there and a swimmer saw grey nothing under it

Changes: extends 0615 (the eye at the face), 0316 (the veil tears the sea's foam too); revises 0613 (its foam near the eye)

## Context

Foam a metre from a swimmer's eye was a blur: its picture's finest tile is 0.9 m of 1024 texels, and nothing in
it is under 10 cm. Reviewers called it cotton wool in every round.

Filming it on ships no round had filmed showed worse. Beside a hull under way the water was cut off along a
straight line, with grey nothing below it and the swimmer's arms in it. The near plane, 5 cm off, cuts the sea there;
the pass that should fill the cut reckoned the face by the waves alone, and she heaps it up by half a metre more.
Older than this work: main before ADR 0613 shows it too.

## Decision

1. **One answer to how high she heaps the sea**: her bow wave, the simulated wakes and her wash's foam are in
   `sea_wash.wgsl`, read by the sea and by the view from in it.
2. **The cut is found, not reckoned.** The grid is flat between its points, so the reckoned face is up to 1 cm off,
   and 1 cm is 70 pixels at the near plane. The vertex stage looks for the cut at eight places along the line, by halves:
   the glass is in the sea where the drawn triangle past it is seen from below. Where only a wall is behind, a line
   through the other places tells.
3. **Bubbles** (`froth.rs`): widths by a power law, laid widest first, wide ones in patches; the wall lies where the
   nearest and the second nearest are as near. Two sizes of it, 9 and 3.6 cm a tile, twice as wide from 0.8 mm a pixel
   on (`BUBBLES_GROW`). The rooms' veil (ADR 0316) tears the lace first, or its edge is a blur 10 cm wide.
4. **A rim one bubble deep**: past the foam's edge only walls are left, then threads. Round holes in a whole sheet
   read as a leopard's skin, and wide bubbles all over it as a lizard's.
5. **Wet** (`FOAM_WET`), as her rooms' foam is (ADR 0494), and its light goes round in it: `FOAM_WHITENS` takes the
   blue out of its shade.
6. **None of it in a film**, nor past 8.5 mm a pixel: from 5 to 10 m off the first try, which reached 18 mm, lost.

## Consequences

- Judged blind against main, two reviewers, 20 pairs: 37 of 40, realism 5.2 of 10 for 4.1. Tiles of 18 and 6 cm then
  stood in it, and both named their size as the worst fault. Half as wide they were judged against that build: 27 of 32,
  4.7 for 4.0, over the closest views only. The two were not judged in one review.
- The sea's pass takes 2.91 ms for 2.64 where foam fills the picture from a metre off, 2.31 for 2.22 over the open sea
  (1920x1080, alone); the pass from in it 2.37 for 2.31.
- Her drowned rooms are the same to the bit from under the water and from over it. With the eye at the face its line
  is level where it arched like a hill: it was reckoned on a sphere round the eye, and is now on the near plane.
- Left, named by both: up close it is still a skin of cells, one matt sheet with no thickness; the water meets her
  plating in a clean line, with no wet band, splash or spray; the line on the eye is a smooth band.
