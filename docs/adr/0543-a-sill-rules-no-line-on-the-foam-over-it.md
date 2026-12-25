# 0543 — A sill rules no line on the foam over it

Status: accepted (2026-12-25)

Summary: Whether the scene under shallow water lies as a floor or stands as a wall is told by the nearer neighbour each way, not always the pixel to the right and the one below (`lies` in `clear.wgsl`): along a door sill's far edge one pixel passed for a wall, and foam went out there in a dark hairline across the whole doorway; a repair, not held to the 24 of 32

Changes: extends 0518 (a sill is no wall)

## Context

Reviewers named a "ruled seam" from a door post's corner in review 147. ADR 0518 excuses what stands within 2 to 4 cm of the floor,
in one of the rules that ask for walls. This sill is taller, and foam, films and the water's cover ask `lies`.

It was no crack in the mesh: painted in one colour, the water has none. Painted by what each pixel holds, its foam
and its cover were nought along the line, and `lies` with them.

## Decision

- As `water_touch` does, `lies`, the step to the next pixel and the way the water deepens are taken from the neighbour whose
  scene is nearer. Only her field's water, and only where it is shallow enough to ask.

## Consequences

- The hairline is gone in each frame looked at. In twelve films little else moves: 1 % of a picture at the most, and
  nothing there that could be told by eye. The hold and the tug hardly change.
- The water's pass on the GPU: 7.4 ms, main's 7.0 over the same wave, where builds alike have been 5.8 to 7.3.
- Not blind reviewed: it is one pixel wide.
- One look is taken anew, `freighter-flooding`: 52 pixels, most of them the frame's last row, whose lower neighbour was off it.
- Another straight edge, by the corridor's door post, is no fault: the post itself, seen through a few
  centimetres of water.
