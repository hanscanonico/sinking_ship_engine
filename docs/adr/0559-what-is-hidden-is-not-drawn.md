# 0559 — What is hidden is not drawn

Status: accepted (2026-12-26)

Summary: frame time cut with the picture unchanged: occlusion culling on the GPU in two phases (`occlusion.rs`, `occlusion.wgsl`: a guess by last frame's furthest-depth pyramid, then this frame's own depth), the sun's cascades cut to casters that may shade the part of the view each is read for (`camera::casters_reach`), the batch order mended rather than sorted anew (`mend_order`), last frame's places found on the pool; `SHOAL_OCCLUSION=0` turns the culling off

Changes: extends 0018 (the prepass in two halves), 0044 (the batch order), 0047 (draw arguments written by the GPU), 0051 (what a cascade draws)

## Context

The owner asked for more frames a second without losing quality. At 1920x1080 on the Titanic (RTX 5070 Laptop) a frame
took about 12.4 ms, the GPU and the main thread near level. Aboard, most of what the camera's frustum holds stands behind
a wall, and was drawn into the depth prepass and tested again in the lit pass. The nearest cascade was drawn with up to
12 million triangles, most of whose shadows fall where no pixel reads that cascade.

## Decision

- **Hidden instances are left out, and never one that shows.** Before the prepass, each of the camera's instances is held
  to last frame's pyramid, where it and the eye were then: those not hidden are drawn. That depth makes this frame's
  pyramid, the rest are held to it where they are now, and what shows is drawn too. The guess decides only which half an
  instance is drawn in; what is left out is always proved by depth already drawn this frame.
- **The proof errs to drawing.** Each texel keeps the furthest depth under it; an instance's ball is taken 2 % and 2 cm
  larger, its box 1.5 pixels wider for the jitter, and a ball that reaches the near plane is drawn. Wires are always
  drawn: their vertices are widened past their ball (ADR 0025).
- **Order is kept.** Each list keeps its batch's order, one thread going through a batch, so surfaces at one depth do not
  change places from frame to frame. No counter shared between threads is used, whose order would.
- **Batches are at most 16 instances there.** A group of threads waits for its longest: at 64 the two passes cost
  0.36 ms, at 16 0.14 ms.
- **The camera's alone.** Mirrors, probes, shadows, see-through things and people are drawn as they were. Without
  multi-draws (ADR 0047) nothing is culled so.
- **A cascade draws what may shade its part of the view**: the slice of the view it is read for, its blend and filter's
  reach added, swept toward the sun.
- **The batch order is mended.** From frame to frame a few items come, go or change material: those are merged into last
  frame's order, which is sorted anew only when more than a quarter differ.

## Results

Bots' matches at 1920x1080, the same seed, two rounds by turns with the build before (medians):

| ship | before | after |
|---|---|---|
| Titanic, 40 s | 11.2 and 11.3 ms | 8.95 and 8.95 ms |
| freighter, 30 s | 6.29 and 6.29 ms | 6.25 and 6.27 ms |

On the Titanic that is about 89 to 112 frames a second, her slowest hundredth 16.3 to 12.8 ms; the freighter hides
little and gains little. In rounds of their own on the Titanic, the cascades gave about 1.4 ms, the order 0.2 of a frame
the GPU then held back, the culling 1.1.

The lit pass went from about 3.4 to 2.7 ms and the prepass from 1.5 to 0.8. `looks.py` is `SAME`, no pixel changed. Those
shots stand still, so 20 s of a replay were filmed ten times too, five with the culling: the largest
difference comes with it off as with it on (frame 400, the same 480 pixels by up to 48 levels, in one of five and two of
five). Two were seen with it on alone, each in one run: 11 pixels by up to 15 levels.

Timing a run no one looks at needs Windows' power throttling off for its process, or a build's median jumps between 10
and 20 ms from run to run.

## Left

- The clouds take 0.8 ms where sky shows and 0.1 where none does (ADR 0078): already cut by the depth.
- The main thread is now as long as the GPU: her frame's items, their batching and recording.
