# 0634 — Water thrown up her is fine by the eye, and meets the sea

Status: accepted (2027-01-01); revised by 0636 (how far off her the sea is churned at her foot); revised by 0637 (near the eye it is drops, and no longer thin)

Summary: in a match water thrown up her plates is drawn small, thin and hardly leant near the eye (`SPLASH_NEAR`, a pixel's reach under 1 to 2 mm; `SPLASH_SMALL`), never bare there, and higher where the sea 0.9 m off her stands higher than at her (`strikes` in `clings`, `sea_wash.wgsl`); farther off it is 0629's as it was; at any distance her plates are told the sea's height with her wash carried along by the waves' sideways shift (`came` in `sea_wetness`), as they were not, so its foam hung 10 to 20 cm over the sea; and the sea is churned white at her foot (`CHURNED`, `ocean.wgsl`)

Changes: revises 0629 (near the eye) and 0617 (the height her plates are told)

## Context

- **"Plaster", "popcorn", "an even fence", "a knife-cut line".** Reviewers of every round since 0629 put the water against
  her side among the worst faults.
- **A strip of foam over the sea.** Her plates were painted by how high over the sea they were told they are: at the drawn
  waterline they read up to 16 cm too low, in places more. The sea's mesh takes a point at rest, lifts it by her wash there
  and shifts it sideways with the waves (`vs` in `ocean.wgsl`); her plates stepped back along that shift for the waves and
  not for the wash. The view from under the sea (`drawn_high`) had it right.
- **The "knife cut" is often no waterline.** Painted by how far off her the sea is, its edge by the tug and the steamer was
  the top of a swell 0.2 to 1.4 m off her plates, which hides where they meet.

## Decision

1. **Her wash is asked for where the water came from**, as the waves are.
2. **Near the eye**: the picture two thirds as large, its thin parts let her through, its dips paler and its climbs leaning
   the light 0.4 as far. The water is lower and never bare, and thrown up to 28 cm higher where a swell is about to strike.
3. **Farther off it stays as it was.** The border is measured: painted by the pixel's reach, the scenes that won with the
   fine water had it under 1 mm, and those that lost at 1.5 to 6 mm. There it was an even net, "lace" or "frost".
4. **The sea is churned at her foot**, some 0.9 m wide by the mean and ragged, wherever her wash is white.
5. Films keep their own.

## Consequences

- Two reviewers, 16 moments on five ships by day and at dusk, picked by a script: **30 of 32**, realism 4.9 of 10 for 4.1.
  The bar was 24. Neither was shown a commit's title or a note. Both kept the old one in the same scene, by the steamer's
  bow. It is the **third review of this work**, and the two before it did not pass:
  - tall bursts with bare gaps between them, 11 of 32: a gap shows the cut line, and a tall burst is plaster close up
    (`attempt/thrown-in-bursts`);
  - the fine water at every distance, 18 of 32: nine scenes won by both, seven lost by both (`attempt/thrown-finer`).
    The border in the third decision was drawn from those scenes, so the last review left their moments out; the ships and
    the cameras are the same.
- **Tried and left out**: a mist painted on her plates (fogged glass, black rims round the drops: it must hang in the air);
  her wash read as coarsely as the sea's mesh has it (nothing to see).
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.64 ms for 5.56 and the GPU's frame 11.21 for
  11.08; at the tug's bow 3.91 for 3.88 and 7.84 for 7.76.
- From frame to frame the lower half of the picture jumps from 7.5% less to 1.5% more by clip, and 7.5% more in one, a
  swimmer looking down beside her, where there is more water thrown.
- One of the 25 looks changed, the Titanic with her crowd, by 159 pixels along her waterline: accepted. The film's eight
  sea shots equal those of the build before to the pixel, each in some pair of runs; two runs of one build differ too, most
  when another job shares the processor.
- The swell 0.9 m off her is read without the step back along the waves' shift: it only says how high to throw.
- Left, by both: thrown water is a flat sheet on her, with no depth, no arc and no mist, and its drops are of one size and
  some of them square; at a low sun its thin parts turn brown; the splash still stops at a clean line in places; a few metres
  off it is an even fence of spikes; foam on the sea like cotton wool.
