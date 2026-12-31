# 0628 — The sea's foam near the eye is piled bubbles, and its peaks fall in

Status: accepted (2026-12-31); extended by 0629 (thrown up her plates too); revised by 0631 (its bubbles stand up)

Summary: where a pixel is under 2.5 to 8.5 mm the sea's foam is read from a picture of bubbles of many sizes, most of them a millimetre wide, piled on a sheet that has gathered, creased and torn (`tools/make_sea_froth.py`, `sea_foam::froth`, `froth_at` in `ocean.wgsl`), no longer cells packed wall to wall; a peak of the stirred water that stands 7 to 17 cm over what is round it falls in on itself and whitens (`PEAK_*` in `wakes.wgsl`); foam that only drifts is no longer two pictures blurred into one (`FLOW_TURNS`); in a match only

Changes: revises 0616 and 0621 (its bubbles, their heaps), 0624 (its light and shade near the eye) and 0048 (what of the sea's foam slides); extends 0540 (white heaps fall in)

## Context

Three faults that reviewers of the open sea have named round after round:

- **"Honeycomb", "reptile skin", "fish scale".** Near the eye foam was bubbles packed wall to wall (0616), each a dome. Rules
  laid on that picture (0621's heaps, 0624's holes) did not hide it: a froth is no net of walls.
- **"Smooth cones and domes" beside her plates.** The stirred window rings where waves thrown back by her meet, and a clear
  peak of up to half a metre stood there: only white water fell in (0540).
- **"Soft", "blurred", "like cloud".** Foam slid by the skirt's flow (0048) is two pictures taking turns. All foam within
  some metres of her slid so, also what the window carries by itself, and was the mean of the two. Where the flow fell under
  its least, the picture changed at once: a ruled line across the foam, parallel to her side.

## Decision

1. **A picture of piled bubbles**, 55 cm a side, 1024 texels. Two million and a half points adrift on water that wells and
   turns, as the lace is made (0613), tell how thick the sheet is; some two million spheres 1 to 9 mm wide are strewn on it,
   and the top of them all is kept. It tells how late a place tears, how open to the sky it lies, and how it climbs.
2. **Read three times**: as it is; turned and 2.7 times as wide, or its holes come round in rows; and at 0.29 of its size
   within a pixel of 1.1 mm, where it blurred.
3. **Its own creases shade it near the eye**, no longer the wide lace's soft swells, of which three tenths are left.
4. **A peak falls in** by how far it stands over the mean of eight places half a metre round it, so that a swell does not.
5. **Only the skirt's own foam slides**, and the second picture comes in with the pace of it.

## Consequences

- Two reviewers, 16 moments of 16 scenes picked by a script, on three ships by day and dusk: **31 of 32**, realism 5.5 of 10
  for 4.3, the widest gap since 0614. The bar was 24. They saw notes on earlier rounds and titles of commits, and said
  nothing told them which row was newer.
- **Three builds before it lost**, on other moments of the same scenes, to other reviewers. The peaks with softer cells: 22
  of 32. The peaks and foam no longer averaged: 22. The same taken as drawn, past TAA's filter, as her rooms' froth is
  (0460): 19, for it showed the cells the better (`attempt/sea-foam-crisp`). Where a peak stood, all of them won.
- The last two reviews were of one whole frame and two windows at the film's own size, as 0460 asks for fine detail; the
  first two were of three shrunk frames.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.14 ms for 5.71 and the GPU's frame 10.62 for
  11.32; at the tug's bow 3.72 for 3.98 and 7.59 for 7.84. Two readings, or three close to, take the place of seven and of
  eight noises.
- Pixels jump more from frame to frame, 1 to 29% by scene and 74% at the tug's bow. With the water's motion taken out what is
  left goes with the foam's contrast: 24% less to 9% more.
- 2.9 MB of picture is in the program (`src/pictures/sea_froth.png`, in LFS).
- One look of 25 changed, `steamer-late`, in the foam along her side. The film's eight sea shots equal those of the build
  before: seven to the pixel, `falls` to within 307 pixels, none by more than 8 of 255.
- Left, by both: foam has no body, "a flat sheet with a furry, fibrous grain"; its patches are cut out, white or bare, with no thin
  veil or milky water between; at dusk it is tan as sand; thrown water is fur on the plates.
