# 0293 — A drawn foot stands on the step under it

Status: accepted (2026-12-20)

Summary: A drawn foot stands on the step under it: a figure's clips are made for a level floor, so up a stair its forward foot was drawn 0.4 m under the steps; a foot under her floor (`foot_floor`: the sim's floor under it, a stair by its drawn step) is lifted onto it by a two-bone reach, knee ahead, sole as it was; nothing is pulled down

## Context

To the sim a stair is a slope, and a body's feet are one point on it. A figure is drawn by
its clips, made for a level floor, with that point under its hips. On a stair the foot a
stride ahead up the slope was drawn 0.4 m under the steps (a shoe showed under the stringer),
and the foot left behind on the way down was drawn inside them. Nothing held a drawn foot to
her floor anywhere: over a sill it went through the sill.

## Decision

- **Her floor under a foot** (`drawing::foot_floor`): what the sim would land the body on
  under the foot's place, within a step of the body's feet; a stair within a stride of them
  (`STRIDE_UP`, 0.65 m) by the top of the step drawn there (`StairSteps`), not by its slope.
- **A foot under it is lifted onto it** (`people::plant_feet`), after the clips are blended and
  the body bent, before a skirt is hung: its thigh and calf turned by the arms' two-bone reach
  with the knee ahead, its sole turned as the clip had it. For a seat on its feet on her first
  piece; a swimmer, a body in the air and one on a piece adrift are as they were.
- A foot over her floor is left there: nothing is pulled down, and the hips stay where the
  clips put them.

## Consequences

- Up a stair the forward foot lands on a step with its knee bent; down one the foot behind
  stands on the step it leaves. Seen in frames filmed on the steamer's bridge stair.
- A foot crossing a step's nose while under the next step is lifted to it within that frame.
- None of the 19 looks moves by it. Five of them had moved on main since they were last
  taken, by where the sim's later rules stand people late in a match, and are taken again.
- Not done: the hips lowered to a foot that has no floor to reach (a figure stood on a
  step's back half floats up to 0.1 m), a foot kept out of a wall it runs at, a sole laid to a
  slope.
- Not seen by the owner.
