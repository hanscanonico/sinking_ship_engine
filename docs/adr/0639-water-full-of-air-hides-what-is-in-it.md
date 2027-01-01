# 0639 — Water full of air hides what is in it

Status: accepted (2027-01-01)

Summary: in a match what lies in the sea is hidden by the bubbles over it (`WASH_HIDES`, `ocean.wgsl`): in water full of air, told by the foam spread 1.6 m round her wash (`FRINGE`), 36% of it is gone 10 cm in, 74% at 30 cm and 99% at a metre, by how far the eye's ray goes through the water; a swimmer's own arms, seen there as through clear water, were flat orange shapes with cut edges

Changes: extends 0630 (its air hides all that is in it, not her plates alone)

## Context

- **Orange cut-outs.** Reviewers of four rounds running (63 to 66) named them among the faults: "flat orange cut-outs with
  hard edges", "sharp-edged orange or tan shapes showing through the surface". They are the swimmer's own hands and arms,
  a hand or two down.
- **The sea veiled them by its own colour alone** (`SEA_VEIL`, 0.3 a metre), as clear water does, though beside a ship under
  way it is white with bubbles. Her plates were hidden there already (`HEM_HIDDEN`), and nothing else was.

## Decision

1. **The bubbles hide by depth**: `1 - exp(-4.5 a metre x air x way)`, the air being the foam spread round her wash and the
   way what the ray goes through the water. The sea's own colour takes its place.
2. **By half of what was tried first**: at 9 a metre a swimmer's arms were gone altogether. Her indoor water
   hides by the same 4.5 (`AIR_HIDES`, `clear.wgsl`), found apart; each goes with its own measure of air, so they stay two.
3. **Clear water away from her wash is as it was**, and so is a film.

## Consequences

- Blind, two reviewers against the last build merged: 22 of 22 picks, realism 5.34 for 4.61. Only 11 moments not looked at
  before differed by 0.4% of the picture, so there were 11 pairs, the bar 17 of 22 set beforehand.
- Both found one scene, off the tug's bow by day, a little too far: hands that near the surface should still show faintly.
- It changes at most 2.7% of a picture's pixels by more than 20 of 255. All 25 looks are the same.
- Whoever swims under her wash, a body's length down, is no longer seen from over it. Heads over the water are as they were.
- No cost found, timed alone at 1920x1080 against the last build: with a swimmer's eye the GPU's frame is 11.44 and 11.61 ms
  for 11.32 and 11.43, at the tug's bow 8.08 for 8.05.
- The film: its eight sea shots equal the last build's to the pixel.
