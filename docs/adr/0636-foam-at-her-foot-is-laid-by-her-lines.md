# 0636 — The foam at her foot is laid by her lines

Status: accepted (2027-01-01); revised by 0638 (by her lines alone, against her plates too)

Summary: in a match the sea churned white at her foot (`CHURNED`, `ocean.wgsl`) is measured from her side at the water's own height (`off_her`, `sea_contact.wgsl`), which the shader is told at 32 heights from keel to sheer for each of her 32 stations (`HullAfloat::sides`, `HULL_HEIGHTS`), and by her plates as the picture shows them only within 0.3 to 0.8 m of her; measured to the plane of whatever plate was seen behind the water, the foam ended along ruled lines

Changes: revises 0634 (how far off her the sea is churned at her foot), extends 0048 (what the shader is told of her)

## Context

- **Foam cut with a ruler.** By the ferry's bow a strip of foam with two straight, parallel edges lay on the water, and
  a second later the whole sheet beside her ended along one straight line for metres. Two reviewers, looking at
  something else, named "straight-sided rectangular cut-outs" and "straight-cut foam blocks".
- **Found by painting** the foam with one ingredient at a time, in builds thrown away: the wake's foam, her skirt and the
  wave crests were smooth there, and only the line 0634 had added was cut.
- **What caused it.** That line took the distance to the plane of the plate seen behind each pixel of water. The plane of a
  plate at the turn of her bilge, metres down, runs on up past the surface, so the water there counted as against her;
  and where nothing was seen behind, past the edge of her underwater hull, the foam stopped dead.
- **Her lines as told were no help**: `half_breadth` is her widest from the waterline half way up to her sheer, so by a
  flared bow it stands outside her.

## Decision

1. **The shader is told her half breadth at 32 heights** for each station, evenly from keel to sheer. Sixteen were too few:
   on the Titanic they stand 1.5 m apart, and her counter was told a metre wrong.
2. **The churned foam is laid by that**, at the height the water stands at, whatever is seen behind it. Over her sheer it
   counts how high the water stands over her too: sideways only, the sea over her drowned deck was all white at her foot
   (2.5% of the picture, the steamer late in her sinking; 0.1% now).
3. **Against her plates it still goes by the picture**, for her lines run straight from one station to the next. From 0.3 to
   0.8 m off her the one gives way to the other.
4. **A film is drawn as before**: this line of foam was never in one.

## Consequences

- Both cuts are gone by the ferry's bow. In the other scenes filmed at most 1.1% of the picture's pixels change by more
  than 20 of 255 (1.6% by the ferry).
- **Not put to blind reviewers**: it mends a fault in a few places, and the 16 moments they are shown would mostly be alike.
- A test holds what is told to her hull as built, within 2 m of the waterline on seven ships. It found that the table read
  nothing at her very keel and told half of her flat floor there.
- Timed alone, 1920x1080: with a swimmer's eye the sea's pass is 5.81 ms for 5.72 and the GPU's frame 11.52 for 11.27; at
  the tug's bow 4.15 for 4.02 and 8.05 for 7.95. The table is 4 KB more in one uniform.
- Two of the 25 looks changed, by 5 and 24 pixels along her waterline: accepted.
- The film: of its eight sea shots seven are equal to the last build's to the pixel in some pair of runs, and the eighth
  differs by 390 pixels, none by more than 8 of 255. Runs of one build differ by more than that.
- Left: the thin line of foam about ice, boats and wreckage (`WASH`) still goes by the plane of what is seen behind.
