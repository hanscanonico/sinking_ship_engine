# 0534 — Your shove lands on the chest it hits

Status: accepted (2026-12-25)

Summary: In first person a shove's two palms go over the chest of the nearest figure within the rules' reach and cone, as it is seen from the eye, and follow it as it flies back (`Crowd::chest_ahead`, `FirstPersonArms::feel_chest`, `arm_poses::landing`); at nobody they are thrown straight ahead as before; the crosshair and the readouts stay clear; drawn only

Changes: none

## Context

The shove was one pose, straight ahead at the height of the eye. A shove lands within 40 degrees
either side and 1.7 m, so whoever it hit was mostly not where the hands went: they pushed air
beside a body that flew.

Hands going into bodies were counted first, over 90 s of five matches: 13 of 26,538. Not a fault.

## Decision

1. **The hands go where the chest is seen**, on the line from the eye to it. An arm is 0.55 m long
   and the chest up to 1.7 m off, but the arms are seen from the one eye, so over it is on it.
2. **The chest is the rules' own choice as near as a drawing can tell**: the nearest within
   `shove_reach` and two bodies' radii, and `shove_cone_deg`. Nothing is told to the sim.
3. **Once struck, the hands follow it** (0.08 s behind), and stay where it was once out of reach.
4. **The screen comes first.** The hands go under the crosshair when they go aside, and the left
   wrist no further left than 0.23 m, or its arm is over the readouts. Every place a shove lands is
   in the test that holds each pose to both.

## Consequences

- Someone far to the left has the right palm on them and the left one held short.
- Not looked at: two bodies equally near, where the hands may go to the one not struck.
