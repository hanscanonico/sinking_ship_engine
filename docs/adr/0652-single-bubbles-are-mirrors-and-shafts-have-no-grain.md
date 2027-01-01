# 0652 — Single bubbles are little mirrors, and the sun's shafts lose their grain

Status: accepted (2027-01-01)

Summary: for an eye in the open sea each single bubble is 0.6 to 3.5 mm half across whatever its distance (`RISEN_WIDE` in `under_sea.wgsl`), a mirror by its rim with the sky in its top, the dark in its foot and the sun in it (`RISEN_GLINT`), blurred by the eye (`RISEN_BLURS`), where all were one pale ring; each look along the sun's shafts takes the light of all the sea it stands for, in two halves (`gathered`), so that 10 do what 14 did with half the grain; a heap of foam from below fades where the look only brushes it (`TIP_WIDE`), and where it is struck is told along the line between two looks

Changes: revises 0615 (how the shafts are looked for); revises 0647 (the single bubbles); revises 0651 (a heap's outline, where it is struck)

## Context

- Both reviewers of ADR 0651 named a hard, dark-lined cut where a heap of foam ends, a woven grain over the water, and
  single bubbles that are pale rings of one size, like stickers; both reviewers of ADR 0650 had named the rings as well.
- A bubble was as wide as its cell, and a cell as its distance, so near or far it took as many pixels; and some were cut
  square by their cell.
- The grain is the shafts' dither: without it the grain was gone, and false slabs of light stood in its place.

## Decision

1. **A bubble has a size in metres and is shaded as what it is**: past 49 degrees it throws all light back. Near the eye
   it is out of focus, and lit by the sky first: by the sun alone it was an orange ball at dusk.
2. **A look at the shafts is averaged along its stretch of sea, never across it**, by the sampler, which goes no longer
   than 8 to 1 (`FOAM_LONGEST`): asked for more it blurred the shafts sideways. Two halves, each turned to light before
   they are added, keep the finer shafts.
3. **A heap fades by how deep the look dips into it at most.** That is nothing at its outline and grows inward. Faded by
   how thick it is behind where it is struck, the thin foam went and the cuts stayed.
4. **Where a heap is struck is told along the line between the last two looks.** By halving alone, lines 0.6 mm apart
   ran over every wide heap like a map's.

## Consequences

- Blind review 81, two reviewers, against the build of ADR 0651, on moments picked by difference alone, the bar of 24 of
  32 set beforehand: 32 of 32, realism 5.48 for 4.75. Six ships, by day and at dusk.
- Without the bubbles only 8 of 36 scenes differed by the 0.4% a pair needs, so that version was not sent to review. Of
  the scenes filmed for this one, one was thrown away: the two builds were out of step in it.
- Against shafts looked for 224 times, in stills, where the dither stands still: the grain goes from 4.5 to 2.9 levels,
  and the shafts' broad shape is a little farther off, 1.3 levels for 0.8. In the films plain water has 13% less grain.
- Cost, at 1920x1080 with the GPU to itself, in both orders: the pass for an eye in the sea goes from 6.86 to 7.05 ms.
  A swimmer's eye over the water costs the same: 11.74 ms a frame before, 11.79 after.
- More light through the foam's thin edges, and less through its thick, was tried and dropped: it was only darker.
- Still named by both: foam from below is a pale cut-out with no plumes under it; the churn by her side is a grey,
  streaky haze; the face meets the water in a ruled line, and the shafts start on it; the sky through the face is
  hard-edged patches.