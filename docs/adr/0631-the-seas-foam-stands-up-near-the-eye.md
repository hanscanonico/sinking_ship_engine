# 0631 — The sea's foam stands up near the eye

Status: accepted (2026-12-31)

Summary: in a match the eye's ray is marched into the froth's own bubbles near the eye (`froth_struck` in `ocean.wgsl`), 12 mm over and under their mean, so a clump hides what lies behind it; its edge is read where the ray strikes, its grain further down its front (`froth_down`), and some metres off the height falls, more so for lace (`FROTH_FALLS`, `FROTH_FAR`, `FROTH_LOW`)

Changes: revises 0628 (its bubbles were lit but flat)

## Context

- **"Combed fur", "hair".** The fault both reviewers of 0630 named, wherever foam was seen from a hand over the water.
- **What did not cause it**, each taken away alone on one swimmer at dusk: the current that carries foam, its warp, the
  depth of its heaps, TAA's history on the sea (it softens the foam by three tenths, and combs nothing). Nor is the water
  steep there.
- **What did:** a checkerboard laid as the foam is was drawn out the same way. A flat picture seen that low is
  foreshortened, and its round bubbles are strands. The low sun sharpened them, lighting only the slopes that face it.

## Decision

1. **Bubbles have height**, told by how open they lie (green in `sea_froth.png`, no new picture): 14 steps at most, of
   4 mm or more.
2. **The edge stays where the ray strikes, the grain goes down the front.** Read in one place the fronts hung in curtains;
   both moved, the clumps were rags.
3. **It is read as wide as long there**, to 1.6 times: a bubble's face is seen square on.
4. **Farther off it stands less**, and lace least: all as tall, its threads stood up in fingers.

## Consequences

- Two reviewers, 16 moments on six ships by day and at dusk, picked by a script: **32 of 32**, realism 5.5 of 10 for 4.8.
  The bar was 24. Neither was shown a commit's title or a note. The scenes are those tuned on and others, a few frames
  from ones looked at. One said that raised foam is known at a glance, so these are not 32 votes apart.
- **A build before it**, all as tall, had 31 of 32, but both of its reviewers had read the title of 0628 and guessed which
  row was newer. The one pick lost was for the fingers. Blind reviews go to the `Explore` agent since, which is shown
  neither.
- **One slip was mended after it**: where a ray struck nothing its grain was read by the ray before. At most 0.06% of a
  frame's pixels changed by more than 8 levels of 255, in 324 frames of 11 films.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.43 ms for 5.14 and the GPU's frame 10.91 for
  10.69; at the tug's bow the frame is 7.63 for 7.56.
- The 25 looks did not change. The film's eight sea shots equal the build before to the pixel, each in some pair of three
  runs made before the slip was mended; in one run after it five do, and three of the four that vary from run to run are
  a little off. The film never reaches this code.
- Left, by both: foam looks like wool or cloud, of one thickness and with no bubbles seen; its rim near the eye is torn
  paper; thrown water is an even row of spikes; the water between is flat teal by day and speckled at dusk.
