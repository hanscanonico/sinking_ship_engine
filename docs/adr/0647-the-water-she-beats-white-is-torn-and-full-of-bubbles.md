# 0647 — The water she beats white is torn and full of bubbles

Status: accepted (2027-01-01); extended by 0650 (bubbles on her plates, near the eye); revised by 0652 (the single bubbles); revised by 0654 (what TAA follows with the eye in the sea)

Summary: the cloud of bubbles seen from in the sea is torn by the bubbles' picture (`cloud_grain`, `CLOUD_TEARS` in `under_sea.wgsl`), read on the plane its sheets lie along, flat under the sea's face; its billows are shaded by what lies over them and lit by the sun where she does not stand before it; single bubbles rise out of it in swarms (`bubbles_risen`); and TAA follows the sea's face seen from below, whose depth the pass tells it in the picture's alpha, below 0 (`taa.wgsl`), where it followed the sky behind

Changes: revises 0615 (how the cloud of bubbles is drawn); extends 0037 (what TAA follows with the eye in the sea)

## Context

- Every blind reviewer since ADR 0642 called the cloud along her side smoke, fog or cotton: three sizes of soft noise, lit
  the same all over.
- A thin double line ran along foam seen from below, and foam seen along the face was combed. The pass that draws that
  face runs before TAA and writes colour alone, so that TAA took each pixel's motion from what lies behind it, most often
  the sky.

## Decision

1. **The bubbles' picture tears the cloud**, its thickness and where its noise is read, and the noise is read on a tilted
   lattice. The finest of its three noises is gone for it.
2. **That picture lies on the sheets the cloud is looked for in.** They are as many parts of the way to what the look ends
   at, so that under the sea's face they lie flat. Read on upright planes there, it was rays from the horizon.
3. **What lies over a billow shades it**, by one more look 0.2 m up. The sun lights it through her shadow's map.
4. **Single bubbles rise from it**, one to a cell as the motes are, where the water is beaten white and in swarms.
5. **TAA follows the face.** The pass writes the face's depth into alpha as a number below 0, and
   `motion_at` takes the camera's and the stream's motion at that depth. Only an eye in the sea reads it: films write alphas
   of their own.
6. **The cloud's own dither is a quarter of what it was.** Where the view turns onto water not seen the frame before, TAA has
   nothing to average, and it stood there as a halftone.
7. **Nothing is looked up where even a whole billow would not be seen**, nor past where the cloud is shut.

## Consequences

- Blind reviews, two reviewers each, against the build of ADR 0645, on moments picked by difference alone, the bar of 24
  of 32 set beforehand. Review 77, as first made: 21 of 32, realism 5.16 for 4.95, and not merged. Both named streaks like
  a curtain (2), bricks (the noise's own lattice) and specks on the glass (as many bubbles everywhere, all of one size).
  Review 78, on other footage, with those mended: 29 of 32, 5.42 for 4.48.
- Review 78 judged a build whose `resolve` read the face's depth itself. That way the film's shots, which never read it,
  were rounded otherwise, by up to 10 levels of 255. It is read in `motion_at` now: six of the eight shots compared are the
  same in every pixel, and the other two differ by no more than the build before can from itself.
- The sea from in it is as it was judged: in four of the review's scenes, each at one moment, at most 0.01% of the pixels
  are more than 8 levels off that build, where that build is 8 to 38% off the one before it.
- Cost, at 1920x1080 with the GPU to itself, in both orders: the pass for an eye in the sea goes from 6.24 to 6.59 ms. A
  swimmer's eye over the water costs the same.
- Seen from in the water the picture changes 6.6% more from frame to frame on average, 32% at most: what is sharper moves
  more.
- Still named by both: the line where the sea meets her hull glows and is toothed; the cloud's strokes are of one size; it
  is dust where water would send blue-green back; foam from below is cut out flat.
