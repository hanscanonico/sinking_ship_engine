# 0622 — Foam on her plates ends under the sea

Status: accepted (2026-12-31); revised by 0623 (how it ends), 0626 (how far it stands off her); revised by 0650 (for an eye in the sea it ends at the face)

Summary: the foam that clings to her plating ends 16 cm under the sea (`CLINGS_UNDER` in `sea_wash.wgsl`), where it had no lower end and painted her white to her keel, seen from over the water as flat turquoise and at dusk as a green glow; and it stands off her by 4 mm at most (`clung_leans` in `pbr.wgsl`), so that the sun and her lamps shade it

Changes: revises 0617 and 0621 (the hem that clings to her)

## Context

Reviewers had named it without knowing what it was: "clear turquoise windows", "marbled dark veins", "a swimming pool's
wall", "emerald patches that nothing in that light explains". It was taken here for the water's own colour.

An eye half under the sea showed what it was. `clings` asks how far over the sea a point of her is, and took everything
under it as nought: whole foam, wherever the water by her was white, down to her keel. The veins were its tears.

## Decision

1. **It ends**: whole to 4 cm under the sea, gone at 16. The sea as drawn and as her plates reckon it differ by less.
2. **It has thickness.** Its whiteness is a height, 4 mm where it is whole, whose slopes come from the pixel's neighbours.
   They are held under half: at 12 mm and as steep as it is torn, it was hammered metal.
3. **Nothing is laid in its place.** What is seen between the foam is the sea's own water over her dark plates.

## Consequences

- Judged against the build before, two reviewers, 16 moments picked beforehand as those where the two builds differ by
  0.4% of the picture or more, eight of them from views or scenes it was not tuned on: **32 of 32**, realism 5.1 of 10 for
  4.0. The bar was 24. As one said, it is one difference seen sixteen times, and no sixteen votes.
- Neither was told by anything outside the pictures which build was which.
- Timed at a swimmer's eye, 1920x1080, alone, twice each: the GPU's frame 10.38 ms for 10.49, which is no difference.
- One look changes, `steamer-late`: 42 pixels, a green patch by her side that is dark water now.
- The film: each of eight sea shots equals an older run, to within 22 pixels (over 8 of 255).
- `attempt/wash-plume`, milky water round her wash, lost while this fault stood: it may be worth another look.
- Left, by both: foam close to is soft, with cells stamped on it; what clings to her has one tone, and at dusk looks like
  flames; the line where the sea cuts the lens is a thick, pale tube with kinks; the white under the sea is paint on her
  plates where it should be a cloud of bubbles standing off them; the sea by her is a smooth dome.
