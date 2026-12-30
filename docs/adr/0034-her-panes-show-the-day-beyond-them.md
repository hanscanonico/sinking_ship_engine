# 0034 — Her panes show the day beyond them

Status: accepted (2026-12-06); revised by 0045, 0400, 0564, 0612

Summary: Her panes show the day beyond them

## Context

Her windows and portholes are fittings on a wall with no hole cut (ADR 0028, item 6). A pane
seen from inside her with the open air beyond it (`Finish::Daylight`) was an emissive constant:
`DAYLIGHT_NITS` (2500) scaled once at load by the sun's height, a pale overcast colour, the
same at every pixel. With the exposure metered for a lamp-lit room (ADR 0002: a galley's walls
some 10 nits, EV100 about 5) that is some 40 times white pre-exposed; AgX (tonemap.wgsl) holds
detail to 16.3 (6.5 stops over middle grey) and clamps each channel in log space above it, so
every pane was a flat, featureless white rectangle (the looks' `barque-deck`). Seen from the
open air a pane (`Finish::Dark`) mirrored only the analytic sky, cloudless, whose "ground"
under the horizon is a dim fraction of it: an eye on deck at a pane's height sees its mirror
look a little down, into that dim ground, so her panes were dead black (`tug-deck`).

The tonemap was looked at and left: AgX rolls the top 4 stops off to white and loses hue as it
goes; it clamps only past 6.5 stops over grey. What clips there (the open door of
`barque-deck`, a sunlit deck nine stops over the galley) is real geometry far over the room's
exposure, and a curve that kept it would flatten everything under it in every shot.

## Decision

1. **A window is a material's surface**: `Surface::Window(Window)` (shoal_render), kind 3 in
   `Material.see_absorb.w`, its `through` rgb before it; `knee`, `keep`, `wave`, `haze` in
   `see_scatter`. It is opaque: drawn in the lit pass, in the prepass, the probe's capture and
   the shadows as before (`see_through` is false). Its shading is pbr.wgsl's, glossy and dark
   (`base_color`), with two more terms from `window.wgsl` (appended to `pbr_source`):
   - **In the open air** it mirrors the open air as it is (`window_mirrored`): the sky with its
     clouds over the horizon and the sea under it, in place of the cloudless analytic sky.
   - **Inside her**, where `through` is not zero, it shows the open air beyond along the view
     (`window_through`), over what it mirrors (the room's probe, her lamps' glints, as any face
     inside her): `through × (1 − Fresnel)` of what lies that way, turned by the old glass's
     waves (`wave` radians, about 9 cm across, on the glass's own paint so they ride with it),
     with the salt on it lit by the day (`haze` of the irradiance on its outer face).
2. **What lies beyond** (`window_outside`): the sky (`sky_radiance`, the sun's disc, the cloud
   layer as the sky pass draws them) over the horizon; under it the sea from the glass's height:
   its mirror of the sky and clouds by Lagarde's rough Schlick (F0 0.02, roughness 0.12 as the
   eye sees the far sea), its deep body (the ocean's default colours) lit by the sky and the
   sun past the clouds, and the height fog from the eye to it, which hazes the horizon. A pane
   under the sea's mean face sees the dim green under it, darker the deeper. All from the
   frame's light at the match's clock: the view darkens with the dusk and is the night's dark by
   itself, and as she heels the horizon tilts in her ports. The wall's thickness hides nothing:
   the view is along the eye's ray to the infinitely far, which is what parallax a distant view
   has; no reveal is drawn.
3. **The eye adapted to the view** (`window_kept`): the view's luminance, pre-exposed by the
   frame's exposure, is kept as it is up to `knee` and over it to `keep` of its stops, its hue
   kept. A probe's capture keeps it by the frame's exposure too, so the window mirrored in the
   room is the one the eye sees. What the glass mirrors is added after, unkept: at night her
   lamps show in the glass over the dark; by day the room's reflection is lost in the view, as
   it is.
4. **Her panes** (game/client/src/kit.rs): `Finish::Daylight` is `Window(PANE)`, no emission;
   `Finish::Dark` and `Finish::Lamplit` are `Window(DARK_PANE)` (through zero: they only
   mirror; Lamplit's glow, the lit room behind it, is its emission as before):

   | | |
   |---|---|
   | `PANE_THROUGH` | 0.78, 0.82, 0.80 — old glass, a little green (about `window_daylight::THROUGH`) |
   | `PANE_KNEE` | 0.5 pre-exposed |
   | `PANE_KEEP` | 0.3 of each stop over it |
   | `PANE_WAVE` | 0.006 rad |
   | `PANE_HAZE` | 0.03 |

   With a galley at EV100 about 5 the day beyond reaches the glass some six to eight stops over
   white; kept, the sea under the horizon comes to about 1.2 pre-exposed, the sky over it 2 to
   3, the clouds about 3: through AgX the sea reads light, the sky lighter with its gradient,
   the horizon a line between them, all under AgX's white. Lower `PANE_KNEE` or `PANE_KEEP`
   darkens the view and spreads it less; 1 for `PANE_KEEP` is the camera's clipped white. `DAYLIGHT_NITS` and `KitGpu::new`'s
   daylight are gone. The light the panes let into her rooms (`daylight.rs`'s spots) is as it
   was.

## Consequences

- Cost: the window's fragments only. One cloud-layer lookup a pixel (two looking down: the
  sea's mirror and its cloud shadow), the sky, the fog; nothing on any other material (the
  branches are on the material's uniform). Nothing new is bound.
- `Finish::Dark` is the kit's for every dark glass, not only her ports' (a steel door's port,
  a skylight, a crane house's windows, a wall mirror's backing, a stowed anchor's dark part):
  all mirror the open air with clouds and sea now when they stand in it; inside her they look
  as before.
- The looks' baseline changes wherever a pane is seen: from inside by day (`barque-deck`, and
  any room shot with ports: `titanic-smoking`, `titanic-engine-room`, `trawler-hold` if their
  walls have any), from the open air (`tug-deck`, the deck shots, and her side's ports in
  `titanic-menu`, `titanic-outside-sinking`, `titanic-crowd`, `steamer-late`, `titanic-dusk`).
  The meter sees the panes kept, so a room with many ports meters a little brighter.
- A pane's view is the open air with nothing of her in it: her own deck, boats and rails
  outside a window are not seen through it. A window over her deck shows the sky and the sea
  past her. The wall's reveal is not drawn.
- The sea in a pane is the ocean's default colours and its mean face at height 0
  (`WINDOW_SEA_*`), not the live `OceanSettings`; its waves are not drawn in it.
- Deterministic: a function of the frame's light, the exposure and the match's clock.
- Every shader is validated by naga (`tests/shaders.rs`: `window` joins `pbr`, `pbr skinned`
  and `clear`).
