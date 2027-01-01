# 0644 — Foam overhead is lit from behind

Status: accepted (2027-01-01); revised by 0645 (how much its thinnest hides, and the sun in her shadow); revised by 0651 (how the foam from below is lit, near the eye)

Summary: seen from in the sea, foam lets through less light the thicker it lies (`FOAM_STOPS` in `under_sea.wgsl`), the sun's too and most of it toward the sun (`FOAM_GLOWS`), turns sea green as it thickens, and is half seen through at its thinnest (`FOAM_VEILS`), where it was one even pale tone; what is drawn in the frame is seen through the face and mirrored in it by the waves and a fifth of the ripples (`SEEN_RIPPLED`), and the mirror takes four looks, the bright ones weighing less (`solid_round`), so that her side bends in one piece and is no crumbs; the finest cascade leans the face by its whole slope, not by 0.55 of it

Changes: revises 0642 (how the foam from below is lit); revises 0643 (by what the drawn is seen through the face); revises 0615 (how far the finest cascade bends it)

## Context

- Both blind reviewers of ADR 0642 and of 0643 named it: foam from below was lit as if from above, a white decal. Real foam
  overhead has the light behind it: a film of it glows, a heap of it is dark.
- It took its light from the sky alone. The sun was left out.
- Her side seen through the face, and mirrored in it, fell into crumbs: each pixel looked where its own ripple sent it.

## Decision

1. **Light goes through foam by its thickness**: 1 / (1 + 30 t^1.5), t how far the picture stands over its edge there.
2. **The sun's too**, a quarter of it any way and the rest about the way it went on.
3. **Water takes its red by how thick it is**, so that a heap is sea green and no grey.
4. **What the frame has drawn is looked for by the calm waves**, in the mirror as through the face. The sky, which is
   worked out and not looked for, keeps every ripple.
5. **The finest cascade leans the face whole.** It had 0.55 of its slope because the window's edge broke into flakes, and
   that edge was six steps (0643).

## Consequences

- Blind, two reviewers against the last build merged, 16 unseen pairs each time, the bar of 24 of 32 set beforehand:
  - 31 of 32, realism 4.92 for 4.31, without the mirror's four looks; both named rows of square dots;
  - 32 of 32, realism 5.27 for 4.48, on other footage, with them. That is what is merged.
- One of them wrote that the two looks come back from pair to pair, so that its picks are not sixteen votes.
- The dots were the foam along her plates, squeezed under a pixel in the mirror. They were taken for looks that missed
  twice, and found by painting each case in a colour. Pixels that stand out went from 74.5 to 62.0 in 10,000.
- No cost was found: the pass takes 6.21 and 6.25 ms for 6.26 and 6.26 with the eye under the sea, alone at 1920x1080.
- The 25 looks and the film are the same.
- Not mended here: the sun lights foam from below in her shadow too; an even pale rim runs round each hole; within a
  hand of the eye the foam has no single bubbles.
