# 0033 — The sea summed by FFT in three cascades

Status: accepted (2026-12-06); revised by 0167, 0613 (the wind, what foams); revised by 0657 (which waves are shared, and how many); revised by 0664 (the chop of 1 to 6 m, how many are shared)

Summary: The sea summed by FFT in three cascades

Changes: supersedes 0021's and 0024's Gerstner sea; drops 0021's gust noise

## Context

The owner judges the look worse than the Unity HDRP version, whose sea is HDRP's Water System.
Ours (ADR 0021, 0024) was twelve Gerstner waves fanned round the wind plus ten shading ripples.
Twelve plane waves in perspective read as what they are: their crests run to vanishing points
on the horizon, so their shading drew fan-shaped streaks out from the eye, and the surface was
too regular, plastic. HDRP sums thousands of waves by FFT in a few bands. The sea's height must
stay a function of the place and the sea's clock alone (shots are compared pixel by pixel), and
what floats (`drawing::swell`: wreckage, flotsam, swimmers) must ride the sea drawn.

## Decision

1. **A spectrum made on the CPU** (`shoal_render::ocean_spectrum`): JONSWAP for a wind speed and
   a fetch (Hasselmann's α and peak frequency; fully developed past a dimensionless fetch of
   22 000), spread `cos^{2s}(θ/2)` with Hasselmann's frequency-dependent `s`, plus a narrow
   swell (a Gaussian in frequency, `s` = 24) of its own height, wavelength and way off the
   wind. Deep-water dispersion with surface tension. Each lattice wave's complex height at rest
   `h0` is a complex Gaussian from an integer hash of the seed, the cascade and the signed
   lattice point (Box–Muller, in double precision): the same settings make the same sea to the
   bit. `ω` is rounded to whole turns in `SEA_PERIOD` (400 s), so the sea repeats exactly after
   it and the GPU takes every phase from the period's fraction gone (`cycle_of`, in double
   precision on the CPU), never from a large time.
2. **Three cascades**, 256² each, patches 250 m, 37 m and 5 m (ratios far from whole numbers,
   so the tilings never line up). Their bands meet at six of the next one's wavenumber steps:
   the first holds every wave longer than about 6.2 m, the second down to 0.83 m, the third
   down to 4 cm. A wave lies in one cascade only.
3. **On the GPU each frame** (`ocean_sim.rs`, `ocean_sim.wgsl`, `ocean_mips.wgsl`), recorded in
   the SSAO step before the lit pass, only while a sea is drawn: the spectrum turned on to the
   sea's clock (`h0 e^{−iωt} + conj(h0(−k)) e^{iωt}`) and multiplied out into the spectra of
   eight real fields packed two to a complex number (sideways x and z; height and ∂Dx/∂z;
   the height's slopes; the shift's stretch ∂Dx/∂x, ∂Dz/∂z); an inverse FFT along rows and then
   columns, a row in one workgroup (256 threads, bit-reversed load, eight rounds of
   butterflies in workgroup memory); a resolve into two Rgba16Float texture arrays (a layer a
   cascade): displacement (x, height, z, foam) and derivatives (slopes, stretch); their nine
   mips by a 2×2 mean. Choppiness `λ` shifts each wave toward its crest as a Gerstner wave of
   steepness `λ` does.
4. **Foam from the Jacobian**, kept: `J = (1 + ∂Dx/∂x)(1 + ∂Dz/∂z) − (∂Dx/∂z)²` per cascade;
   fresh foam where `J < FOAM_BELOW`, whole `FOAM_WIDTH` under it; each texel keeps
   `max(old · e^{−dt/FOAM_FADE}, fresh)` in a buffer, `dt` the sea's clock since the last sum.
   With the clock standing (a shot drawn again) the foam is the same; when it goes back, it
   starts afresh. The fragment sums the swell's and the chop's foam (the ripples' none) as the
   cover of ADR 0021's foam pattern; the gust noise that clumped whitecaps is gone (the wave
   groups clump them).
