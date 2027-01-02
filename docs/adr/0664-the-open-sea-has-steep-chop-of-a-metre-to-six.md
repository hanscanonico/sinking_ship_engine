# 0664 — The open sea has steep chop of a metre to six

Status: accepted (2027-01-02); revised by 0666 (how far down the raise goes)

Summary: between the swell and the fine ripple the open sea has steep waves of 1 to 6 m, up to seven times a real sea's energy at 2.5 m (`CHOP`, `CHOP_LENGTH`); its crests break at a stricter fold, so about as little of it is white as before (`CAP_FOLDS`, `FOAM_BELOW`); what floats rides the 240 largest of them too (`CHOP_RIDDEN`), the processor summing eight waves at once; the film's sea has none

Changes: revises 0033 (the spectrum, how many waves are shared), 0657 (how long its waves are, what breaks)

## Context

The sea was a smooth swell with one fine, even ripple on it. By JONSWAP's spectrum, in a light wind, its waves of 1 to 6 m
leaned only about 3.5° an octave: true to the formula, but seen from a deck there was nothing between the long wave and the
grain, and by night, unlit, the sea was nearly blank.

## Decision

1. **The wind sea's energy is raised round 2.5 m**, `1 + CHOP · exp(-½ octaves²)` with `CHOP` 6. Tried besides: 1.5, 4
   and 8 at 2.5 m, and 6 at 4 m; by the strongest, foam and teal water covered too much. The significant height goes from
   1.15 to 1.28 m, the slope's variance from 0.034 to 0.088; the largest wave is the same.
2. **A crest breaks later**: `CAP_FOLDS` from 0.80 and 0.68 to 0.73 and 0.61, `FOAM_BELOW` from 0.78 to 0.71. By the old ones
   3.5 to 4.1% of the sea was white seen from 45 m up, where it had been 0.3 to 0.9%; now it is 1.0 to 1.1%.
3. **What floats rides the chop**: the waves the processor sums go from 400 to 640 (`SHARED_WAVES`, `MAX_WAVES`). Without the
   chop's largest, a floating thing lay 11 cm rms off the drawn sea; with them 5.3, as the 5.0 before.
4. **They are summed eight at once**, by a sine with no branch (`add`, `sin` in `swell.rs`). One by one, the 640 took
   2.8 ms a frame beside the Titanic, where the spray asks for the sea's height every 1.25 m along both her sides.
5. **The film keeps its sea**: `chop: 0.0` beside `chop_waves: 0` in `filming.rs`.

## Consequences

- **Blind reviews**, two reviewers each, both builds on new scenes of a seed nothing was tuned on, bars set beforehand:
  - 108, item 1 with the old folds, 16 pairs by day and dusk, the bar 24 of 32: **28 of 32**, realism 5.69 for 4.95.
  - 109, the same build, eight pairs by night, the bar 12 of 16: **15 of 16**, 5.62 for 4.81.
  - 110, what is merged, for item 2 came after those: 16 pairs, six at dusk, six by day, four by night, three of
    them from 32 m up, the bar 24 of 32: **29 of 32**, 5.64 for 4.73.
- It costs 0.11 to 0.14 ms of the GPU at the tug's bow at 1920x1080: 6.54 and 6.57 for 6.40 and 6.45 by day, 6.40 and 6.40
  for 6.29 and 6.28 by night.
- It frees the processor: what the spray asks for takes 0.37 ms a frame beside the Titanic for 1.20, and 0.15 by the tug for
  0.46.
- A swimmer by the tug showed as often in both seas, seven of eight moments from her deck. That was with the old folds.
- From frame to frame, over 28 clips of seven ships, the sea changes 12% more, as it has 14% more contrast: 0.25 of it for
  0.26.
- **More of her spray is dropped**, for the sea rises faster up her side and at most 4,800 drops are in the air at once.
  Beside the Titanic, in four spells of 300 steps, 0 to 160 of the 58 to 299 thrown a step found no room before, and now 130
  to 684 of 338 to 941. By the tug none are dropped. Left for a round of its own, on how the water meets her.
- Eight looks change, all with open sea in them.
- **What both of 110 still name**, worst first: the sky's reflection lies in flat grey plates with hard torn edges; the
  ripples are combed into long parallel streaks; whitecaps are small lone patches with no lip, spill or trail; the
  water meets her in an even band; the waves are rounded and too alike.
