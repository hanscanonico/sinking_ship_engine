# 0048 — Where the sea meets her

Status: accepted (2026-12-07); revised by 0167, 0420, 0613 (foam torn both ways), 0617 (what is wet), 0628 (what of the foam slides)

Summary: Where the sea meets her

Changes: replaces 0021's hull contact foam and 0016's sea-wet band

## Context

The owner judges the look worse than the Unity HDRP version, and one gap is where her hull
meets the sea. In `titanic-outside-sinking` (down by the head, bow low) her hull just cut a
flat sea: no foam line along her waterline, no wet band on her plating, nothing where her
sinking bow met the surface, nothing as she settled. HDRP's water had foam generators, water
decals and object-sea contact; Unity's port also wetted her plating (`HullWetness`, drying
over 150 s) through a decal.

What we had: ADR 0021's contact foam, a band where the opaque surface behind the sea (the
prepass depth's copy) lies within 0.35–1.5 m of water along the view; and her open-air items
wet (`Wet`, ADR 0016) to a flat 0.6 m over the mean sea, dry the moment the sea left them
(`drawing::wetness::HullWetness`, Unity's memory, was ported but never drawn).

The depth band is the right tool for small things (a swimmer, a piece of wreckage, the berg)
but it does not read on her from outside: the shot's eye is ~250 m off and ~11° over the sea,
where a metre of water out from her side is under a pixel tall on screen. It sees only the near
side of whatever stands behind the water (the sea beyond her bow, past her silhouette, has
nothing behind it), and it knows nothing of how she moves. Her plating's band was flat
against waves that rise and fall a metre round her.

## Decision

A frame-level uniform of what the sea and her plating need of each other
(`shoal_render::sea_contact`, `sea_contact.wgsl`, frame bindings 34–36), and a hull afloat given
by the client each frame (`Renderer::set_hull_afloat(Option<HullAfloat>)`).

1. **What the frame carries** (binding 34, `SeaContact`, 752 bytes): the sea's mean level,
   whether it is drawn, its significant height and its three cascades' scales; and, when a hull
   is given, the world to her ship space, her plan at the waterline at `HULL_STATIONS` (32)
   stations from her aft end to her fore (half-breadth, sheer, keel), her motion (a world point
   of hers now to where it stood `span` seconds ago), and her past (up to `HULL_PAST` (8) ages,
   each the world-height row of where a point of hers now stood that long ago). Binding 35 is
   the sea's displacement cascades (the same texture array the sea is drawn from, ADR 0033) and
   36 its repeating sampler: the lit pass reads the live sea anywhere.
2. **The foam round her** (`ocean.wgsl`'s `hull_skirt`), world space from her plan, so it is
   seen from every side and does not depend on what is behind the water. A sea point is taken
   into her ship space; its distance out from her lines (her half-breadth there, her ends) sets
   a band `SKIRT_WIDTH` (2.2 m) wide at rest, ragged along her (`SKIRT_RAGGED`), lace
   (`SKIRT_REST` 0.5 of a sheet). Her motion at the point gives how hard she pushes into the
   sea there: down (settling, trimming, heeling into it), out (drifting into it) and, by
   `RISE_SHARE`, up (the water pouring off what rises out). It churns `1 − e^(−push /
   CHURN_SPEED)`, `CHURN_SPEED` 0.02 m/s: measured off her schedule (`sinking/tests.rs`), a
   Titanic's bow goes down 0.04 m/s in the minute after the hit, 0.007–0.01 m/s through the
   middle of her sinking (the looks' tick 9000 is minute 5: churn about a third) and
   0.3–0.7 m/s as she plunges. As it churns the band widens toward `SKIRT_MOST` (10 m) and
   whitens to a sheet, the water under it pales with air (`SKIRT_PALE`), the ripples chop as at the
   depth band, and the foam streams out from her at `SKIRT_FLOW` (two phases of the foam
   pattern `SKIRT_FLOW_PERIOD` apart, each faded as it starts again, so it never stretches).
   Where the sea stands over her sheer (closed over her deck) it boils for `OVER_REACH`
   (1.5 m, three times that churning) and most where the sea crosses her sheer (`CROSSING`):
   the bow going under, the water pouring over her. None where her keel is out of the sea.
   ADR 0021's depth band stays for everything else that stands in the sea.
3. **Her plating wet against the sea drawn** (`Wet::sea(amount, reach)`; `pbr.wgsl`'s
   `wetness`, `sea_contact.wgsl`'s `sea_wetness`). An item marked so (her body's open-air
   items: `sinking::water::sea_wet`) is wet up to `reach` (`hull::REACH`, 0.6 m, Unity's) and
   `WET_RUN_UP` (half) of the sea's significant height more over the live sea's face at each
   point (the three cascades read there, one step back along their sideways shift: six
   samples), its top edge ragged along her (`WET_RAGGED`: streaks of the wet running down);
   and, from her past, wherever the sea stood within reach of the point over the last
   `WET_DRY_SECONDS` (150 s, Unity's `DRY_SECONDS`), dried linearly since the latest moment it
   did (found between the two ages about it, the crossing interpolated). Wet is ADR 0016's
   look: albedo toward its square, roughness toward `WET_ROUGHNESS`: a dark band with a sheen.
   The flag rides in the instance's normal matrix (column 0's w, never read for normals); the
   depth prepass, run before the sea is summed, takes the mean sea for the live one.
4. **Her track** (`sinking::plan::Track`): her whole ship's place every `TRACK_EVERY` (15)
   ticks from tick 0 to her end, read off her schedule with her plan on the match thread
   (`placed_at`, the timeline alone, else `pose_at`). The window thread reads her motion
   (`afloat::MOTION_SPAN`, 2 s) and her past (`afloat::PAST_AGES`: 2, 5, 10, 20, 40, 70, 110,
   150 s) off it at the tick drawn: a function of the tick, so a shot of a tick shows her past
   as of that tick however it was reached, and a replay sought is right at once. No state kept
   on the client.
5. **Her plan** (`afloat::HullPlan`): from her drawn shell (`HullShape`), at each station the
   widest she is at her waterline and a quarter and half way up to her sheer (where the sea
   meets her as she settles), her sheer and her keel.
6. **Once she parts** the client gives no hull (her pieces move apart; the plan is the whole
   ship's): no skirt, her plating wet against the live sea only. Before a match (the menu) she
   is given still: the rest band, no past.

Tuning constants: `ocean.wgsl` `SKIRT_WIDTH` 2.2, `SKIRT_MOST` 10,
`SKIRT_REST` 0.5, `SKIRT_RAGGED` 0.45, `CHURN_SPEED` 0.02, `RISE_SHARE` 0.5, `SKIRT_PALE` 0.8,
`SKIRT_FLOW` 0.5, `SKIRT_FLOW_PERIOD` 4, `OVER_REACH` 1.5, `CROSSING` 0.6; `sea_contact.wgsl`
`WET_RUN_UP` 0.5, `WET_RAGGED` 0.45, `WET_DRY_SECONDS` 150; `drawing::wetness::hull::REACH`
0.6; `afloat.rs` `MOTION_SPAN` 2, `PAST_AGES`, `UP_HER`.

## Consequences

- Cost. The sea: in the band round her (a few thousand pixels at the shot's distance, tens of
  thousands from her deck) the foam pattern twice (about 30 value-noise taps each, and near
  the eye, where a hole could show, two more and eighteen bubble cells); everywhere else a matrix multiply and two compares to
  reject (`dx`, `dz` > `SKIRT_MOST`). Her plating: only items marked `Wet::sea`, and the six
  cascade samples only within a few metres over the sea (a branch on height); the past is up
  to eight dot products. Under 0.05 ms at 1080p by count; the crowd frame (ADR 0044) gains one
  752-byte uniform write and nothing per figure (skinned items are never marked). One more
  sampled texture in the lit and transparent layouts (17 and 19 of 32).
- The plan's track: a `placed_at` per half second of her sinking, once on the match thread
  (the Titanic's 2477 places in 0.16 s in a debug build), 32 bytes a place.
- Every outside shot changes: a lace band of foam along her waterline (`titanic-menu`,
  `titanic-crowd`, `steamer-late`, `titanic-dusk`, `titanic-night`, and the deck shots where
  her side meets the sea), her plating's wet band following the waves, ragged; most of all
  `titanic-outside-sinking`: a wider, whiter, streaming skirt round her bow where she settles,
  foam boiling where the sea crosses her foredeck. Her past shows little at tick 9000 (she
  trims about a centimetre a minute there); it shows as a drying band on what rises out of the
  sea in the minute after the hit and as she plunges (her stern rising 0.1–0.2 m/s).
- Not done: no geometry for the bow wave (the sea's grid is metres wide at the shot's distance;
  the foam and the pale water stand in for it); her pieces after she parts have no skirt; the
  plan's breadth is the widest of three heights, so a flared bow's foam starts a little out
  from her plating at the waterline.
- Validated by naga (`tests/shaders.rs`: `sea_contact` joins `pbr`, `pbr skinned`, `clear` and
  `ocean`); the uniform's layout is held to naga's (`sea_contact.rs`), the track to her pose
  and her motion to her settling (`sinking/tests.rs`), her past's matrices (`afloat.rs`).
