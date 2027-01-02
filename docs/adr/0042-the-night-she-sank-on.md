# 0042 — The night she sank on

Status: accepted (2026-12-06); amended 2026-12-07; revised by 0095, 0099, 0126, 0158, 0167, 0168, 0434 (a door's lamp in its cage), 0563 (a lantern lights little), 0613 (her glow on foam), 0660 (a rough sea mirrors no stars), 0662 (her long glow's glint)

Summary: The night she sank on

## Context

The Titanic sank at 02:20 on a moonless, starlit, flat-calm night with her lights burning until
a minute or two before the end: the look the subject is known by. The game had an afternoon and
a dusk (`drawing::dusk`), and no night. The engine had most of a night sky already (ADR 0035:
airglow, `night_stars`, the Milky Way, a moon left dark), but the sea's mirror held no stars,
nothing lit the fog, the sea or the clouds from a lit ship seen from without, the meter's
default range (EV100 2 to 16) could not open far enough for starlight, and the dusk's exposure
limits were never applied by the client. Her lit panes (`drawing::lit_panes`, Unity's
`LitPanes`) and the lights on her open decks (`drawing::deck_lights`) were ported but had no
client glue: from outside, only her hull's ports (ADR 0038's `ports_lit`) glowed.

## Decision

### The time of day (game/drawing/src/dusk.rs, game/client)

1. `TimeOfDay::Night` (code `night`, name "Night"; "Nuit", "Noche"): the sun `NIGHT_DEG` (−28°)
   under the horizon at `NIGHT_BEARING_DEG` (314, the north-east under her starboard quarter:
   41.7° N, declination +9.8°, the local hour 02:27), no moon, `NIGHT_CLOUDS` (0.12) of thin
   cloud (`NIGHT_CLOUD_THICKNESS` 5 against the day's 16), the eye's rods at `NIGHT_PURKINJE`
   (0.5). `--time=night` (or `--time night`) sets it over the settings, in the window and in a
   shot; the settings menu and the main menu list it. The sun may be drawn down to
   `applied::SUN_LOWEST` (−30°).
2. **Exposure**: at night the camera's automatic exposure is held to `NIGHT_EXPOSURE` (EV100 −5
   to 8, `applied::exposure`); by day and at dusk it stays Shoal's default, as before. At the
   floor the starlit sky (about 0.0003 nits) shows blue-black, a magnitude-0 star some twenty
   times white and a sixth-magnitude one a twentieth; under her deck lamps the meter rises a few
   stops and the faint stars go, as the eye's do; in her rooms it rises to their own range.

### The sky and the sea (shoal_render: common.wgsl, ocean.wgsl)

3. **Stars in mirrors**: `sky_with_clouds_rough`, which the sea and her panes reflect, adds
   `night_stars` (stars and Milky Way) behind the clouds at the mirrored ray, times
   `STAR_MIRRORED` (1). A star is drawn no wider than `STAR_MOST_WIDE` (0.002 rad, half a cell
   of the star cube), so the 3 × 3 cells searched hold all of it: a rough mirror breaks a star
   into glints rather than smearing it out. By day `night_stars` returns at once (the stars'
   strength is 0 above 2° of sun).
4. The night clouds are the same layer, few and thin: their undersides lit by the sky's SH
   (next to nothing) cut the stars out where they pass, and are lit from below by a lit ship
   (5).

### A lit ship's long glow (`Lighting::glow`, atmosphere.rs, common.wgsl)

