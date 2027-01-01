# 0650 — From in the sea her side wears bubbles, not icing

Status: accepted (2027-01-01)

Summary: for an eye in the open sea the water thrown up her plates ends at the sea's face (`clings` in `sea_wash.wgsl`), where it hung 16 cm under it as a bright strip with teeth; near the eye, bubbles torn by the froth's picture rub along her plates under the face (`bubbles_rub` in `under_sea.wgsl`); `sea_contact` holds where the eye is (`told.w`, `wind.zw`), so that the plates ask the sea's height there as it is drawn, her wash on it (`drawn_high`, now in `sea_wash.wgsl`)

Changes: revises 0622 (how the foam that clings ends under the sea, for an eye in it); extends 0647 (bubbles on her plates)

## Context

- Both reviewers of ADR 0647 named a glowing, toothed line where the sea meets her hull, seen from below.
- It was the foam `clings` paints on her. That ends 16 cm under the sea (ADR 0622), and it is a picture of water thrown up
  and running down, lit as if in the air. Left out in a throwaway build, the line went.

## Decision

1. **For an eye in the sea it ends at the face.** That eases in from 10 to 6 cm over the sea, before the lens goes under.
   As the eye sinks 10 cm it ends up to 12 cm higher still: the face by the plates' sum and the face drawn are not one.
2. **The eye's height over the sea is asked of the sea as drawn.** Told from the processor's waves, which leave out the water
   she heaps up by her side, a swimmer on that water was taken for one in it, and her side stood bare at the waterline.
3. **Within 3.5 m bubbles rub along her plates**, down to 60 cm where the water is beaten white, torn by the froth's
   picture, half clear, and in her shadow where she casts one. The cloud of ADR 0647 is thin by the eye on purpose, and left
   her bare there. They lie on her side by her own shape (`hull_out`, which `hull_meets` reads too), and only on her.

## Consequences

- Blind review 79, two reviewers, against the build of ADR 0647, on moments picked by difference alone, the bar of 24 of 32
  set beforehand: 30 of 32, realism 5.39 for 4.17. Both lost picks were the one view from over the water, for
  the bare side of 2.
- That was mended after the review. At the moments of the other 15 pairs at most 0.02% of the pixels are more than 8 levels
  off the build that was judged; in the swimmers' scenes, from over the water, at most 0.24% are more than 8 levels off the
  build before this.
- The first scenes filmed for the review were thrown away: at 194 s she hardly goes, and two of six pairs were out of step.
  The share of a frame that must differ for a pair to count was lowered from 0.4 to 0.1%, before any was looked at.
- Opaque and as wide as the foam, the bubbles were peeling paint; with the plate's slope taken from the depth beside it, her
  outline and the swimmer's hands had black rims.
- Cost, at 1920x1080 with the GPU to itself, in both orders: the pass for an eye in the sea goes from 6.63 to 6.66 ms;
  whole frames there read 0.2 to 0.3 ms more, within what they swing. A swimmer's eye over the water costs the same.
- Still named by both: foam from below is cut out flat; the cloud on her is a smeared picture with no volume; the face from
  below breaks into streaks and slabs; the specks are rings of one size.
