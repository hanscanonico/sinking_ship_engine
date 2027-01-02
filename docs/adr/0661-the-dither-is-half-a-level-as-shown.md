# 0661 — The dither is half a level as shown

Status: accepted (2027-01-02)

Summary: the tonemap's dither is sized by the sRGB target's curve (`linear_to_a_level` in `tonemap.wgsl`), half a level as it is shown; laid on linear light, as it was, it came out at up to 6 levels near black, new in every frame, and every night sea and dark room was grainy with it

Changes: revises 0037 (its dither, item 17)

## Context

Two reviewers of the night sea called the water near the eye "murky and noisy" and "only grain". By measure a pixel there
differed from its neighbours by 34% of its own brightness, where by day it was 6%. It was new in each frame (correlation
with the next: 0.01), alike in all three colours, and the same with and without 0660.

The dither was half of 1/255 either way, added to linear light. The target is sRGB, whose curve is 12.9 times as steep at
black: half a level became 6. In the night's sky, at 73 of 255, it was still twice what was meant.

## Decision

1. **The dither is scaled by how much linear light a step of the curve takes**, at each colour's own brightness. So it is
   half a level either way everywhere, which is what hides a band of one level.
2. **For the whole picture, the intro film too.** It is a mend, not a look: the film's grain is `PostFx::grain`, as before.

## Consequences

- At night the water near the eye differs from pixel to pixel by 1.77 levels where it did by 4.26, and is as bright: 12.5 of
  255. What is left is ripples. By day it is 2.42 for 2.73.
- True black is black. Half the noise there was cut off at 0, so black came out at 1.6 on average.
- **Blind review 102**, two reviewers, 16 new pairs, all at night, six ships, a seed nothing was tuned on, the bar of 24 of
  32 set beforehand: **32 of 32**, realism 5.44 for 4.84.
  - Both found the grain by themselves in every pair, and nothing else. Both said it is one preference, told sixteen times,
    and that one pair was all but a tie.
  - The scenes were ranked by pixels more than 6 levels off at full size, from the horizon down. The usual measure shrinks
    the picture first, and saw no difference at all. One scene of a bare deck gave way to the next in rank.
- No band was seen in the darkest looks, brightened, nor in the film's night sky, brightened five times.
- The film is the same picture with less noise: two shots filmed by both builds (`looms`, `parting`) have 2.02 levels of it
  in their dark for 3.33, and 1.06 for 2.42. Its faint stars were drowned in it. No other shot was filmed.
- It costs nothing that could be measured: 6.10 and 6.12 ms of the GPU for 6.07 and 6.11, at night, in both orders.
- One look changes, `titanic-boats`, by one pixel over the threshold. The build before this one was already 24 levels off
  that baseline at most, from the clouds of 0658; this adds 6 at most.
- **What both still name**, worst first: her lamps' light as matt tan patches with abrupt edges; a ripple of one size over
  smooth swells, with no chop of half a metre to a few metres between; foam as a flat layer; the clean line where water
  meets her, with stiff blue blades for a splash.
