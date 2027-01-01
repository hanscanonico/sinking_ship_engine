# 0653 — From below the sea's face mirrors her shadow

Status: accepted (2027-01-01)

Summary: the waves from below mirror the water under them with her shadow in it: of the sun's light down there they show the share she lets by along the mirrored look (`lit_along` in `under_sea.wgsl`, 6 looks and the shadow's edge found between two of them by halving, `LIT_HALVES`), where they mirrored water in full sun everywhere and hung over her shaded side as a green ceiling on blue water; the sun's shafts are not mirrored, tried and lost

Changes: revises 0615 (what the waves mirror beside the window)

## Context

- Both reviewers of ADR 0652 named the line where the face meets the water: a ruled seam, with the shafts starting on it.
- Beside the window the face mirrored the deep as if the sun lay on all of it. The water under it is marched through her
  shadow, so on her shaded side the face was green or teal and the water blue, and they met in a break of colour.

## Decision

1. **The face shows the share of the sun's light that she lets by along the mirrored look**, told for each colour by how
   far it reaches, by the waves' lean and not the ripples'.
2. **Her shadow's edge is found, not guessed.** Six looks each in light or in shade left a weave of dots along it. Where
   two differ, four halvings find the edge, and the dither covers what is left.
3. **No shafts in what it mirrors.** The march through the shafts was let run on past the face first. It took the seam
   away too, but the shafts lay on the face as stains and green veins that followed no wave, and the march's dither as a
   mesh.

## Consequences

- Blind review 82, of the version with the shafts mirrored, against the build of ADR 0652: **lost, 15 of 32**, realism
  5.05 for 5.25. It won where her shadow lies on the face and lost where the shafts do. It is kept on the branch
  `attempt/face-mirrors-shafts`.
- Blind review 83, of this one, two reviewers, on new moments picked by difference alone, the bar of 24 of 32 set
  beforehand: **29 of 32**, realism 5.64 for 4.89. By day and at dusk, on five of the six ships filmed: the trawler
  differed in no scene. All sixteen pairs are from a ship's shaded side, the only one that changes.
- Two of the three lost are of one scene, the tug at dusk, and the third is of the tug too: where the edge of her shadow
  crosses the face, it is green on one side and blue on the other. The water under it is so as well.
- The dither's dots on the face, as the energy of the finest checker in the films: 4% more than before in the scenes of
  review 83, and 2% in those of review 82, where the version that lost had 11% more.
- Grain measured in plain water alone had called that version clean: measure it where the change is drawn.
- After that review the four other looks for her shadow in the shader were made one function (`sun_by_her`). On the judged
  films the mean is the same to 0.001 of a level, and at most 0.25% of a frame's pixels move by more than 4 levels.
- Cost, at 1920x1080 with the GPU to itself, four runs of each in both orders: the pass for an eye in the sea goes from
  7.02 to 7.33 ms. A swimmer's eye over the water costs the same: 11.74 ms a frame before, 11.76 after.
- Still named by both: the sky through the face is flat, hard-edged cut-outs; foam from below is pale paint with no
  plumes under it; the face beside the window is smeared, with no sharp facets; the wash along her side is a streaky
  haze; the motes are all of one size.
