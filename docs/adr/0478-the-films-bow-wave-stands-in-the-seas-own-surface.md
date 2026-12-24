# 0478 — The film's bow wave stands in the sea's own surface

Status: accepted (2026-12-24)

Summary: abaft the water simulated at her stem the film's sea raises her bow wave itself (`bow_wave` in `ocean.wgsl`): three crests falling away from her side, each lower than the one ahead of it, white from the lip back over a dark face, lace between them and her, its foam torn in streaks that go aft with the water; only where a shot tells her stem's water; the eyes of `bow` and `looms` raised to see it

Changes: revises 0420 (her waterline's skirt was all the sea she threw aside)

## Context

The simulated water at her stem (0420) ends 24 m aft, and from there on a liner at 22 knots went through a sea that
took no notice of her but for a line of foam along her plates. Reviewers of the fifth cut wrote that she stood in
the sea and did not go through it.

## Decision

- `bow_wave` gives a height and foam in her own space, so the wave stands still beside her while the sea's waves, its
  foam and its grain go by. The vertices are raised by the height, and the pixels take their lean from it at the
  width of a pixel.
- Three crests start 26 m apart along her and fall away from her side by 17 cm a metre: 1.2 m high at the first, each
  after it 0.6 of that, and lower as they widen. A crest is steep to the sea she has not crossed and long behind.
- Foam starts at the lip and lies back over the crest, not on its face, for a face seen against the light is dark
  glass. What tears it is noise read where the *water* is, drawn out along her: foam that hung in her space
  looked painted on.
- A wave 1.2 m high is ten pixels from an eye at the water's own height. `bow` and `looms` look down on it from 3 to
  5 m.

## Consequences

- A match is drawn as before: nothing tells it a stem's water.
- `stem.pour` was packed again for the raised eyes.
