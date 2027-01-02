# 0655 — The sea seen from her decks keeps its short waves

Status: accepted (2027-01-02); revised by 0656 (how the sea is filtered)

Summary: the sea from above reads its slopes by each pixel's own shape (`leans_by_shape` in `ocean.wgsl`, an anisotropic sampler), where it read them by the pixel's longest reach both ways; it writes how far each place of it moved by its waves (`Seen::moved`), so that TAA follows them and remembers it longer (`TAA_SEA_KEEP` 0.8); waves a few pixels long, which TAA softens, lean more (`LEANS_MORE`); and foam goes with the water it lies on, where it slid over it down the wind and her wash stood off it by its waves; from a deck the sea was combed like hair; the intro film keeps the sea it was judged by; a mesh three times finer was tried and not to be seen

Changes: extends 0037 (the sea from above writes its own motion); revises 0618 (what TAA follows on the sea); revises 0654 (the sea from above followed the camera and the stream alone)

## Context

- A bot's match through the game's own camera shows the sea mostly from her decks, 5 to 20 m up, from the middle distance
  to the horizon. The rounds before this one looked from in the water, or from low by her bow.
- One blind reviewer of ten such frames marked them 4 to 6.5 of 10, and named first "smeared pale streaks, like combed
  hair", where a real sea has short-crested waves of 1 to 5 m.
- The waves are there: the variance of the slopes in each octave from 1 to 30 m is within about 10% of a measured sea's
  (Elfouhaily's, at 7.5 m/s), but for those of 6 to 11 m.
- They were lost in the drawing, twice. From a deck a pixel reaches many times further along the look than across it, and
  the slopes were read at a mip as wide as the long way in both, so only waves that run far to either side were left. Then
  TAA averaged what was left: a still of one moment has a contrast of 18 in the middle of the picture, the same sea as it
  moves 12.

## Decision

1. **Slopes by the pixel's own shape**, all three cascades, with the sampler the foam has. What is given to roughness goes
   by the short way too, but for a share of the long one (`CROSSING_KEPT`).
2. **The sea from above writes its motion**, in a pass of its own, from the waves of the frame before (ADR 0654), the stream
   and her wash. TAA reads it as any item's and keeps 0.8 of what it had, not 0.6.
3. **Waves under about five pixels lean 0.7 more** than they do, by what a read five times as wide leaves out. TAA takes
   about that much back.
4. **Foam goes with its water.** Its picture slid down the wind at 0.4 m/s over the water it lay on (`FOAM_DRIFT`), and her
   wash was laid by where the water is drawn, not where it rests, so each wave slid it to and fro. No motion told that.
5. **The intro film keeps its sea**: the old read, the drift, the camera's motion and the shorter memory, by `air.eye.w` and
   `TaaFrame::sea_went`.

## Consequences

- Three blind reviews against the build of ADR 0654, two reviewers each, on new moments picked by difference alone, the bar
  of 24 of 32 set beforehand. All three are told, as each changed what came after:
  - 87, with the finer mesh: **32 of 32**, realism 5.81 for 4.78.
  - 88, without it: **28 of 32**, 5.64 for 4.92. Both reviewers found foam near the eye torn and scratched, and were right.
  - 89, this: **30 of 32**, 5.61 for 5.00. The view that lost 88 wins both its picks.
- **The finer mesh is not built.** Cells of a third the size, drawn in sectors with those out of sight left out, cost 1.2 ms
  more from a deck and 2.0 ms more for a swimmer, and the sea looked the same without: a contrast of 12.7, 16.2 and 11.9
  far, in the middle and near with it, 12.4, 16.2 and 11.9 on the old mesh.
- **How to find what moves untold**: have TAA keep 0.9 of its history and never correct it. What is told right stays crisp,
  and what is not trails, as far and the way it is off. So was the foam's drift found, after three guesses had changed
  nothing. Foam from the rail kept 27% more of its detail without it, in that build.
- By that same measure, telling TAA how deep the foam was struck gained under 1%, and the sea's motion read at each pixel
  rather than at its nearest neighbour under 1% in foam and lost 1% on open water. Neither is in.
- Her wash laid where its water rests keeps 1.4% more where it fills the picture, along her side, and 1.4% less by her bow.
  It stays for the threads beside her, which smeared into streaks without it.
- **The cost**, at 1920x1080, `--alone`, four runs of each in both orders: the sea's pass from a deck 2.72 to 2.94 ms
  (the frame 5.75 to 6.08), a swimmer's 6.13 to 6.33 ms (11.77 to 11.99).
- **It moves a little more from frame to frame**: with each block of 12 pixels matched to where it went, 13% more change is
  left over 36 scenes, for 8% more contrast, 0.280 of it where it was 0.268. Nobody named a flicker.
- **The film is drawn as before**, and the looks that show the open sea are taken anew: eight of the 25.
- **What both reviewers of 89 still name**: foam a flat decal with no body; ripples combed one way; glints an even, dull
  grit, where the sea before had brighter ones; whitecaps on swells that do not break; brown water under a low sun; hardly
  any water thrown at her side.
