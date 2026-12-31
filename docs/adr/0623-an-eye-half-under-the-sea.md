# 0623 — An eye half under the sea sees water on glass, and bubbles beaten down

Status: accepted (2026-12-31)

Summary: where the sea cuts the lens its line is curved through the eight places it is looked for, laps up the glass by up to 4 mm, and is thin and dark with a broken bright thread (`glass_line`, `sea_lined` in `under_sea.wgsl`); under white water plumes of bubbles hang and hide what is past them (`bubbles_seen`); the foam on her plates thins to lace going down as it does going up

Changes: revises 0615 and 0616 (the line on the eye, the water by her), 0622 (how the hem ends)

## Context

Both reviewers of 0622 named the same two faults of a swimmer's half-under view:

- "A thick, smooth, pale tube, nearly straight and with visible kinks." The line is looked for at eight places over the
  screen, and they were joined by straight strokes; and it never lapped, as her rooms' water does.
- "The white under the surface is still paint on the hull, ending in a smooth, airbrushed curve", where a wash drives a
  cloud of bubbles down, clear of the plates. The water under heavy foam was as clear as an aquarium.

## Decision

1. **A curve through the eight places** (Catmull-Rom), not strokes between them.
2. **It laps up the glass and never down**: under the cut the frame holds nothing to show, as the near plane opens the sea
   there. A place it has climbed to shows what lies as far under the cut, and more, as a meniscus turns its picture over.
3. **Thin and dark**, a millimetre either side and uneven, with a bright thread on its lip only in places.
4. **Plumes of bubbles** where the water over them is white, by her wash or the wakes on it: twelve looks along the ray
   within 5 m, almost at fixed places, since looks taken anywhere along the way made a blur. Their noise is solid: flat,
   it was drawn out in streaks like smoke. They rise 9 cm a second, and there is none against the eye.
5. **The hem on her plates** thins downward by the same rule as upward, and is gone at 16 cm.

## Consequences

- Judged against the build before, two reviewers, 16 moments picked beforehand as those where the two builds differ by
  0.4% of the picture or more, on four ships by day and dusk: **32 of 32**, realism 5.2 of 10 for 4.2. The bar was 24.
  Seven moments are of the freighter and the tug, first filmed once it was tuned; the plumes' noise was then made solid
  by what the freighter's showed.
- They were not wholly blind: both saw among the last commits "Foam on her plates ends under the sea", and said that it
  hints the rows with the torn hem are newer.
- Timed with an eye half under by the freighter, 1920x1080, alone, twice each: the pass 1.45 ms for 1.03, the GPU's frame
  7.60 for 7.56. With the eye out of the sea the pass is not drawn.
- The film: five of eight sea shots equal an older run to the pixel. Three fell a step of its clock later than any older
  run kept, as the build of 0621 once did, by the same counts; smoke and a boat's rail move with them.
- A fault from before stays: where the drawn sea bends sharply between two of the eight places, for a moment a flat pale
  wedge shows beside the line.
- Left, by both: the plumes read as smoke, with no single bubble seen, and lie over the hands; foam close to is soft and
  shows cells; what clings to her is one tone; the sea's face from below is a smooth grey sheet.
