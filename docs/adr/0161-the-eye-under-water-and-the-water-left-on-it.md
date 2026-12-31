# 0161 — The eye under water, and the water left on it

Status: accepted (2026-12-16); revised by 0167, 0171, 0179, 0612, 0615 (the eye in the open sea)

Summary: The eye under water, and the water left on it: a pass of murk, caustics and the face from below while the eye is in water (`Immersion`, `under.wgsl`); beads and runs on the lens for 6 s after (`lens_wet`)

## Context

An eye that went under saw the room as in air: no murk, no surface above (`clear.wgsl` drops
the water's back faces), and nothing told it had come up again.

## Decision

1. **A pass over the HDR target when the eye is in water or within 25 cm over it**
   (`shoal_render::Immersion`, `under.wgsl`), before TAA, bloom and the meter: colour lost by
   the metre to the next thing or to the surface, the murk lit by the mean of the view, a slow
   sway, caustics on what lies under the face, and the face from below: the world above through
   a window of 49° either side of straight up, the water mirrored outside it. The face is a
   plane at the height drawn over the eye, and laps across the picture as the eye crosses it.
2. **The lens is wet after** (`Renderer::lens_wet`, the tonemap): a sheet running off, then
   beads and runs for 6 s; also from one's own fall into water and from a pour overhead.
3. The height is read where it is drawn: in her rooms off `flood_soundings`, else off the sim's
   levels; at sea the pass reads the waves' own cascades at the eye, their slope with them, so a
   swell laps over the eye where it is seen to. The CPU's height of the sea (within 5 cm or so)
   only says when to run the pass and when the lens is wet.
4. The sea's foam hugs what stands in it (ADR 0048), but within 2 m of the eye by a thin collar:
   it painted a swimmer's own arms white.

## Consequences

- Two copies and a pass at the scene's size while under; nothing above.
- A cut to another eye dries the lens: the drops belong to the eye that got them.
