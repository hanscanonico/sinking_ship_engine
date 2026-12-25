# 0527 — Her hair waves, and stands clear of what it lies on

Status: accepted (2026-12-25); revised by 0536, 0557

Summary: intro film's women's hair (`film_hair.py`): pinned up it lies in waves (`Waves`, `WAVES`), its line feathered, with curls before the ears and at the nape (`tendrils`); soaked, its strands stand off a brow by more than a grieving brow lifts (`OVER_HERS`), a hank lies over the collar and the lifebelt's boards and goes with them (`off_her_collar`, `off_her_clothes`), and what grows at the nape ends at the collar's edge; skin under a sheet of hair is darkened by the sheet's area and not by how many corners it has (`SHEET_ROOTS`, `areas` in `figure_shading.rs`), in a match too

Changes: extends 0502 (soaked hair in hanks), extends 0431 (skin dark where hair stands), extends 0400 (hair in locks)

## Context

Seen close, her pinned-up hair was a smooth cap with a cut edge, and reviewers marked hair lowest of all her features.
Soaked, it had marks nobody could name: pencil scratches on her brow and a patch of black strokes on her white collar.
Both were hair going through what it lay on, and only once she moved: at rest every strand was clear.

## Decision

- **Pinned-up hair waves** every 36 mm, by 1.5 mm, each lock a little out of step with its neighbour, over a finer sheet;
  its line is thin strips that grow out of the skin, and a few curls hang free.
- **What lies on a face that moves stands off it by more than the move**: 2.0 to 3.4 mm over a brow that lifts 0.8.
- **A hank goes with what it lies on.** Near the collar it takes the collar's bones, as it takes the neck's near the neck.
  It is hung over the blouse worn under a lifebelt, whose collar stands further out than the plain one's.
- **One lock crosses her brow.** A lock rooted along her line that runs out over bare skin is laid as its neighbour is
  (`off_her_brow`): alone and near level it was a scratch.
- **Nothing grows into a collar.** Locks rooted at the nape stop at its edge. Kept inside, they came through as she turned.
- **Feet by the square metre.** A sheet under locks stands for 140,000 hairs to a square metre wherever its corners are. By
  the corner, a finer sheet drew a brown band round her brow.

## Consequences

- Hair is judged posed: `held` and `barred` turn her head furthest. At rest it shows none of this.
- To grow it anew, begin from the `.blend` before it was dressed: what is there is left alone.
