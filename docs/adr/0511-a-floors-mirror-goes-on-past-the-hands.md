# 0511 — A floor's mirror goes on past the hands

Status: accepted (2026-12-25)

Summary: A mirrored look that passes behind the seat's own hands is traced on from over them for every wet or polished face (`past_the_near`, now in `screen.wgsl`), as the water's mirror already was: a fist cut a pale square with straight sides out of the wet planks before a flood; a repair, not reviewed blind

Changes: extends 0036 (the screen's reflections)

## Context

Two reviewers, shown other work, both named the same worst fault in main's own pictures: a pale rectangle on the floor
ahead of a flood's front, straight-edged, that stayed put while the water ran over it. The `reflections` buffer shows
it is the deck head's beams, rightly mirrored in the wet planks, and cut off along the column of the screen where the
right fist stands. A look going up the screen met the fist, far nearer than itself, and gave up; the floor fell back
to its room's dark mean.

The water's mirror has stepped out from behind what stands within 1.3 m of the eye all along. The floors' did not.

## Decision

- One `past_the_near` for both. The water's own mirror is as it was.

## Consequences

- Beside a hand the floor's mirror runs on. The beams still end in soft bands where one hides the next from the eye.
- Four looks of 25 changed, by 1 to 74 pixels: a lamp mirrored in a dark door of the steamer shows beside the hand that
  hid it.
- Its pass takes 0.13 ms for 0.10, one run each.
