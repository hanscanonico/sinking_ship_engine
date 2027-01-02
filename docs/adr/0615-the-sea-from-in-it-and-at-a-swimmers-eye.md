# 0615 — The sea from in it, and at a swimmer's eye

Status: accepted (2026-12-31); extended by 0616 (its line on the eye, foam from below), 0632 (finer ripples still); revised by 0623 (that line); revised by 0642 (where the waves from below are read); revised by 0643 (how the window ends, what the face leans by); revised by 0644 (how far the finest cascade bends it); revised by 0647 (how the cloud of bubbles is drawn); revised by 0652 (how its shafts are looked for); revised by 0653 (what the waves mirror beside the window); revised by 0654 (what hangs in the water)

Summary: with the eye in the open sea a pass of its own (`under_sea.wgsl`) draws the day going down through it, shafts of sun her hull stands in the way of, and the sea's face as drawn from below, by the frame's own sun, sky and clouds; `under.wgsl` is left her water inside; both had read the waves without what the sea has gone by her, so a swimmer over it saw only murk; near the eye the sea has ripples finer than its cascades and no sparks, which were white sequins there; no line of sky is ruled across a near wave

Changes: revises 0161 (the eye in the open sea), 0614 (its sparks near the eye); extends 0167, 0611, 0613

## Context

Under the open sea the view was her rooms': a murk of one colour 3 m deep, soft nets of light hung in it, no
sun, no hull. Nobody had looked since ADR 0161. Filming a swimmer's own eye showed three faults more:

- `under.wgsl` read the sea's cascades where the world is. Since ADR 0611 the sea goes by her, so the face
  over an eye was another wave's: 15 cm over the water, the eye saw murk.
- Within 3 pixels of level the sea gives way to the sky, for a horizon with no seam. So did a near wave taller
  than the eye: a white line ruled across every swell a swimmer looked at.
- ADR 0614's sparks are 1.2 cm at least. A metre off they were oval white sequins. That round was filmed
  from free cameras only.

## Decision

1. **A pass for the sea** (`under_sea.wgsl`), with the frame's group bound: what the two passes share is
   `under_view.wgsl`. Light is lost by the metre on its way down and on its way to the eye (`DOWN`, `SEEN`),
   and sent on (`SENT`) of the sky's (`sh_irradiance`) and the sun's, as the water bends it.
2. **Shafts**: 14 looks along the ray, closer where more still reaches the eye, each lit by the crests the
   light came in by (the shift's squeeze) and by her shadow map.
3. **The face is the one drawn**: its distance is the frame's depth with the sea in it, so her bow wave and wash
   are there. A face over 1.2 m from the sea's height is her bilge water, drawn a little past her plating.
   Within the window the sky is seen as the water bends it, by Fresnel's law; beside it the deep is mirrored.
4. **TAA** gives the sea's pixels a shorter history and reactive ones hardly any. From in the sea (`SeaSeen::FromIn`)
   neither is a thing apart: grain settled otherwise on them, as a level seam and a dark box.
5. **By night** the water sends up to 6.5 times more, or nothing under it is seen.
6. **Near the eye** the finest cascade is laid again 3.7 and 9.3 times smaller (`fine_ripples`), the sun's lobe is all
   but its disc, and the sparks begin where a pixel is 4 to 10 mm. A film has none of it.
7. **The horizon's blend** begins 60 to 250 m off.

## Consequences

- Judged blind against main: 29 of 32, realism 5.7 of 10 for 3.2; all 20 under water, all 6 at a swimmer's eye.
  The window's edge, the shafts, the night and the filter were then mended and judged against that build: 20 of 24,
  5.7 for 5.1. The night's lift was 9 there, and lost one view twice as a grey fog, so it is 6.5; that was not judged.
- The pass takes 1.9 ms where the old one took 0.8, and the sea's 0.60 for 0.57 (1920x1080, alone), the first only
  with the eye in the sea.
- Her rooms look as they did: with the eye in their water 0.1% of the pixels differ by over 2 levels of 255, 7 at
  most (the shader is split in two), and none over it.
- Left, named by both reviewers: foam near the eye is cotton wool; hull and ice in the deep are flat shapes; the
  shafts do not start at bright places in the face.