5. **Drawn** (`ocean.wgsl`): the polar grid (now reaching 100 km, so the sky never shows under
   its rim) displaced by every cascade, each read at the mip whose texel is as wide as the grid
   cell; the fragment reads slopes, stretch and foam at the mip as wide as the pixel's reach on
   the water, its longest way (ADR 0021: so a wave across the view is filtered as much as one
   along it, and nothing streaks to the horizon). The normal is the slopes over the stretch.
   The slopes a mip drops (waves shorter than three pixel reaches) and those faded out far off
   go into GGX's alpha², read from a table of the spectrum's own slope variance under 32
   wavelengths (`Spectrum::slope_table`); the base roughness (0.05) is the ripples under 4 cm.
   The sky's reflection (`sky_with_clouds_rough`, blurred by alpha), rough Fresnel, the sun's
   GGX (alpha² never under the sun disc's), the body colour, the contact foam from the prepass
   depth's copy and the lying patches are ADR 0021's and 0024's. Thin crests glow in the
   scatter colour (HDRP's scattering colour), by their height over the mean against the sea's
   significant height, more edge-on, most toward the sun, a little from the sky
   (`SCATTERING`). The last three pixels under the horizon blend into the sky drawn just over
   it, so the two meet without a seam.
6. **What floats rides the drawn sea (option b): the first cascade is shared.** The first
   cascade is sparse by construction: of its lattice's ~5000 waves only the `SHARED_WAVES`
   (160) largest are kept, each grown by the variance of the dropped waves nearest it in
   wavevector (the height's variance kept, its spectrum's shape nearly). `OceanSettings::waves`
   lists exactly those, largest first, as Gerstner waves (`steepness` = choppiness); the client
   copies them into `drawing::swell` (`swell_of`, `MAX_WAVES` = 160) and people's swell. So the
   CPU and the GPU sum the same waves longer than 6.2 m: they agree to float rounding and the
   textures' half floats (about a millimetre; tested, `ocean_spectrum` sums the patch by a CPU
   copy of the shader's FFT and by sines, within 5 mm). What the CPU leaves out is the chop and
   the ripples: 4.7 cm rms by default (`Spectrum::unshared_rms`, under 6 cm tested; three
   standard deviations about 14 cm, in waves shorter than 6 m that most pieces span). The
   CPU's face takes its shift back off by the 40 largest waves (`SHIFT_WAVES`), sums the 160
   with a quick sine (`drawing::swell::sin_cos`), and drops far waves as the vertex stage's
   mips do (`Swell::shares`: a box as wide as the grid cell, `sin(πx)/(πx)`).
7. **The strengths are named constants** in `ocean.rs`, the defaults of `OceanSettings`:
   `WIND_SPEED` 6 m/s (top of Beaufort 3), `FETCH` 50 km, `SWELL_HEIGHT` 0.4 m,
   `SWELL_WAVELENGTH` 120 m, `SWELL_ANGLE` 0.45 rad, `CHOPPINESS` 0.8, `FOAM` 0.7,
   `FOAM_BELOW` 0.82, `FOAM_WIDTH` 0.25, `FOAM_FADE` 3 s, `SCATTERING` 1.0, `SEED` 1912.
   The sea is calm to moderate, a North Atlantic night or day short of a gale: significant
   height about 0.97 m all told, no single wave over 7 cm, its slopes' variance 0.028 (Cox and
   Munk's for 6 m/s is 0.034, with the ripples). `OceanSettings` loses `swell_amplitude` and
   gains `wind_speed`, `fetch`, `swell_height`, `swell_wavelength`, `swell_angle`, `seed` and
   `scattering`.

## Consequences

- Cost (estimated; the lead measures): the sum is about 0.1–0.15 ms on an RTX 5070 laptop
  (five dispatches over 3 × 256² texels, the FFT's rows and columns in workgroup memory, eight
  tiny mip dispatches); the sea's fragment reads six texels and drops the ten ripples' sines,
  about as costly as before. Under 0.5 ms all told at 1080p. Memory: 6.3 MB of FFT buffer,
  3.1 MB of spectrum, 0.8 MB of turns and 0.8 MB of foam, two 2.1 MB texture arrays.
- The spectrum is made on the CPU when the waves' settings change (tens of milliseconds once)
  and kept (`ocean_spectrum::spectrum`, one entry): the client asks for the waves every frame.
- Pieces afloat cost four samples of 160 waves (and 40 for the shift's two rounds) per piece
  per step: about 0.2 ms a frame at 18 pieces, with the quick sine.
- The sea's foam alone keeps state between frames (a buffer), but it is a function of the
  clock's values drawn: a shot (time 0 every frame) is the same however many frames it took.
- The sea repeats every 400 s of its clock, and its first cascade every 250 m; the other two
  cascades never line up with it.
- Every looks shot with the sea in view changes: `titanic-menu`, `titanic-outside-sinking`,
  `titanic-crowd`, `steamer-late` most; the deck shots (`titanic-deck`, `steamer-deck`,
  `tug-deck`, `barque-deck`, `ferry-car-deck`, `freighter-deck`, `small-titanic-deck`,
  `titanic-dusk`) where the sea shows past her rails; wreckage and swimmers in the water float
  on the new waves. The rooms (`titanic-engine-room`, `titanic-smoking`, `trawler-hold`,
  `titanic-near-seat`) change only if a probe or a window shows the sea.
- Every shader is validated by naga on the CPU (`tests/shaders.rs`: `ocean sim`,
  `ocean mips` on their own); the `Ocean` and `Sim` uniforms are tested against naga's layout.
