# 0022 — Anti-aliasing after the tonemap, and specular anti-aliasing

Status: accepted (2026-12-06); superseded in part by 0037

Summary: Anti-aliasing after the tonemap, and specular anti-aliasing

## Context

Shoal drew with no anti-aliasing at all: every pipeline at one sample, the frame going HDR →
bloom → tonemap → output. Cables, rails, funnel edges and hull silhouettes stepped, and the
deck's planks (thin dark seams on wood, normal-mapped) shimmered in the distance, their
highlights flickering from pixel to pixel. The look is held to a baseline compared pixel by
pixel, so whatever smooths it must give the same image every run, and Crowd mode's frame p99
already stands at the 16.7 ms target, so it must be cheap.

## Decision

- **FXAA 3.11, after the tonemap and before any overlay** (`antialias.rs`,
  `shaders/fxaa.wgsl`). The tonemap draws into a target of the output's format (an sRGB one,
  so the frame reads back linear and edges blend in linear light); one fullscreen pass of
  FXAA's PC quality path, preset 15, writes the output. Luma is worked out in the pass. The
  overlay (the UI, the HUD) draws afterwards, so text stays sharp. It sits in the frame's tail,
  so the window, `capture` (the `--shot` screenshots, the looks) and `bench_frame` all get it.
- **`Renderer::antialias`** (`Antialias::Fxaa` by default, or `Off`, where the tonemap writes
  the output itself as before). The game's graphics presets carry it (`Row::antialias`,
  applied with the other settings): on at every preset, Low included, whose half-resolution
  view would step the most.
- **Geometric specular anti-aliasing in the lit shader** (Tokuyoshi and Kaplanyan 2021): the
  GGX alpha is widened by the screen-space change of the shading normal (σ² = 1/2π, at most
  0.18 added to α²). Flat faces keep their roughness; normal-mapped planks and curved rails far
  off or edge-on are roughened instead of sparkling. Skinned figures share the fragment stage.
  The sea keeps its own unresolved-slope widening.
- **Not MSAA, not TAA.** MSAA would multiply the HDR, depth and sea-mask targets and the lit
  pass's cost on the pass Crowd mode can least afford, and it leaves shading aliasing alone;
  TAA needs motion vectors and history and smears between frames, which a still capture and a
  pixel-exact baseline cannot have. Both stay open for later.
- Material textures were already mip-mapped (box-filtered, made at bake) and sampled
  trilinear with 16x anisotropy; nothing changed there.

## Consequences

- Every look and screenshot changes once (edges smoothed, distant highlights calmer): the
  baseline is accepted again after this. The output is deterministic: no history, no noise
  but the tonemap's dither, which was there before.
- Cost: one more fullscreen pass and one more output-sized target (8 MB at 1080p); FXAA only
  searches along pixels it finds on an edge.
- FXAA softens single-pixel texture detail a little (sub-pixel amount 0.75).
