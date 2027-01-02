# 0662 — Her glow on the sea is a row of lamps

Status: accepted (2027-01-02); revised by 0663 (what shapes a lamp's glint, how many are summed)

Summary: in a match what the sea mirrors of a lit ship's long glow is a row of lamps, one every 9 m of her and no two alike (`lamps_glint` in `ocean.wgsl`), by the narrow highlight the sun's glitter has; each ripple throws back a small bright streak, in a broken path under each lamp, where one even line 8 m wide lay as a flat tan sheet

Changes: revises 0042 (her long glow's glint), 0168 (her lights on the sea)

## Context

Both reviewers of 0661 put her lamps' light first or fourth among what gave the water away: "matte tan paint or cloth, in
broad, evenly lit patches with abrupt edges". Taking her lights off the sea one at a time told whose it was. Without her
single lamps, or without her mirrored side, the patch stayed; without her long glow it was gone.

That glow is one line of even light as long as she is, 8 m wide, spread by all of the sea's roughness. So every ripple under
her gave back the same tan, and its brightest was 130 to 150 of 255. The sun had the same fault until 0656.

## Decision

1. **A lamp every 9 m, 0.4 m wide, from 0.35 to 1.65 as strong as the mean**, and the four nearest the mirrored ray summed.
   Each has its own path of light, with dark water between.
2. **The narrow highlight of 0656** on each ripple, so it is the ripple that shapes the glint.
3. **No sparks, as the sun has.** With them the light by the ferry, seen steeply, was strewn in even round dots, "gold
   confetti". Without them each glint is a short streak that follows its ripple.
4. **Each lamp has its place along her**, and fades over 2 m as the sea takes that end of her line. Shared out over what is
   left of her, all would move each time their number changed: for one centimetre of her gone under, the light at one place
   changed by 1.4 lamps, worked out on a 45 m line. Now it is 0.005.
5. **None on foam**, from half cover up: foam is no mirror. What her glow lights of it, and of the water itself, is as it
   was.
6. **The intro film keeps its line**, and so does what her rooms' mirrors see of the sea.

## Consequences

- **Blind review 105**, of what is merged: two reviewers, 16 new pairs at night, six ships and the Titanic, a seed nothing
  was tuned on, the bar of 24 of 32 set beforehand: **28 of 32**, realism 5.89 for 4.70. The Titanic's two scenes were in it
  by rule, with the 14 others that differ most.
  - The four lost are two scenes by the ferry, where glints lie among torn foam "like confetti". Both reviewers called them
    close.
- Two reviews came before it, each of an earlier build and on its own new pairs, with the same bar:
  - 103, with sparks and lamps shared out evenly: 27 of 32, 5.84 for 4.47, all five lost by the ferry. So the sparks went.
  - 104, without sparks: 32 of 32, 5.94 for 4.08. It was changed after that for items 4 and 5, and so judged again.
- It costs 0.07 to 0.10 ms of the GPU at the tug's bow, at night: 6.17 and 6.19 for 6.07 and 6.12, in both orders.
- From frame to frame the lamplit sea changes 20% more, with 9% more contrast: glints come and go, as the sheet did not.
- From 190 m off the Titanic the lower half of the picture is 12% darker, 57.5 for 65.6: dark water shows between her lamps.
- The film is the same in every pixel: `parting` in four runs of four, and `looms` in the one outcome both builds had.
- One look changes, `titanic-night`.
- **What both still name**, worst first: glints of one size and brightness, where real ones run from points to long joined
  ribbons; foam as a flat layer; the clean line where water meets her; light that stops abruptly, as at the Titanic's end.
