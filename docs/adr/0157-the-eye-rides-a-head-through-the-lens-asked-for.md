# 0157 — The eye rides a head, through the lens asked for

Status: accepted (2026-12-16)

Summary: The eye rides a head, through the lens asked for: the settings' field of view (degrees across) really applied in a match (it was 70° up and down whatever it said); the eye dips at each step, leans into a sidestep, gives on landing, floats when swimming and opens its lens past a run (`drawing::head_motion`, on the arms' own stride), all scaled by the view kick setting; `Camera::roll`

Changes: revises 0060 (what the view kick setting scales)

## Context

In a match the eye slid at a fixed height, whatever the body did: only a shove moved it
(ADR 0060's view kick). The arms strode under a still picture. And the field of view in the
settings (degrees across, 75 to 110) did nothing there: every match was drawn through
`Camera::look_at`'s 70° up and down, while the menu took the same number for degrees up and
down.

## Decision

1. **The lens is the setting's** (`applied::fov_y`): degrees across turned to up and down by
   the window's shape, in a match, the menu and the stills. Its default goes from 90° to 100°,
   67.7° up and down at 16:9, near what every match was drawn through. A script's `fov DEG`
   stays over it.
2. **The head moves as the body does** (`drawing::head_motion`): down 28 mm at each step of a
   run and never up, a third of a degree of roll to the planted foot, 1.4° into a sidestep, a
   knee's dip of up to 16 cm on landing a fall, a slow float while swimming, and up to 7°
   more lens past a run's pace. The stride is the arms' own (`drawing::stride`), so both
   swing together at any frame rate.
3. **Her view kick setting scales it all**; at nought the eye is held as still as before.
4. `shoal_render::Camera` has a roll, and the arms are posed on the rolled axes.

## Consequences

- Settings already saved keep their number, and it now counts: one left at the old 90° gives a
  narrower picture than before (58.7° up and down), until its slider is moved.
- Only the drawn eye moves: the simulation, the aim and a replay's digests do not.
