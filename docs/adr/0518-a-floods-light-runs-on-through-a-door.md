# 0518 — A flood's light runs on through a door

Status: accepted (2026-12-25); extended by 0543 (nor to the foam over it)

Summary: Water lying through a doorway is lit by both its rooms, their light run together over 0.9 m each way (`doors_blend` in `rooms.wgsl`, set by `water_out`), where it changed by half in one pixel along the jambs; a door sill's few millimetres are no wall to it (`LEDGE`), so no dark line runs along them; and running water, however shallow, keeps no pale line at walls (`TOUCH_RUNS`); 31 of 32 blind

Changes: extends 0153 (a doorway is a seam to water), 0452 (what counts as a wall), 0440 (the bright line at walls)

## Context

A ruled line lay across the flood at every doorway, bright foam on one side of it and dull on the other. Reviewers had
long called the water at doors two sheets. Drawn by one ingredient at a time, it was two faults on one line:

- The light a room's lining gives is looked up by the room's box, and changes whole from one box to the next. A
  stairwell or a room parted by no wall has a seam its light runs together over (ADR 0153); a doorway has none, as
  its floor changes there and its wall stands round it. Water does neither: it lies through.
- The brass sill's edge, a few millimetres high, was taken for a wall, and churned water stands thicker before a wall.

The third is another line, the pale rim of water at what it touches. It went where deep water rushes (ADR 0440) and
stayed on shallow water at the same speed: a wire along dark panelling.

## Decision

- `doors_blend` is a reach any face may ask of the doorways round it. Only the field's water asks: floors, walls and
  bodies are lit as they were.
- An upright face within 2 to 4 cm of the floor, under more than 5 to 10 cm of water, is a ledge and not a wall.
- The pale line fades from 0.35 to 0.8 m/s. Slower water keeps it, where it passes for a wet rim.

## Consequences

- 31 of 32 blind (15 and 16 of 16), 18 of 18 in views it was not tuned on; realism 5.8 of 10 to main's 4.5.
- The pale line alone was judged three times first, at 21, 23 and 20 of 32, and not merged: where it showed in the
  corridor it was chosen every time, but it shows seldom. The second of those lost on the tug, whose slow water had
  lost its rim; hence the limits. It was judged again here with the rest, and carried little of the 31.
- The brass sill still shows through deep water; it is there.
- The water's pass took 6.3, 6.6 and 7.0 ms, main's 5.3, 5.3, 5.8 and 7.1: half a millisecond more, or none.
