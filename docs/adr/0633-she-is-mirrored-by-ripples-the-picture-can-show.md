# 0633 — She is mirrored by ripples the picture can show

Status: accepted (2026-12-31); revised by 0635 (its looks go aside too, and her worked-out side is checked against the picture); revised by 0659 (how far its looks reach, a ray that misses her, how the share is believed)

Summary: in a match what stands over the sea is mirrored by a face of its own (`mirror` in `ocean.wgsl`), of the waves and the ripples four pixels wide or more (`MIRROR_WIDE`), and no ray is thrown by chance any more; the finer ripples spread what it met up and down, and it is believed by how much of that lands on her (`spread_over`); by the drawn ripples each pixel met another part of her, and she was mirrored in crumbs of orange and black at dusk and of white and blue by day

Changes: revises 0613 (a mirrored hull thrown by the ripples too fine to draw) and 0632 (its share of that near the eye)

## Context

- **"Sand", "crumbs", "noise".** Reviewers of 0631 and 0632 put her mirrored side at dusk among the worst faults.
- **What did not cause it.** Painted by what became of each ray, nearly all beside her found her: none was missed. Four
  rays a pixel took off a tenth of the grain.
- **What did**, each taken away alone on the barque at dusk: the ripples hardly wider than a pixel, first, and the throw,
  second. One pixel mirrored her lit band, the next her dark plates, and one sample of either is noise.
- The throw had been put in (0613) to hide facets with hard rims, which those same ripples made.

## Decision

1. **A face for the mirror alone**: the finest cascade and the near ripples read at a level four times as wide. The sun, the
   sky and the light in the water keep the whole of them.
2. **No throw in a match.** The film keeps its own, four rays a pixel.
3. **Seven looks up and down from what the ray met**, as far as the slopes left out lean (`SPREAD_STEP`). They are of one
   trace: only the depth and the colour are read again.
4. **It is believed by the share of them that land on her** (`SPREAD_LANDS`), so she fades by her edges.
5. **Her plain side behind it** (`hull_mirrored`, where the screen does not show her) is met by the same face.

## Consequences

- Two reviewers, 16 moments on five ships by day and at dusk, picked by a script: **30 of 32**, realism 5.4 of 10 for 4.2.
  The bar was 24. Neither was shown a commit's title or a note; one said the old grain is known from pair to pair, so these
  are not 32 votes apart. Four of the moments are from 40 m off, a view no round before was judged on: without them it is
  22 of 24.
- **A build before it**, without the third and fourth, had 31 of 32 and was not shipped: the looks showed what no reviewer
  had been given. From over the Titanic by day the sea was full of dark and orange flecks, and by the steamer of thin
  rings. A ray that slips behind her outline was believed for a pixel or two, and the throw had hidden it.
- The grain where the barque is mirrored is down by 22% and 26%, in the two places measured.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.60 ms for 5.64 and the GPU's frame 11.11 for
  11.10; at the tug's bow 3.86 for 3.81 and 7.69 for 7.64.
- From frame to frame the lower half of the picture jumps 9 to 23% less where the ferry is seen from afar, and from 6% less
  to 1% more in the other 58 clips.
- Five of the 25 looks changed, all of her from outside, by 0.01 to 0.56% of their pixels and only where the sea mirrors
  her: accepted. Of the film's eight sea shots seven equal the build of 0630 to the pixel; in `looms` 21 pixels of 921,600
  are up to 2 levels off in every run. The film's rays and faces are told as before, so rounding is likely, not proved.
- Left, by both, and first now: what is mirrored lies in flat patches of one colour with hard edges, where a real sea shreds
  it and lets it fade; a few small rings by the steamer. Then foam like fleece, and thrown water in a row of spikes.
