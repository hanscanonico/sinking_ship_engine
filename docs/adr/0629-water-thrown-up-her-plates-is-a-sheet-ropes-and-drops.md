# 0629 — Water thrown up her plates is a sheet, ropes and drops

Status: accepted (2026-12-31); revised by 0634 (near the eye: small, thin and hardly leant)

Summary: in a match the water that clings to her plating is read from a picture of its own (`tools/make_sea_splash.py`, `sea_foam::splash`, `clings` in `sea_wash.wgsl`): the froth's piled bubbles (0628) on a sheet drawn out into ropes, with drops that flew off it; as the water drops, the thin of the sheet goes first, then its ropes, the drops last, and a film stays between them; it stands on her plates, leans their light by its own climbs, and is read again wider and, a hand from the eye, finer

Changes: revises 0617 and 0626 (what clings is no longer noise, its runs are gone); extends 0628

## Context

Both reviewers of 0628's build named the water on her plates among what most kept it from passing for footage: "a fringe of
fur", "a streaky mat with no ropes, drops or mist". It was fourteen noises, bent and stretched, cut by a threshold that rises
over the sea (0617), with threads that ran down over it (0626). Tuned in round after round, it was still tufts, and its
runs were pale bars that hung on the plates from nowhere.

## Decision

1. **A picture**, 90 cm a side, 1024 texels. The bubbles adrift that tell how thick the sheet lies gather in cells 1.9 times
   as tall as wide, so it parts into ropes; bubbles are piled on it as on the froth. Some sixteen thousand drops are then
   strewn in flocks, most told as later to go than the sheet round them, and later at the middle than at the rim, so that
   each shrinks round.
2. **One threshold** by how high over the sea a place is, for the height the water is thrown there (0617's, unchanged). Where
   it has just passed, a rope is thin and her plate shows through; low down a film lies between the ropes.
3. **It stands on her**, in her hull's own measure, and across her transom from side to side: by her length alone it was
   drawn out into bars there. Read by the shape of the pixel, as the sea's foam is, through one sampler for both.
4. **Its climbs lean the light**, no longer a height asked of the pixels beside.
5. Films keep their own.

## Consequences

- Two reviewers, 16 moments of 16 scenes picked by a script where the builds differ most, on four ships by day and
  dusk: **31 of 32**, realism 5.2 of 10 for 3.95. The bar was 24. Each row was one whole frame and two windows at the film's
  own size. Both saw notes on earlier rounds and titles of commits; one said they could guess
  that the crisp row was the newer, the other that nothing told them.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the lit pass is 6.57 ms for 6.57 and the GPU's frame 10.55 for
  10.57; at the tug's bow 4.50 for 4.46 and 7.52 for 7.48. Two readings, or three close to, take the place of the noises.
- On her plates pixels jump from frame to frame by as much as they did, 5% less to 9% more by scene; against its contrast it
  is 1 to 10% steadier in six scenes of seven, and 6% less steady with the eye a hand from the steamer's side.
- 3.2 MB of picture is in the program (`src/pictures/sea_splash.png`, in LFS).
- None of the 25 looks changed. The film's eight sea shots equal those of the build before to the pixel; where a run differs,
  two runs of one build do as well.
- Left, by both: near the eye its drops are opaque lumps of one size, "popcorn" and "plaster", with no glint and no thin
  water light comes through; it stands as an even fence all along her, where a sea strikes in bursts with gaps between; it
  has no mist and no depth, and it meets the sea at a clean edge.
