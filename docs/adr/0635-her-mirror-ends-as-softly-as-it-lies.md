# 0635 — Her mirror ends as softly as it lies

Status: accepted (2027-01-01); revised by 0659 (how much of her worked-out side stands in)

Summary: in a match the seven looks that stand in for the ripples too fine for the mirror go aside as well as up and down (`spread_of` in `ocean.wgsl`), by no less than a least width near what is mirrored (`SPREAD_LEAST`, `SPREAD_FLAT`, `SPREAD_BY`); and her worked-out side, which stands in where the screen does not show her, is taken only where the picture does not show that nothing stands there (`borne_out`); by the looks up and down alone her upright end was a cut, and her worked-out side ran on past her bow

Changes: revises 0633 (its looks went up and down only, and it took her worked-out side on trust)

## Context

- **"Reflections end in a hard torn brown edge", "a brown patch with a torn, cut-out edge".** Three of the last six
  reports, all on thrown water that was not merged, named it among the worst that is left. 0633 had left it.
- **What caused it**, by builds thrown away, on the barque at dusk: without her worked-out side (`hull_mirrored`) the
  patch by her bow was gone, and without the screen's mirror it stayed. It is made from her lines, and went on where the
  screen shows the sky.
- **The screen's mirror was cut too**: its looks lay one over another, so an upright edge was as sharp as on glass.

## Decision

1. **The looks go aside too**, each of the seven by another step. Water leant across the look turns the ray aside by the
   sine of the look's height, so far off it is hardly any.
2. **Near what is mirrored they are never closer than a least width**: by the eye hardly any ripple is left out, and the
   looks fell on one spot. It fades from 10 to 40 m, for at 300 m it was wider than the iceberg.
3. **Her worked-out side is checked against the picture** by the same looks. Where the picture shows nothing, or something
   well behind, she does not stand there. What is hidden or off the picture is not held against it.
4. **The film is drawn as before**: seven of its eight sea shots are equal to the pixel in some pair of runs, and the eighth
   differs by 90 pixels, none by more than 8 of 255. Runs of one build differ by more than that.

## Consequences

- Two blind reviewers, 16 moments on five ships at dusk, by day and from 40 m, picked by a script among those not looked
  at: **25 of 32**, realism 5.5 of 10 for 5.2. The bar, set beforehand, was 24. Neither was shown a commit's title or a
  note. The pairs differ by 0.4 to 1.7% of the picture, and they called four and six of theirs near ties, so this is a
  small gain and not a sure one. Rings by her side, brown patches in clear water and holes torn in her mirror were named
  in the rows of the old build.
- **Where it gains nothing**: from 40 m the picks were 3 of 6, and one reviewer saw comb-like streaks by the ferry's
  bow in the new rows. Of the trawler from ahead it was 1 of 2, for the new mirror still ends in a straight or stepped edge.
- **A build before it** lost the mirror of an iceberg 300 m off, by a least width at every distance. The looks showed it,
  before any reviewer.
- Timed alone, 1920x1080: with a swimmer's eye the sea's pass is 5.80 ms for 5.65 and the GPU's frame 11.41 for 11.23; at
  the tug's bow 4.02 for 3.89 and 7.93 for 7.83.
- From frame to frame the lower half of the picture jumps from 1.2% less to 3.0% more, the most where the ferry is seen
  from 40 m.
- Five of the 25 looks changed, all of her from outside and only where the sea mirrors her or the ice: accepted.
- Left: speckle in an orange mirror at dusk, that edge under a bow from ahead, thin outlines by the steamer from above.
