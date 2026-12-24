# 0477 — A flood's front tumbles

Status: accepted (2026-12-24); revised by 0482 (finer near the eye); revised by 0484 (it is foam to its edge); extended by 0498 (it runs on in tongues)

Summary: Where a flood runs fast over a dry floor its edge throws low drops and froth that go on with it, in places a pace apart (`front`, `lobe`, `FRONT_*` in `flood_spray.rs`), and heaves its ripples up (`FRONT_HEAVES` in `ripples.wgsl`); 29 of 32 blind, in two places

Changes: extends 0470 (a flood's front brings its froth) and 0331 (drops at walls)

## Context

Reviewers say of every front that it "has no body": a sheet slid over the planks, with no lip, no tumbling water
and no drops ahead of it.

## Decision

- A column is a front's where its water runs at 0.5 to 1.2 m/s and over, a bank stands behind it, and one of the
  next two columns its way is dry; a wall between them, with a dry room beyond, makes none.
- What it throws goes at 1.8 times its water, the pace its edge was measured at (0470), and rises some 10 cm.
- Even along the edge it was a roll of snow: it tumbles in lobes, other ones as it runs on.
- A flood that creeps throws nothing: the squash court's shows a few drops while it is quick, then none.

## How it was judged

Blind, two new reviewers, 16 pairs each against main, windows on fast fronts in two places: 29 of 32 (14 and 15),
realism 5.8 to 4.7. At the first place all 16; at the second, where it slows and comes close, 13 of 16. The test
for a wall came after, and changes nothing in those films.

Fewer flakes near the eye and a slower throw (1.45) were tried after it for the faults below: the spray fell
back off the edge, and it was taken back.

## Consequences

- Close to the eye the drops are pale flakes of one size, "confetti", where the front slows: the next to mend.
- Behind the drops the edge itself is still flat, with no shadow under it.
- No cost seen: the `clear` pass took 5.03 ms with it and 6.16 without, one run each; runs of one build differ by
  up to 1 ms. Its grains are kept to the limits all spray shares.
