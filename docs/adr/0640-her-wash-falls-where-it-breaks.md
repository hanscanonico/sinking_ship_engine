# 0640 — Her wash falls where it breaks, and foam stands on its true face

Status: accepted (2027-01-01)

Summary: in a match water her way heaps up past a slope of 0.42 falls toward the water round it, whole at 0.84, and whitens by the height it loses (`spills`, `BREAKS_FALLS`, `FALLS_FOAM` in `wakes.wgsl`), where it only whitened and stood in walls of 60 degrees; the foam's heaps near the eye stand on the face of the sea and of her wash together (`face_slope` in `ocean.wgsl`), and are lower where that face bends (`folds_along`, `FOAM_FOLD`), where they were drawn up into see-through columns

Changes: extends 0167 (what breaks falls); extends 0540 (what is too steep falls, holes too); revises 0624 (the face it stands on, and how high where that bends)

## Context

- **Foam like fur, or a painted waterfall.** Nearly every review of the sea names foam combed down steep faces. Painted in
  squares of 10 cm, the near faces off the ferry were steeper than 60 degrees and the squares several times too long.
- **Her wash made the walls.** Without it every face filmed was under a slope of 0.5. In its window a wave past a slope of
  0.42 was said to break, but that only made foam. White heaps fell in (0540); holes, up to 0.55 m deep, did not.
- **See-through columns stood in the foam** where the water bends, in the build before this one too. The heaps near the eye
  move the foam's picture by the eye's slant over the face. Where the face bends the slant turns back from pixel to
  pixel; where it turns back as fast as the picture goes on, the picture stands still, and that is a column.
- **That face left her wash out**: it was the sea's two longer cascades alone.

## Decision

1. **What is too steep falls.** Each texel of the window trades height with the four next to it and eight half a metre off,
   link by link, by how far each link is past 0.42. What one loses the other gains. Both steps' heights move alike, so
   that it falls and is not thrown.
2. **By links, not by the slope across.** By that slope the tip of a cone is flat, and the sea stood in shark's teeth.
3. **It whitens by what it loses**, 3 for each metre, as it is no longer steep for long.
4. **The heaps stand on the face of the sea and of her wash**, the wash as its mean over 30 cm.
5. **They are as low as keeps the picture from being drawn back by more than 0.3 of its own way**, by how the slant
   changes 5 cm on, along the screen's two axes. Asked of the next pixel instead, it was speckled. It is asked only as
   far off as heaps are drawn.
6. **A film has the sea it had.**

## Consequences

- Blind, two reviewers against the last build merged: 24 of 32 picks, the bar of 24 set beforehand, realism 5.27 for 4.81.
  It passed on the bar and no more.
- Before that the falling alone had lost, 16 of 32: it laid bare the columns at the steamer's bow, which both reviewers saw.
- Lost with both: the tug's side by day, where foam on the smooth dome nearest the eye has small upright teeth.
- The sea stands lower at a swimmer's lens, so more of it is seen over and less of it from under.
- One look of 25 changed: the foam along the tug's side, seen from her towing deck.
- Tried and lost: heaps solid on their sides (a white blanket), heaps lowered by the slant alone (more columns, elsewhere).
- It costs about 0.1 ms of the GPU at the tug's bow, timed alone at 1920x1080 against the last build: 8.72, 8.27, 8.14 and
  8.14 ms a frame for 8.32, 8.14, 8.08 and 8.10. With a swimmer's eye none was found: 11.99 and 11.58 for 12.00 and 11.55.
- The film is the same but for rounding: in one shot 4,273 of its 921,600 pixels differ, nearly all by a level or two.
