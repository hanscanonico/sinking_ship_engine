# 0618 — The sea's foam is heaped and white, and ends in tongues

Status: accepted (2026-12-31); revised by 0619 (lace only where it thins), 0630 (a low sun's gold), 0655 (what TAA follows on the sea)

Summary: the sea's foam has heaps and dips told from its own picture (`Foam::stands`), a dip losing the sun before the sky, so far apart that the tonemap keeps them; a high sun's light whitens in it, a low one's gold stays; its picture is read by the pixel's own shape (an anisotropic sampler); her side makes it out to a line that wanders from 2.4 to 8.5 m, where it was cut at 4; TAA looks for the sea where it was before it streamed by her

Changes: revises 0613 and 0616 (how the sea's foam is lit), 0617 (the white of what clings to her and of the spray), 0037 and 0611 (what TAA follows)

## Context

Reviewers of four rounds called her foam one flat, matt, cream sheet. Measured in the picture it was: rgb 194, 185,
175 on average, 96 % of it between 150 and 208, whatever the relief under it.

Two things made it so. Where foam lies whole, its `thick` stands at 1 and nothing else told one place from another. And
the tonemap (AgX) is close to a logarithm there: light half as bright again comes out 12 steps of 255 higher, so shading
that would read on her paint is lost in white.

## Decision

1. **Heaps and dips from the picture itself**: how far it stands over its own mean a hand (0.35 m) and a stride (1.8 m)
   round. A top takes 2.7 times the sun and 1.7 times the sky, a dip 0.24 and 0.62 (`FOAM_TOPS`, `FOAM_DIPS`): more than
   foam is by nature, for what the tonemap takes back. One tint for the dips instead made them yellow-green at dusk.
2. **White by day, gold at dusk**: `FOAM_SUN_WHITENS` takes the sun's colour out of it as the sun climbs. By a fixed share,
   her wash was cold white under a golden side.
3. **By the pixel's shape**: `foam_tap` reads the pictures along both reaches of a pixel. From a deck it shows nothing; at
   a swimmer's eye the foam is 7 % sharper.
4. **A wandering edge** (`SIDE_REACH`, `wakes.wgsl`): what she makes at her side stopped at 4 m, with a sixth of it left, and
   seen along her that was a ruled line.
5. **TAA follows the stream**: a sea pixel is looked for where the water was a frame ago. Edges are 3 % sharper as she
   steams, the same as she lies still.
6. **None of it in a film**: the wakes are told of one by `SeaContactU.told.z`.

## Consequences

- Judged blind against the build before, two reviewers, 16 pairs on four ships by day, dusk and night: 30 of 32, realism
  5.8 of 10 for 5.0. After it only a wider swing of the edge under way was taken out, which showed nothing.
- Timed at the tug's bow at full way, 1920x1080, alone: the sea 3.42 ms for 3.18, the lit pass 4.14 for 3.99, the GPU's
  frame 7.3 for 7.1. The pixel's own shape is about 0.09 ms of it.
- Both then named the lace as the worst fault: cells of one size, like light on a pool's floor. Cells of two sizes with
  strands that snap were judged against this build and drew, 14 of 28, 5.4 for 5.5: a wide cell leaves a lone ribbon on
  clean water. Taken out.
- The film, eight of its sea shots against two runs of the build before: six match one of the two within 8 of 255 but for
  a pixel; her fall and the parting differ from it less than its two runs differ from each other.
- Left, named by both: foam lies flat, with no lip, shadow or churn; close up it is a skin of cells; spray is puffs and
  her waterline a fringe of teeth; the open sea has one size of ripple and no small breakers.