5. `Lighting` gains a **long glow**: a line from `glow_from` to `glow_to` sending `glow` lumens
   (rgb) every way along it, never nearer than `glow_radius`. The `Air` uniform carries it
   (`glow_from`, `glow_to`, `glow_light`: candela a metre). `glow_fluence` sums each metre's
   inverse square along the line in closed form. It lights:
   - **the fog** (`fog_volume.wgsl`'s `inject`): through the fog's phase toward the line's
     nearest point, times `FOG_GLOW_GAIN` (1): she sits in her own haze. The open air's lamps
     already lit the fog from their light cluster with their cone and cube shadows (ADR 0035);
     her deck lights (8) are such lamps now.
   - **the sea** (`ocean.wgsl`'s `sea_glow`): its light into the water in the water's colour
     (`SEA_GLOW_BODY`), and its glitter, GGX over the sea's own roughness from the point of the
     line nearest the mirrored ray (Karis's tube light), its lobe widened by the line's reach
     and its length and normalised by as much (`SEA_GLOW_GLINT`): a streak down the water under
     her, as long as the waves are rough. The sea is not in the prepass (ADR 0036), so the
     screen's reflections never reached it; this is her lights in it.
   - **the clouds' undersides** (`cloud_layer`): the line's light at the cloud's height times
     `CLOUD_GLOW_GAIN` (1) and `CLOUD_GLOW_ALBEDO` (0.8) over π.

   Every use is behind one uniform branch (`glow_on`): a black glow costs nothing.
6. The client sets it at night (`client/src/night.rs`): a line along her length at her decks'
   area-weighted mean height plus `ABOVE_DECK` (1.2 m), each end on the piece of her it lies on,
   cut at the sea; `dusk::GLOW_LUMENS` (600) lumens a metre of her (some ten thousand
   sixteen-candlepower lamps in the Titanic, a tenth of their light leaving through her glass)
   times the share of her rooms lit (`paints::ports_lit`) and her mains (9), in her lamps'
   colour off her rooms' lining; `GLOW_REACH` (8 m) its nearest.

### The rods (tonemap.wgsl)

7. **The Purkinje shift**: the tonemap reads the exposure state (binding 5) for each pixel's
   absolute luminance; where it falls from `MESOPIC_TOP` (3 nits) to `MESOPIC_FOOT` (0.001) the
   rods take over (on a log scale), up to `Lighting::purkinje`: their light is the scotopic
   luminance (Larson, Rushmeier and Piatko 1997, from CIE XYZ, white's kept), seen in
   `PURKINJE_TINT`. Reds go dark and blues hold up in the starlight; her lamp-lit glass keeps its
   colour. 0 by default: nothing changes by day.

### Her lights (game/client)

8. **Her lit panes and deck lights, wired.** `lit_panes.rs` shows the panes `port_fittings`
   sets down apart, one group to a cell, while the pose has the cell lit (hidden once flooded),
   in one of three materials (her generator's glow, her emergency's, the day's alone) written
   again only when the day or her mains change them (`lit_panes::light`). `deck_lamps.rs`
   draws her door lamps (a well glass `GLASS_RADIUS` 0.07 m) and her lanterns
   (`deck_lights::lantern`'s boxes), each glass glowing as its power, and lights those within
   `deck_lights::REACH` (40 m) of the eye as open-air lamps (a door's a point, a lantern a spot
   across its arc), which the fog takes up. Her hull's ports (`ports_lit`) are 1 at night: the
   day's glow is gone and every cell her power reaches is lit.
9. **Her power failing**: `dusk::mains(time, tick, end_tick)` is 1 but at night, where from
   `FAILING_FROM` (0.9) of her sinking her lights sag toward `BROWNOUT` (0.5) as the square of
   the way to `OUT_AT` (0.98), flicker down to `DIP` (0.25) for `FLICKER_TICKS` (4) at a time,
   up to `FLICKERS` (0.35) of the time at the last (an integer hash of the tick), and are out
   from `OUT_AT`. Her lamps' lights, her deck lights', her ports', her lit panes' and her glow
   are scaled by it; a lamp's glass shows as on her emergency power under `MAINS_DIM` (0.4) and
   dark at none (`lamps::mains_power`). This lies over the sim's own power (its generator
   drowning, its emergency cells), presentation only: a function of the tick.
10. **A shot** draws her lit panes, her deck lights and the night's exposure and glow only with
    `--time` argued, so the looks' other shots are as they were. `titanic-night` is
    `titanic-outside-sinking` with `--time=night` (tick 9000 of 33 372: down by the head, every
    lamp lit).

## Consequences

- Cost by day: none in the shaders (two uniform branches not taken and `night_stars`' early
  return per sea and pane pixel); the tonemap's branch on `purkinje`. In the window, the lit
  panes' and deck lights' items every frame (a few hundred instances of shared meshes), and her
  deck lights within 40 m as lamps. At night: the star search (9 cells, hashes) on every sea
  and pane pixel, the glow's closed form on every sea pixel, froxel and cloud pixel (two atans),
  the tube glint on the sea (one GGX); estimated under 0.3 ms at 1080p.
- In the window her lit panes now glow at dusk and dimly by day as `lit_panes` intends (#195,
  #217, #275), and her deck lights show: every time of day's look in play changes there. The
  looks' shots do not (10), but for the new `titanic-night`; the baseline takes it on
  `--accept`.
- The glow is one line down her middle: it lights the sea on her far side as on her near, and
  through her hull; its glitter is a band, not her ports one by one. Her ports' own reflections
  in the sea are not traced. A flat-calm sea (the night's) is not set: the sea is as rough as by
  day, which breaks the stars' reflections into glints and lengthens her glow's streak.
- Lamps inside her still do not light the fog (ADR 0035); her glow stands in for what leaves
  her through her glass. The screen's bounced light (ADR 0036) already carries her panes' glow
  onto her decks within `GI_REACH` (4 m) at High.
- Not run on a GPU here: naga validates every shader, `tests/noop_frame.rs` records a night
  frame with a glow and the rods' shift, and the seascape example's `_night` view was drawn on
  WARP (D3D12's software adapter), which compiles every pipeline through FXC. Every strength is
  a named constant for the lead to tune on the GPU.

## Amendment (2026-12-07, tuned on the GPU)

At `FOG_GLOW_GAIN` 1 her glow lit the whole of the night's 9 km haze: her black hull read beige
through it and the sky went brown. It is 0.4 now: a halo round her that sets her funnels off
against it, a blue-black sky over. `SEA_GLOW_GLINT` is 0.7: at 1 her streak down the water
outshone her own ports.
