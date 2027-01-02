# 0658 — A low sun's gold stays on the clouds' edges, and the dusk sea is blue

Status: accepted (2027-01-02)

Summary: a low sun crosses more of each cloud, up to five times what it does from overhead (`cloud_slant` in `common.wgsl`), in the clouds drawn and in the ones the sea and her panes mirror; so at dusk the clouds' bases are slate, lit by the sky, and gold stays on their edges, where every base was tan; the sea, which at dusk is nearly all mirror, is navy and no longer brown

Changes: revises 0078 (how the walked clouds are lit), 0175 (the clouds' light)

## Context

Every review of the sea at dusk called it mud: flat khaki faces over near-black brown. Painted by one ingredient at a time:

- By day the water's own colour carries it (13, 39, 50 near the eye, of 255). At dusk that is nearly black (14, 21, 30), and
  what is seen is the mirror.
- What it mirrors overhead was tan: the clouds' bases, at 144, 113, 93. The gold came through them as if the sun stood
  overhead. The flat layer weighed the cloud upright, and the walked clouds look 560 m sunward at most, which is enough
  for a sun at 38° and not for one at 4°.

## Decision

1. **One function tells how much more cloud a low sun crosses**, and both models of the clouds ask it: 0.6 over the sine
   of its height, from 1 to 5. At the afternoon's 38° it is 1, so the day is as it was. At dusk's 4° it is 5.
2. **It multiplies the cloud toward the sun**, not the cloud there itself. A face open to the sun keeps its gold.
3. **It goes back to 1 as the sun sets**, between 1° over the horizon and 1° under it. The light then comes from under the
   clouds, and their bases glow red; with the slant kept they stayed mauve.
4. **The intro film keeps its clouds**: its shots were framed on them.

## Consequences

- A base at dusk is 101, 94, 101 where it was 144, 113, 93, and the sea near the eye 19, 25, 36 where it was 21, 23, 30.
- **Blind review 96**, two reviewers, 16 new pairs, all at dusk, on six ships with a seed nothing was tuned on, the bar of
  24 of 32 set beforehand: **32 of 32**, realism 5.69 for 4.81.
  - Both said that waves and foam are alike in every pair and that they chose the bluer row each time: one preference, told
    sixteen times, not sixteen findings.
  - They saw the frame from the horizon down alone. A first layout was thrown away before anyone judged it: its windows are
    cut where the picture changes most, and that was the sky.
- Item 3 came after the review. The moments it was judged on, filmed again on one of its six ships, are the same to the last
  pixel: there the sun stands higher.
- It costs nothing that shows: the whole GPU 6.29 and 6.30 ms for 6.26 and 6.29, at 1920x1080, `--alone`, both orders, by
  day.
- One look changes, `titanic-dusk`.
- I first changed the flat layer alone, and the sea mirrored a sky that was not there. A cloud is lit in two places.
- The air's own yellow over the horizon is left: its constants are measured ones, and the sea is right to mirror it.
- **What both still name**, worst first: crests that mirror the sky in flat, hard-edged olive plates, which the brown had
  hidden; ripples combed one way; foam that is a flat decal; water that meets her side as a comb of teeth or a pasted strip.
