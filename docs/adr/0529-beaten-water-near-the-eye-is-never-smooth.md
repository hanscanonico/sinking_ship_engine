# 0529 — Beaten water near the eye is never smooth

Status: accepted (2026-12-25)

Summary: Within 1.6 m of the eye, fading by 4 m, beaten water's finest ripples have a least steepness (`TORN_LEAST` in `clear.wgsl`): where they were shallow, lamps lay in a few big curls and strokes on dark water with nothing on it; 31 of 32 blind

Changes: extends 0520 (how steep its torn ripples are) and 0522 (what its tight lamps are broken by)

## Context

With its lamps tight near the eye (ADR 0522), both reviewers named glints curled in worms and closed loops, in patches
with dead water between them. In one film three things were changed for a quarter of a second each, in turn:

| Changed | Seen |
|---|---|
| The frame's mirror not faded, looked down on | hard brown flakes (as ADR 0435 found) |
| The mirror not blurred | nothing |
| The finest ripples 2.2 times as steep | the curls break into small glints, some on the dead water |

## Decision

- Near the eye the ripples' steepness is at least 2.6 to 3.8, by the patches they come in, in the units it is summed in.
- Not a factor: 2.2 times as steep everywhere near, water that was rough already was covered in scratches. At least
  1.5 to 2.5 was tried too, and hardly showed.
- Still, unbeaten water keeps its waves.

## Consequences

- 31 of 32 blind (15 and 16), 20 of 20 in four views it was not tuned on; realism 5.9 of 10 to main's 4.7.
- The freighter's hold and the tug look nearly as they did, and so does water that runs fast and deep.
- The water's pass took 6.8 ms on the GPU, for 5.8 to 6.9 of the three builds before it: no cost to be seen.
- Named in the new water alone: the glints are of one size and one brightness, "confetti" or a net in places, and
  their patches end abruptly.
