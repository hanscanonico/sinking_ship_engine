# 0625 — Water full of air is lit by its ripples

Status: accepted (2026-12-31); revised by 0632 (darker near the eye)

Summary: the pale water between the sea's foam takes the sun by the way it leans (`AIRED_LEANS` in `ocean.wgsl`), no longer by the sun's height alone, which made it one flat turquoise; near the eye beaten water ripples more than the calm (`STIRRED`), not less; in a match only

Changes: revises 0619 (its bubbles' clouds, a finer size of them) and 0624 (the water in its holes)

## Context

Since foam near the eye opens in holes (0624), more of the water under it is seen, and both of its reviewers named that
water among the worst faults: "flat, milky teal paint with no ripples, reflections or depth", said one.

Looked at from above, the sea mirrors next to nothing: what is seen is the light come back from the air beaten into it. That
light was asked of the sun's height, a number that is the same for the whole sea, so no wave or ripple showed in it.

## Decision

1. **The light in it goes by the lean of its face**, 2.2 times as strongly as a matt surface would, between 0.15 and 1.45 of
   what level water gets. Water full of bubbles scatters just under its skin, so its ripples do show in it; the strength is
   by eye. The upper bound is for a low sun: with none, dark holes at dusk turned bottle green.
2. **Beaten water ripples more near the eye**, 1.6 of the calm sea's fine ripples; it had as little as half of them, as if
   smoothed.
3. **A third, finer size of bubbles' clouds**, 2 cm.

## Consequences

- Two reviewers, 16 moments, one from each scene where the builds differ by 0.4% of the picture or more, on four ships by
  day and dusk: **30 of 32**, realism 5.3 of 10 for 4.7, the most in the wash seen from above. They saw the branch's name
  and notes on earlier rounds, and said nothing told them which row was newer. One added that it is one difference seen 16
  times, not 16 votes; both called the pairs at dusk near ties.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.60 ms for 5.53 and the GPU's frame 11.30 for
  11.18; at the tug's bow 3.93 for 3.87 and 7.82 for 7.69.
- From frame to frame its pixels jump up to 7% more, most by the trawler's side from low down: ripples go by where there
  was one tone.
- No look changed. The film's eight sea shots equal a run of the build before to the pixel; three only at the second try, as
  each run falls on its own instants.
- Left: the clouds are of one teal and one scale, not whiter just under fresh foam; what is thrown up her plates is still
  one flat tone.
