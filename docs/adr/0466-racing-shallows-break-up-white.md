# 0466 — Racing shallows break up white

Status: accepted (2026-12-24); revised by 0470 (white to a front's edge)

Summary: Beaten water that runs faster than its own waves is white and cloudy however thin it is: it makes foam of its own (`RACES` in `flood_pool.rs`, from 1.1 times their pace, 0.5 m/s), the ripples near the eye no longer hold its foam back for being under 9 cm deep (`RACES` in `ripples.wgsl`), and it is full of air from 1 to 4.5 cm (`AIR_RACES` in `clear.wgsl`); cloudy water hides more where little of it is looked through (`AIR_THIN`); 30 of 32 blind, over the flood's first rush and a door it pours through

Changes: extends 0406

## Context

Reviewers named "a nearly dry yellow floor" beside a deep bank at the stair room's door. Printed from inside the
filmed run, the water there is right: 25 cm in the corridor, 3 to 6 cm just inside, at 1.1 m/s and wholly stirred.
It was drawn as clear water, and so was the front of the flood as it first runs down the corridor. Painted, the
sheet had foam to show and showed none: foam came from 1.6 m/s only, and was held back over any film, so that
still puddles are not papered with it.

## Decision

- Told by the pace of the water over that of its waves (Froude's number), with its stir: a still film, a slow
  one and a calm pool stay clear.
- The foam is made in the water's own field, so it is carried on and dies down as all of it does.
- Cloud alone, tried first, dulled the floor and left the patch.

## How it was judged

Blind, two new reviewers, 16 pairs each, against main: 30 of 32 (15 and 15), realism 5.8 to 4.65. The pairs were
taken where the two builds differ, 8 of the first rush and 8 of the door, so it speaks for those places only.
The court, the tug and the swimmer were compared by eye and by their pixels, and are as they were.

## Consequences

- The near foam of the first rush can lie a little flat and even, and its edge on the planks is still thin.
- Some yellow still shows at the door. The stepped edge of the water along the open door is as it was.
