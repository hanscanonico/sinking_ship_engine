# 0437 — What floats in the film lies on the sea as it is drawn

Status: accepted (2026-12-24)

Summary: intro film's small things afloat ride every wave the sea is drawn with, the short ones too (`Spectrum::fine`, `Swell::height_with`, a boat's `afloat`), at the frame's own time; the foam washed about boats, ice and wreckage goes with the sea's height, so a calm has next to none; an oar turns in its rowlock (`hung` told in the boat's space)

Changes: extends 0420 (the film's sea), revises 0179 (the foam washed about what stands in the sea, in a calm)

## Context

The film ends on a flower laid on the water, seen from half a metre. Three faults showed there that no
ship had shown. The processor knew only the waves over 37 m of patch, which are all a hull feels: in
the film's calm the waves seen are of the two finer patches, 2.7 m long and 2 cm high, so the flower
stood in the air and under the water by turns. It was also laid by the sea of the frame before. And
the foam drawn about anything standing in the sea did not ask how high that sea was: a boat at rest on
a mirror sat in a ring of surf.

## Decision

- **The short waves too, where a shot has something small afloat.** `Spectrum::fine` keeps the 4,800
  largest waves of the two finer patches; under them what is left is less than 2 mm (a test holds the
  sum to the drawn heights). They are summed only for a shot whose boat has `afloat`, the metres across
  it that it leans by: 1,200 left 5.5 mm, which is seen beside a flower.
- **One second for all of it.** The frame's time is set before the film's eye is, and the boats are
  placed once a frame for the eye, its lamps, its people and its props (`Intro::boats`).
- **Wash by the sea's height**: none under 0.1 m of significant height, whole from 0.55 m. A match's
  sea is 0.6 m and over, so nothing of a match's changes.

## Consequences

- 4,800 waves for a few points cost 0.1 ms, in the two shots that ask for it.
- A thing under 30 cm wants `rocks: [0, …]`: the heave a lifeboat is given lifts it clear of the sea.
