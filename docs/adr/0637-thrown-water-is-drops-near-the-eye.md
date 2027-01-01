# 0637 — Thrown water is a crowd of drops near the eye

Status: accepted (2027-01-01)

Summary: in a match water thrown up her plates is read near the eye (`SPLASH_NEAR`, a pixel's reach under 1 to 2 mm) from a picture of its own (`tools/make_sea_drops.py`, `sea_foam::drops`): a crowd of drops in ragged clumps, a sheet where they are packed, then clumps, then single drops, where 0629's ropes joined into a web; its thin parts hide her plates more, as they were brown over them; farther off it stays 0629's, as there drops are speckle and ropes read as torn water

Changes: revises 0634 (near the eye: no longer thin and hardly leant, its picture), extends 0629

## Context

- **"A web of joined threads lying flat on the hull"**, "a cell-noise texture stuck to the plate": the water on her plates
  was the first fault both reviewers named in review 59, and at low sun it was "flames or brown smoke" (62).
- 0629's picture gathers bubbles at the edges of cells, 17 to 90 of them in its 90 cm for the finer ones, so its ropes
  always close into rings of 1 to 5 cm. At 3 m such a ring is a few pixels wide; beside a swimmer it is dozens.
- 0634 drew it clear near the eye so that it was not plaster. Over dark plates at low sun a clear drop is brown.

## Decision

1. **A second picture near the eye**, 90 cm a side as the first. Some 400,000 drops are thrown at it, from 1 to 15 mm across
   as they are drawn, and the large ones stay only in the thick of the clumps. A drop goes about when its clump does, a
   little sooner or later, so a clump frays into drops as the water falls and never into threads.
2. **It takes the place of two readings** of the first picture (the small one and the finest), so no reading is added. Both
   are layers of one texture: her plates bind nearly as many pictures as the engine asks of a card.
3. **Its thinnest is half opaque** (was a fifth), the film between is half as white, and its lumps lean the light in full.
4. **Farther off nothing changes.** The change-over is where 0634 had put its own.
5. A film is drawn as before: it has none of this.

## Consequences

- **Four blind reviews**, two reviewers each, every one against the last build merged. The bar was three picks in four,
  set beforehand:

  | Review | What was tried | Picks | Realism, for the shipped build's |
  |---|---|---|---|
  | 59 | 0629's picture, thrown higher, in bursts | 9 of 32 | 4.45 for 5.05 |
  | 60 | Drops at every distance | 22 of 32 | 5.00 for 4.50 |
  | 61 | Drops drawn out upward, at every distance | 12 of 32 | 4.61 for 4.75 |
  | 62 | Review 60's drops near the eye only | **25 of 28** | **5.21 for 4.43** |

  Told apart by distance, review 60's drops had won 21 of 24 from the water and 1 of 8 from 2 to 4 m off: hence this.
- Review 62 had 14 pairs, not 16: the script found no more unseen moments where the builds differ. Four were of swims filmed
  for it, by the tug, the barque and the ferry, and no swim by the last two had been looked at in this round. By day it
  won 12 picks of 14, at dusk 13 of 14.
- The one scene lost by both is the tug's by day, where the softer, mistier foot of the old one was liked better.
- No reviewer was told which build was newer, and none could say. All saw the names of two folders.
- No cost found. Timed alone, 1920x1080: with a swimmer's eye the GPU's frame is 11.46, 11.33 and 11.55 ms for 11.34, 11.48
  and 11.58, in three rounds; at the tug's bow 8.09 for 8.05. The first round had the lit pass at 6.01 for 5.31, and the
  two after it, run in the other order, at 5.42 for 5.51 and 5.54 for 5.72.
- None of the 25 looks changed, and the film's eight sea shots equal 0636's to the pixel.
- On her plates pixels jump from frame to frame by as much as they did, 0.4% less to 11% more by scene; the most is by the
  steamer at dusk with the eye a hand from her side.
- 3.2 MB more of picture is in the program (`src/pictures/sea_drops.png`, in LFS), and 5.6 MB more on the card.
- Left, by both: its drops are still nearly of one size and matt, "popcorn", some square; no mist hangs about them; it stands
  as a flat curtain, and the sea meets her at a hard, clean line with no churn at its foot.
