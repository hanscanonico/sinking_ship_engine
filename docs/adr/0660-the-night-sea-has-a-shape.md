# 0660 — The night sea has a shape

Status: accepted (2027-01-02); revised by 0665 (what is turned from the eye)

Summary: in a match at night the sea gives back a little more of the sky it mirrors, next to nothing face on and a quarter of it edge on (`STARLIT` in `ocean.wgsl`), so the swell is read down to the eye, where it was black; and a mirror rougher than `STAR_LOST` shows the Milky Way and no star, for each star in the sea was a white pixel

Changes: revises 0042 (the stars in the sea's mirror)

## Context

At night the water near the eye was 3 of 255 under a sky of 60: a black hole with grain in it from a few metres out. That
is what water does, for it mirrors 2 to 5% of what is over it, and there is no moon, as there was none the night she sank.
But no swell was seen there.

## Decision

1. **A share of the mirrored sky is laid on top of the mirror**, by the square of how edge on the water is seen: 1.5%
   face on, 24% edge on. So it is the waves that shape it, in the sky's own colour. The first try went by that share itself
   and not its square: a grey veil lay over all of it, and the foam sank in it.
2. **The sky alone.** Her lamps and her side are mirrored as before.
3. **It comes in as the sun goes down**, from the horizon to 12° under it. Filmed at 1°, -2°, -5°, -9° and -14°: no jump.
4. **A rough mirror has no stars in a match.** A star is never drawn wider than 0.002 rad, half a cell of their grid, while
   the sea blurs the sky by 0.3 rad. Real water that rough smears one over 20,000 times its area. 0042 kept them as glints,
   for a calm sea. They fade between 0.15 and 0.25 rad, so her panes (0.12) keep theirs.
5. **The intro film is drawn as before.**

## Consequences

- The water near the eye is 7, 11, 18 of 255 beside the ferry, where it was 3, 3, 3, and 6, 9, 14 from 30 m off, where it
  was 3, 4, 6.
- **Blind review 101**, two reviewers, 16 new pairs, all at night, on six ships with a seed nothing was tuned on, the bar of
  24 of 32 set beforehand: **26 of 32**, realism 5.22 for 4.77.
  - Both gave one reason: the swell reads down to the foot of the picture, and main's near water is a black hole. So it is
    one preference, told sixteen times.
  - Both also named its price: foam and lamplight stand out less than from black water. Six picks were lost to that.
- Item 4 came after the review, from its words: "single white pixels dot the surface like dead pixels". The 16 judged
  moments, filmed again, have 4 to 54% fewer lone bright pixels, and are at most 0.1 of a level darker, with 0.1 to 0.65%
  of the pixels below the horizon off by more than 4. They were not judged again.
- **It makes the night faster**: at the tug's bow the whole GPU takes 6.10 and 6.11 ms for 6.48 and 6.51, at 1920x1080,
  `--alone`, both orders, for the sea no longer looks for a star at every pixel. By day it is 6.45 for 6.45.
- From frame to frame the ferry's water changes 3% more, with 1% more contrast: there is now something to see move.
- One look changes, `titanic-night`.
- The sky seen from under the water asks the same function, blurred by up to 0.25 rad: filmed from 3 and 10 m down at night,
  no pixel changes by more than 5 levels.
- A swimmer seen from 20 m is no easier to find: a small dark head by her side, as before.
- **What both still name**, worst first: one fine combed ripple over every wave; foam as a flat grey layer; water that meets
  her on a clean line with a fringe of spikes; her lamps' light as filled patches with abrupt ends.
