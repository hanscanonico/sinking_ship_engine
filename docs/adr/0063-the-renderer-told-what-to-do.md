# 0063 — The renderer told what to do: its config, its pool, its scale and its dear parts

Status: accepted (2026-12-09); revised by 0066, 0550, 0560, 0606

Summary: The renderer told what to do: its config, its pool, its scale and its dear parts

Changes: revises 0016 (handles with generations), 0018, 0047, 0050 and 0051 (their `SHOAL_*` switches read by the caller), 0035 (the fog without its volume), 0040 (more lists kept), 0013 and 0060 (the render scale, the fog's volume and water's reflections switched by the preset)

## Context

A review of Shoal's renderer API found it deciding for its caller. `Renderer::new` read a dozen
`SHOAL_*` variables and `GpuContext::new` two more, inside their constructors, and the renderer
made a pool of a thread per core of its own (`set_job_pool`, the way to replace it, was never
called). Handles were bare slot indices (ADR 0016): a handle kept past `remove_*` named whatever
took its slot next. The graphics presets (`graphics_quality.rs`, from the Unity game) bring a
render scale (Low: 0.5) and turn off volumetrics, transparent SSR and bloom, none of which the
renderer could do: the scale was a setting nothing read. And ADR 0040's lists kept between
frames left some out, and a surface that stayed suboptimal was configured again every frame.

## Decision

1. **Handles carry a generation.** `MeshHandle`, `MaterialHandle` and `TextureHandle` are an index
   and a generation, their fields private (`index()`, `placeholder(i)` for a handle not from a
   table). A slot's generation moves on when it is freed; a handle of an older one is stale. A
   stale handle in a frame panics in a debug build and in a release build is drawn nowhere and
   counted (`FrameStats::stale`): items, skinned items, sprites. The order and hashes of batches
   include generations, so a slot taken again is never mistaken for its last tenant.
2. **The caller configures.** `RendererConfig` (the recording's runs, multi-draws, the mesh pool,
   levels of detail and their allowances, the profile, the render scale) and `GpuOptions` (the
   fallback adapter, timestamps) are passed in: `Renderer::with_config`, `GpuContext::with_options`,
   shoal_app's `AppConfig`. Their defaults are the renderer as tuned. The engine reads no
   environment; `RendererConfig::from_env` and `GpuOptions::from_env` read the variables by their
   old names for a caller that asks. The game asks in its `dev` build only, as the tools and the
   noop bench do; a release build takes the defaults.
3. **The caller's pool.** `Renderer::new(ctx, w, h, jobs)` takes the pool it records and batches
   on, and `set_job_pool` is gone. The game makes one pool for its frame (the renderer, her
   fittings, the figures' poses: ADR 0044) and hands it to shoal_app (`AppConfig::jobs`); without
   one, shoal_app makes one of a thread per core. The bots' pool stays apart, below the frame's
   priority (ADR 0044's measures): one pool for both would put a tick's work in the frame's way.
4. **The scene at a share of the window's size.** `set_render_scale` (0.25..=1) draws the scene,
   its screen-space passes, TAA, the exposure meter and bloom at the scale, and one pass after
   bloom brings the HDR picture up to the window's size (Catmull-Rom from five bilinear taps, held
   between the nearest four texels against ringing). The tonemap, the grade, the grain, FXAA and
   the overlay then run at the window's size, so the UI stays sharp and the grain stays a pixel.
   Upscaling after bloom rather than after the tonemap keeps the tonemap's input HDR (a filter
   on display values smears the curve's shoulder) and costs one pass of the window's size, as
   FXAA does. At a scale of 1 there is no upscale target nor pass: the frame is today's, bit for
   bit. The jitter, the light clusters and levels of detail follow the scene's pixels. The
   game's setting (`GameSettings::render_scale`: the preset's scale when automatic, as the Unity
   game has it), a setting nothing read (0013), is passed through as the settings are applied.
5. **The Low preset's switches**, each on by default: `Renderer::volumetrics` (off, one pass sums
   the height fog per column into the fog volume, lit by the unshadowed sun and the sky's mean,
   in place of the inject and integrate passes; the lit passes read the volume as before),
   `IndirectSettings::transparent_reflections` (off, water shows no screen-space reflection;
   on, it is as strong as the opaque ones, as before) and a bloom strength of 0, which now skips
   the bloom chain's passes (the tonemap mixes none of it in). The preset's reprojection for
   volumetrics has nothing to turn off: the fog volume keeps no history. The client maps the
   preset's parts to them (`applied.rs`), where 0060 item 5 said they had no switch.
6. **The rest of a frame's lists kept** (ADR 0040): each cube face's and the see-through pass's
   places and batches, each light's casters within reach, the skinned items' batches, instances
   and models, and the outer lists, given back by `recycle` with the camera's and cascades'.
   A suboptimal surface is configured again once per size, format and present mode.

## Evaluated, not done

- **Upscaling inside TAA** (TAAU: the history kept at the window's size, each frame's samples
  scattered into it): sharper than a spatial upscale at a scale under 1, but TAA's resolve, its
  rejection and its history would all change size and shape, and FXAA or no anti-aliasing would
  need the spatial pass anyway. Left for when the Low preset is measured on a weak GPU.
- **Bind group 0 split** into the frame's, the lighting's and the screen's (35 bindings): every
  layout, pipeline and shader's group numbers change, and DXC's register order with them; too
  large to do here pixel-exact. The renderer still binds it once per pass.
- The per-frame `Vec`s left: the back-to-front order of the see-through items, the upload's
  pieces (they borrow the staging memory) and the cascades' frustums.
