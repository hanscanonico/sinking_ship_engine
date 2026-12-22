# 0002 — Physical light units, pre-exposure and automatic exposure

Status: accepted (2026-12-05); revised by 0037

Summary: Physical light units, pre-exposure and automatic exposure

## Context

The Unity version lights her rooms with 1912 filament lamps in physical units (900 lm,
2900 K, reach 6 m; `Assets/Game/ShipLamps.cs`) and lets HDRP's automatic exposure carry the
eye from a sunlit deck to a lamp-lit cabin, with floors on how far it opens in the dark
(`EyeWater.cs`: EV100 4.6 in a flooded cell, 9.4 under the sea; `Dusk.cs`). A lamp gives a
cabin some 20 lux; the sun gives a deck 100 000. No fixed exposure spans those twelve
stops, and tuning lamps in made-up units against a made-up sun would drift from the
reference at every scene.

## Decision

- **Shoal's lighting is photometric.** Directional light in lux, punctual lights in
  candela (with lumen helpers), sky and emissive surfaces in nits (cd/m²). The sun at
  noon is ~100 000 lux; the analytic sky is scaled to match.
- **Pre-exposure.** Every pass that writes the HDR target multiplies by the current
  exposure before writing, so the 16-bit float target never holds 10⁵-scale values. Bloom
  and the tonemapper work on pre-exposed values.
- **Exposure is the camera's, not the scene's:** `Renderer::exposure` is either fixed
  (EV100) or automatic. Automatic exposure meters on the GPU each frame (a log-luminance
  histogram of the HDR target, ignoring the darkest 40 % and brightest 5 %), targets
  middle grey (K = 12.5), clamps to the game's EV100 limits and adapts at separate speeds
  up and down. The value lives in a GPU buffer the shaders read; the CPU never waits on it.
- Headless captures settle exposure by metering one extra frame first.

## Consequences

- Lamp, sun, sky and emissive values are taken from the Unity sources as they are.
- glTF emissive (unitless) must be given a luminance when loaded; the asset loader owns
  that scale.
- A capture or benchmark that wants identical images frame to frame uses fixed exposure.
