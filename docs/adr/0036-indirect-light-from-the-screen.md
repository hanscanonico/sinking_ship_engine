# 0036 — Indirect light from the screen

Status: accepted (2026-12-06); amended 2026-12-11; revised by 0039, 0052, 0083, 0158; extended by 0511 (past the hands)

Summary: Indirect light from the screen

Changes: replaces SSAO (0001 item 6, 0018) with GTAO; revises 0004 item 4

## Context

Her indirect light was the sky's SH irradiance (`sh_irradiance`) in the open air, the room
probe's prefiltered reflection inside her (ADR 0004), and a 16-tap SSAO at full size on the
ambient term alone. ADR 0004 item 4 kept the diffuse ambient indoors near zero, as Unity did:
lamps carried the rooms, and a sunlit doorway or a lamp's pool sent nothing round the room.
SSAO darkened by a hemisphere count without direction: no specular occlusion, so a dark
corner's floor still mirrored the probe at full strength. Nothing reflected what is on screen:
a wet deck, polished wood, brass and the water in her flooded rooms showed the probe's
fixed capture or the sky, never the figures or the lamp beside them. Small things (a crate on
a deck, a figure's feet) floated: the cascades are too coarse to put a shadow where they touch.

## Decision

Four screen-space parts after HDRP's, run between the depth prepass and the lit pass
(`Pass::Screen`, one step), and the probe's irradiance. All are deterministic: fixed 4x4 Bayer
and R2 offsets, no temporal noise, no accumulation; the only state carried between frames is the
history colour below, which holds last frame's image, not a running sum.

1. **The prepass writes normals.** `fs_depth` gains a second target (`Rgb10a2Unorm`,
   `screen::NORMAL_FORMAT`): the shading normal folded octahedrally (rg; normal map over the
   vertex normal, without the plating's relief), the roughness wet or dry (b), and 1 inside
   her (a) (`indirect.wgsl`'s `prepass_normal`). The skinned prepass and the probe's faces
   write it too (the probe's into a target of its own no one reads).
2. **The nearest-depth pyramid** (`hiz.wgsl`, `R32Float`, full size and its whole mip chain):
   the max of reverse-Z depth over each 2x2 (3 wide on odd edges), so a coarse texel never
   lies behind anything it covers. SSR, SSGI and the water's mirror march through it; GTAO
   reads its mips by distance (XeGTAO's mip offset).
3. **GTAO** (`gtao.rs`, `gtao.wgsl`, Jimenez et al. 2016, after Intel's XeGTAO): half size,
   3 slices x 4 steps a side at High, the horizon integrated against the projected normal per
   slice, with its bent normal. Two separable 5-tap bilateral blurs (depth and normal
   weighted) take the noise of the 4x4 slice rotation out. The lit pass brings it up by
   depth-aware bilinear (`UPSAMPLE_DEPTH`) and uses it three ways:
   - the visibility, through Jimenez's multi-bounce fit on the albedo, on the ambient diffuse
     (sky SH or the room's irradiance), times the material's own occlusion;
   - the ambient diffuse looked up along the bent normal leaned from the shading normal by
     `BENT_NORMAL_SHARE`;
   - specular occlusion: the share of the specular lobe's cone (round the mirror direction,
     as wide as the roughness) inside the visibility cone round the bent normal (HDRP's
     spherical-cap intersection), on the probe's, the sky's and a window's reflection.
   It replaces SSAO; `ssao.rs`, `ssao.wgsl` and `SsaoSettings` are gone.
4. **Reflections** (`ssr.rs`, `ssr.wgsl`): half size, the view mirrored in the prepass normal
   (one ray a half pixel, no jitter: a rough face's spread comes from the cone mip below) and
   marched through the pyramid (FidelityFX SSSR's min/max-mip walk, up to 64 steps at High), a hit accepted within
   `SSR_THICKNESS` (+ `SSR_THICKNESS_PER_M` a metre) behind the depth. What it meets is read
   from the **history**: last frame's lit HDR colour (`history.wgsl`, `Rgba16Float`, full size,
   7 mips, alpha the distance from the eye), reprojected through last frame's view-projection
   and believed only where the distance it held matches the hit's (`HISTORY_TOLERANCE`: a
   cut, a disocclusion or a resize leaves no reflection, never a wrong one); its mip is the
   cone's footprint (`SSR_CONE` of the GGX alpha), and the exposure ratio between that frame
   and this one is undone. Weighted down at the screen's edges, on misses, on surfaces met from
   behind and from `SSR_FADE_FROM` to `SSR_MAX_ROUGHNESS`; a 3x3 roughness-scaled filter smooths it
   (a smooth face only along its reflection's edge: amended below). The
   lit pass lays it over `env` (probe, sky, window) by its weight: nothing on screen to mirror
   falls back to what was there before. History, not the current frame's pre-transparent
   colour: the lit pass would have to be split to read its own output, and last frame's
   carries the clear pass (water, glass) and the sprites.
5. **Bounced light** (`ssgi.rs`, `ssgi.wgsl`): half size, 4 cosine-distributed rays a pixel
   at High (R2 offsets on the Bayer rotation), 20 steps through the pyramid from mip
   `GI_FIRST_MIP` up to `GI_REACH` metres, each hit read from the history at a cone mip
   (`GI_CONE`) as the reflections are. The mean radiance of the rays that met something (rgb)
   and their share (a), then 4 bilateral blurs (strides 1, 1, 2, 2). The lit pass adds it as
   diffuse and keeps the ambient irradiance only for the share that met nothing (`1 - a`, and
   GTAO's visibility, the lesser). One bounce a frame; with history, bounces accrue a frame
   at a time, never more light than the scene holds.
6. **The room probe's irradiance** (`probe_sh.rs`, `probe_sh.wgsl`): after each capture is
   filtered, one compute workgroup projects the raw capture's 16x16 mip onto nine SH
   coefficients convolved with the cosine lobe (each texel by its solid angle; the probe's
   mirrored Z undone). Inside her, a face inside the probe's box takes the room's irradiance
   in place of the sky's, faded at the box as its reflection is (`capture.w`), times
   `PROBE_IRRADIANCE`. This revises ADR 0004 item 4: the room's own walls, floor, doorways and
   lamp pools now light it. The probe's box keeps its leaks out: a face outside the box (or
   in the open air) never takes it, and the capture is the room's own (her hull blocks the sea,
   the sun's cascade fitted to the room).
7. **Contact shadows** (`contact.rs`, `contact.wgsl`): full size, `Rg8Unorm`, 16 steps at High
   from each pixel toward the sun (`CONTACT_SUN_REACH`) and toward one lamp
   (`screen::contact_lamp`: of the lamps whose range holds the eye, the one whose light is
   strongest there, candela over distance squared; `CONTACT_LAMP_REACH`), a sample within
   `CONTACT_THICKNESS` behind the depth shadowing it, faded by `CONTACT_FADE` along the march.
   (Since ADR 0039's amendment its Bayer offset moves on by one each TAA frame, so a still's
   samples average it.)
   The sun's goes in as the least of it and the cascade shadow; the lamp's on that lamp's light
   alone (`lights.wgsl`'s private `lamp_contact`, matched by position).
8. **The water's mirror**: `clear.wgsl`'s water traces its reflection through the pyramid
   (48 steps) and reads the lit pass's colour it already copies (ADR 0028), over the mirrored
   room it had. The sea is not in the prepass, so no ray meets it; rays that miss keep the
   probe or the sky.
9. **Settings.** `Renderer::indirect: IndirectSettings` — `quality` (`IndirectQuality`
   Low/Medium/High: slices, steps, rays, blurs) and `ao`, `reflections`, `bounce`,
   `contact_shadows`. An off part clears its target to neutral (visibility 1, no reflection,
   no bounce, lit) and costs a clear. The game maps its graphics preset onto it
   (`applied::indirect`): Low has GTAO only, Medium adds the reflections, High all of it, as
   `graphics_quality::turns_off` already said for HDRP's `Ssr`, `Ssgi` and `ContactShadows`.
   The history is drawn only when the reflections or the bounce read it.
10. **Bindings.** The frame group gains 15 (`ScreenU`: last frame's view-projection, the depth
    lens, sizes, the eye, steps, which parts are on, their strengths and the contact lamp), 17
    (reflections), 18 (bounce), 19 (contact), 20 (the pyramid, unfilterable), 21 (the probe's
    SH); binding 4 is GTAO's. Shared WGSL is `screen.wgsl` (in `pbr_source` and the passes:
    reconstruction, octahedral normals, the pyramid march) and `screen_pass.wgsl` (the passes
    alone: the fullscreen triangle, the history read, the bilateral blur). The ScreenU layout
    is held to naga's in a test.

Tuning constants, named in the Rust modules and the shaders (the lead tunes on the GPU):
`AO_RADIUS` 0.6 m, `AO_FALLOFF` 0.6, `AO_POWER` 2.2, `AO_STRENGTH` 1; `SSR_STRENGTH` 1,
`SSR_THICKNESS` 0.15 m (+0.015/m), `SSR_MAX_ROUGHNESS` 0.6, `SSR_FADE_FROM` 0.4 (0.35 and 0.2 since
ADR 0052; and the contact lamp is never one at the eye); `GI_STRENGTH` 1,
`GI_REACH` 4 m, `GI_THICKNESS` 0.5 m, `GI_FIRST_MIP` 2, `PROBE_IRRADIANCE` 1;
`CONTACT_STRENGTH` 1, `CONTACT_SUN_REACH` 0.35 m, `CONTACT_LAMP_REACH` 0.25 m,
`CONTACT_THICKNESS` 0.08 m, `CONTACT_LIFT` 0.01 m; in WGSL `BENT_NORMAL_SHARE` 0.6,
`SPECULAR_OCCLUSION` 1, `UPSAMPLE_DEPTH` 0.05, `HISTORY_TOLERANCE` 0.12, `SSR_CONE` 0.9,
`GI_CONE` 0.5, `CONTACT_FADE` 0.5, `WATER_MIRROR_STEPS` 48.

## Consequences

- Cost, estimated at 1080p High on the target laptop GPU (not yet measured): prepass normals
  0.1 ms, pyramid 0.05, GTAO with blurs 0.35, reflections 0.4, bounce 0.45, contact 0.15,
  history and its mips 0.08, the lit pass's extra reads 0.1: about 1.7 ms. Medium drops the
  bounce and contact (about 1.0), Low the reflections too (about 0.6). `Pass::Screen` is one
  plan step of ~60 begun passes, `Pass::History` one at the end (`record.rs`, held by a test).
- The first frame after a start, a resize or a part turned on has no history: no reflection
  and no bounce that frame (validity is flagged on the CPU). A camera cut shows a frame of
  reflections only where last frame's distances agree. Fast motion loses reflections near the
  screen's edges and behind what moved.
- The probe's capture draws none of it (probe faces have no screen pass, `capturing()`
  returns neutral), so the probe stays the fallback, never the screen's own echo.
- No temporal accumulation, so no ghosting and no dependence on TAA. If the TAA work adds
  motion vectors, `ss_prev_uv` (`screen.wgsl`) is the one place a history lookup reprojects;
  it may read them instead of the camera's reprojection. GTAO and SSGI could then also
  accumulate over frames for fewer rays; not done.
- Every look changes: GTAO is darker and directional where SSAO was flat; rooms gain the
  probe's irradiance and the bounce (brighter, coloured by their walls and lamp pools); wet
  decks, varnish, brass and flooded rooms mirror what stands on them; figures and crates
  gain contact shadows. Most visible in the interiors (`titanic-smoking`,
  `titanic-engine-room`, `trawler-hold`, `barque-deck`), the wet decks (`tug-deck`,
  `steamer-late`, `titanic-dusk`, `titanic-crowd`) and the flooded shots
  (`titanic-outside-sinking`). Expect the baseline to be re-accepted after tuning.
- The plating's relief is not in the prepass normal (it costs the plating's whole function in
  the prepass): its rivets are lit by their shading normal but occluded and mirrored by the
  plate's.
- Every new shader is validated by naga (`tests/shaders.rs`): `hiz`, `gtao`, `ssr`, `ssgi`,
  `contact`, `history`, `probe sh`; `screen` and `indirect` join `pbr`, `pbr skinned` and
  `clear`. CPU tests hold the pyramid's sizes, the half-size coverage, the depth lens, the
  history's validity, the quality tiers, the contact lamp's pick, the uniform's layout, the
  SH projection's coverage and the pass order.

## Amended (2026-12-11): a mirror's reflection smoothed along its edge

The filter left a face under `SSR_SHARP` as it was traced, to keep a pane's or still water's
mirror sharp. The edge of what its rays met then showed the half-size trace: in a pane of
the tug's house beside a figure, a ragged step two to four pixels deep, with one-pixel combs.

- **Such a face is smoothed where its neighbours disagree, and only there.** The filter
  takes the least and the most weight among its 3x3 on the same face; past `SSR_EDGE`'s
  first value of difference it blends toward the smoothed reflection, wholly by its second.
  Inside a reflection, and where none is met, the weights agree and the mirror is untouched.
- **Checked** on the tug at 04:00 (a pane seen from her forecastle deck) and by the fixed shots:
  five moved, by 1 to 243 pixels, all along reflections' edges (the Titanic's panes, the
  trawler's lamp glass).
