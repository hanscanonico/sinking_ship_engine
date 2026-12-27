# 0567 — A seat's figure is one record, posed in steps

Status: accepted (2026-12-27)

Summary: The people's file of 4,800 lines is a folder by what each part knows (`people/`: `bones`, `posture`, `posing`, `crowd`, `stands`, `holds`, `outfit`, `figures`); `Posture` is a pose with its skeleton, bones and matrices, and all that bends one is its methods, for seats and the film's people alike; a seat's seventeen lists in `Crowd` are one record a seat (`Kept`, `Poise`), and its posing a step a method (`posing::Posing`); `Bones` knows its head's rest and its sole; a pure refactor

## Context

`people.rs` was the largest file of the client, 4,816 lines, and three things in it made a change
to how a body is held harder than the change itself:

- A function that bent a pose took its skeleton, its bones, its head's rest, its pose and its
  matrices apart, up to seven arguments, and each caller had to know when the matrices were out
  of date: the crowd, and the film's people (`extras`), who also passed the figures' rests and
  soles in lists of their own.
- `Crowd` kept seventeen lists by seat. A new thing held from frame to frame was a list, its
  filling, its reading, and a place in the tuple that brought it back from the pool.
- `pose_on` was 392 lines, 223 of them one closure.

## Decision

1. **`people/` by what each part knows.** `bones`: what a figure's nodes are and where they lie.
   `posture`: how a pose is bent. `posing`: one seat's figure held off what is about it, in order.
   `crowd`: all of them, frame to frame. `stands`, `holds`, `outfit`, `figures`: where each is,
   what it has its hands to, what it wears, and the files. `mod.rs` keeps `People`, which draws.
2. **`Posture`** is a pose with its skeleton, bones and matrices. `bend`, `hold_back`,
   `hold_crown`, `hold_arms`, `plant_feet` and `hang_skirt` work the matrices out themselves.
   The seats and the film's people bend theirs by the same methods.
3. **`Bones` holds its head's turn at rest and its sole**, which follow from the skeleton alone.
4. **`Kept` is a seat from frame to frame, `Poise` how it was held off things.** Posing reads the
   others' of the frame before and returns its own whole, so side by side is as in turn (ADR 0044).
5. **`posing::Posing::pose` names the steps**: its clips, its back, its head out of others' way,
   upright by a wall, its feet, its arms, its hands' hold, its skirt.

## Consequences

- Nothing drawn changes: in the looks no pixel over the tolerance differs outside the HUD's
  corner, where ADR 0562's words are not in the baseline yet.
- What is held from frame to frame is a field of `Poise`, and nothing else.
- No cost was found, on a machine too busy to rule out a small one: over ten runs each in
  balanced order, the least time of the six cases of `crowd_posing_bench` that pose by this code
  rose in two (7 and 10 %) and fell in four (4 to 14 %); the medians rose 9 to 21 %, and that of
  its seventh case, which this change does not touch, 34 %.
