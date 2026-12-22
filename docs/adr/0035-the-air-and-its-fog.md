# 0035 — The air and its fog

Status: accepted (2026-12-06); revised by 0063, 0078 (the sky's clouds)

Summary: The air and its fog

## Context

The sky was an analytic gradient with a hand-tuned twilight (`lighting.rs`'s `sky_radiance`,
`SKY_NITS`), its SH worked out on the CPU from that gradient, the sun's colour a hand-tuned
ramp over its height, the clouds a 2.5D layer lit by one scattering term, and the fog a height
fog applied per pixel as a mix toward the horizon's sky colour. Nothing of it was lit by the
sun's shadows or her lamps; the night had no stars; the far ships greyed out by one exponential
whatever the light. Against a physically lit sea and her PBR materials this read as a painted
backdrop.

## Decision

1. **A physically based atmosphere after Hillaire (2020)** (`atmosphere.rs`,
   `shaders/atmosphere.wgsl`). Earth's air: Rayleigh scattering (5.802, 13.558, 33.1)·10⁻³ per
   km, scale height 8 km; Mie 3.996·10⁻³ scattering and 4.40·10⁻³ absorption per km, scale
   height 1.2 km, Cornette–Shanks phase g 0.8; ozone absorption (0.650, 1.881, 0.085)·10⁻³ per
   km in a tent 25 km up, 15 km half-width; ground radius 6360 km, top 6460 km. `Lighting.haze`
   scales the aerosols (`HAZE_EARTH` 0.35 is Earth's). The frame's **air step** (`Pass::Air` in
   record.rs, one compute pass after the cascades and the light clusters, before the lit pass):
   - the transmittance table, 256 × 64 (Bruneton's mapping), and the multiple-scattering table,
     32 × 32 (64 directions a texel, Ψ = L₂ / (1 − f_ms)): worked out again only when the air
     itself changes (haze, albedo);
   - the sky-view table, 192 × 108 (Hillaire's latitude mapping, azimuth from the sun), 32
     steps a texel, the planet's shadow and the multiple scattering's table in it;
   - the sky's irradiance as nine SH coefficients (`air_sh`, binding 28), from 512 directions of
     the sky-view table and the sea's diffuse light under the horizon; `sh_irradiance` reads
     them. `Globals.sh` stays, unused (zeros);
   - the aerial perspective, 32 × 32 × 32 over the frustum to `AERIAL_FAR` (32 km), slices on
     the square of depth.

   The sky tables hold light over `sky_scale` (the sun's lux, by a twilight factor once it is
   down) so half floats hold the noon sky and the deep twilight alike.
2. **The sun's light from the air**: `Lighting::sun_color` is the sun outside the air
   (`SUN_LUX` 120 klx) through the transmittance to sea level, with the air's refraction
   (`AIR_REFRACTION` 0.0099 rad) and as much of its disc as stands over the horizon
   (`Atmosphere::sun_light`, CPU, the same mapping as the shader's `air_sun_at`). About 108 klx
   at 38°, 60 klx orange at 4°, nothing at −1.5°. The time-of-day API (`from_sun_elevation`) is
   as before. The clouds and the sun's disc take the sun at their own heights (`air_sun_at`).
   The disc is limb-darkened (`SUN_LIMB`), capped at `SUN_DISC_MOST` pre-exposed.
3. **The night**: the sky's own glow (`NIGHT_SKY_NITS`, van Rhijn's path through a layer
   `AIRGLOW_KM` up), stars and the Milky Way (`night_stars`: a cube of 6 × 512² cells, one star
   a cell drawn so the sky holds `STAR_COUNT` 9000 to magnitude 6.5, a Gaussian `STAR_PX` wide,
   coloured by temperature, twinkling `STAR_TWINKLE` by the match clock, more toward the
   horizon; fainter than 8 left out). The stars fade in as the sun goes from 2° to −4° under.
   A moon (`moon_disk`, `Lighting.moon_dir`, `moon_lux`, phase from the sun's side) is drawn
   only when `moon_lux` > 0: the default is 0, the moonless night of 14 April 1912. Moonlight
   lights only its disc; nothing on the surfaces.
4. **Clouds lit from the air** (the 2.5D layer stays, its shapes and `cloud_sun_shadow` as
   before): the sun at the cloud's height, `CLOUD_OCTAVES` (4) octaves of multiple scattering
   (Wrenninge's: extinction ×`CLOUD_MS_EXTINCTION`, contribution ×`CLOUD_MS_CONTRIBUTION`,
   eccentricity ×`CLOUD_MS_ECCENTRICITY` per octave), the powder term, a silver lining from the
   two-lobe phase, the sky from the SH. `CLOUD_SUN_GAIN`, `CLOUD_SKY_GAIN` for tuning.
5. **Volumetric fog** (`shaders/fog_volume.wgsl`): froxels 160 × 90 × 64 from `FOG_NEAR` (1 m)
   to `FOG_FAR` (20 km), slices growing exponentially (under 2 m deep at 10 m). The medium is
   `Lighting`'s height fog (`fog_*`: density, falloff, base, most opacity). `inject` puts in
   each froxel its extinction and the light it scatters: the sun past the shadow cascades (one
   comparison tap) and the clouds' shadow, dimmed by the fog toward it (her rigging and smoke
   cut shafts), Henyey–Greenstein `FOG_PHASE_G` 0.6; the sky's mean light; the open air's lamps
   (`LAYER_OPEN_AIR` only) from their light cluster, with their cone and cube shadow. Each
   froxel's sample is moved by a fixed interleaved-gradient pattern (`FOG_JITTER_XY`), not by
   time; `integrate` blurs each slice by a 3 × 3 tent and adds the column up from the eye,
   exactly over each slice's extinction. No temporal reprojection: a still frame is still, and
   nothing depends on TAA. Strengths: `FOG_ALBEDO`, `FOG_SUN_GAIN`, `FOG_LAMP_GAIN` (1).
6. **Aerial perspective in place of distance fog**: `fog_lit` (pbr, ocean, sprites, clear and
   the windows) reads both volumes at the fragment (`air_between`): the fog in front, the air's
   light behind it; it returns the same (colour, opacity) as before so its callers are
   unchanged. The sky pass adds the fog to its far end over the sky-view table (`sky_fogged`);
   the air's own light is already in the table. A probe face's capture keeps the analytic
   height fog (`fog_height`): its view is not the frustum's.

The frame bind group gains bindings 22 to 28 (the `Air` uniform, transmittance, sky view,
aerial, fog, a sampler, the SH), after the screen's 15 to 21 (ADR 0036); the multiple-scattering
table is bound at 29 in the air step only, whose own groups are its business. 30 and up are
free.

## Consequences

- Cost, estimated (not yet measured): the sky view about 2.4 M medium samples, the aerial
  perspective 64 k, the fog inject 0.92 M froxels (one shadow tap, a cluster walk), the
  integrate 14 k columns of 64 slices with 9 loads each; lookups 2 trilinear 3D samples per
  lit fragment. About 0.4 to 0.8 ms at 1080p on an RTX 5070 laptop; the transmittance and
  multiple-scattering tables only when the haze changes.
- With the screen's indirect light (ADR 0036) the pbr and clear pipelines bind 17 sampled
  textures in the fragment stage, over wgpu's default limit of 16. The device asks for
  `gpu::SAMPLED_TEXTURES_PER_STAGE` (32, or what the adapter offers when fewer;
  `gpu::required_limits`, which tests/noop_frame.rs shares): D3D12 offers at least 64.
- Every look changes: the sky's colours and brightness, the sun's colour and the light on
  everything, the clouds, the ambient (the SH), the fog and the far ships; the night shots show
  stars. The looks baseline is to be retaken.
- The fog's sun shafts are as sharp as the cascades and the froxels allow; a thin rope in the
  near field is lost under the 12-pixel froxel. Lamps inside her do not light the fog.
- The client does not tie the dusk's haze to the fog; `Lighting.fog_*` is its own as before.
- The stars need an exposure lower than the dusk's floor to show bright; at the clamp they are
  faint points.
- Deterministic: a function of the frame's light, the camera and the match's clock; no wall
  clock, no temporal state.
- Tested on the CPU: the transmittance straight up and Kasten–Young's airmass at 4, 10, 38°,
  the sun at sea at noon and dusk, the table mappings' round trips, the fog's slices, the
  uniform's packing against naga's layout of `Air`, determinism; naga validates
  `atmosphere.wgsl` and `fog_volume.wgsl` (`tests/shaders.rs`); `tests/noop_frame.rs` builds
  the renderer and records frames at four sun heights on wgpu's noop backend, which checks
  every layout, bind group and pipeline without a GPU.
