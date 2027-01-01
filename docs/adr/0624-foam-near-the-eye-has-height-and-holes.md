# 0624 — Foam near the eye has height, and holes

Status: accepted (2026-12-31); revised by 0625 (the water in its holes), 0628 (its light and shade near the eye), 0638 (its holes at her foot); revised by 0640 (the face it stands on, and how high where that bends)

Summary: the sea's foam stands 6 to 10 cm over the water, and the eye's ray goes on into it until it strikes a heap (`foam_sunk` in `ocean.wgsl`), so that one hides the dip behind it; where it is thick near the eye it opens in holes a hand to a metre wide (`opened`), for whole over some metres it was a dune; in a match only

Changes: revises 0616 and 0621 (the sea's foam near the eye), 0619 (its heaps, her wash whole under way)

## Context

Reviewers of the last rounds kept naming foam close to the eye among the worst faults, often first: "a soft, blurred film
with smeared streaks", said one, and another "stretched into long soft streaks down the wave faces". What the streaks were
not, each tried or painted first:

- The picture is not pulled down a steep face: squares of 10 cm painted on the water stay nearly square there, and foam
  laid by length along the face (three patches blended) changed next to nothing.
- It is not TAA: with none of the sea's history kept, the streaks stay.
- It is drawn out along her (`WAY_DRAWN`, `CLUMPS_DRAWN`) by little: without, a low view is as streaked.

It is the low eye. Flat foam 16 cm wide, seen at 10 degrees, is 3 cm high on the glass. Real froth stands up.

## Decision

1. **The ray strikes the foam** where it has height: 6.5 cm by the eye with heaps 7 cm wide and more, 10 cm and 4.5 cm past
   there, none from a pixel of 6 cm. At most 8 steps, and no heap is told finer than a step, or the ray leaps over it.
2. **Lace lies flat**: as deep as a heap, its threads stood up in teeth, at dusk like flames.
3. **What is finer than a heap is laid down its front** (`foam_down`), or it hung there in curtains; the heap itself is not,
   or it came off its own height. None of it where the face is looked at square on: a front has no "down" there, and the
   foam turned round that point in a whorl.
4. **Thick foam opens near the eye**, up to a pixel of 1.4 cm, on three sizes of noise. Painted, its cover was 1 for metres
   round a swimmer: with no hole in it, it was a dune whatever its relief. The ray goes through it as if whole.

## Consequences

- The first build, with height and no holes, got **21 of 32** under the bar of 24, and was not kept. Its reviewers' close
  views showed the dune. The one with holes was shown to two others on 16 other moments, picked beforehand as those where
  the two builds differ by 0.4% of the picture or more, on four ships by day and dusk: **27 of 32**, realism 5.3 of 10
  for 4.9. No reviewer reported being told which row was newer; all saw the branch's name and notes on earlier rounds.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.68 ms for 5.12 and the GPU's frame 11.24 for
  10.65; at the tug's bow 3.90 for 3.71 and 7.80 for 7.57. Fewer steps saved nothing.
- From frame to frame its pixels jump 2% less to 10% more, by scene: most by the steamer's bow from a swimmer's eye, where
  dark holes go by in what was one sheet.
- Two looks changed and were accepted, `tug-deck` (0.25%) and `steamer-late` (0.03%), both only in her wash. The film's eight
  sea shots equal an older run to the pixel.
- Lost by both: beside the tug a hole opens against her plates, where the wash should be whitest.
- Left: the water in the holes is flat, milky and without ripples; what is thrown up her plates is one flat tone; near the
  eye the foam is soft, with cells of one size in places.
