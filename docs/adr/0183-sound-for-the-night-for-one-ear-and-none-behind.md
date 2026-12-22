# 0183 — Sound for the night, for one ear, and none behind another window

Status: accepted (2026-12-18)

Summary: Sound for the night, for one ear, and none behind another window: night mode squeezes the mix before the volume (`shoal_audio::Squeeze`), mono places nothing to a side and gives both their mean, the master at nothing while unfocused

Changes: adds to 0176

## Context

The game had three volumes and no other say in how it is heard. Its mix runs from a quiet sea to
a funnel's fall: right on headphones, too wide for a low volume at night or a laptop's speakers.
Placed sounds reach one ear first, so a player with one ear, or one earbud, loses half of where
things are and gains nothing for it. And the game went on sounding behind another window.

## Decision

Settings → Sound gains three switches.

1. **Night mode** (off): the whole mix squeezed before the volume (`shoal_audio::Squeeze::NIGHT`:
   above −30 dB by 3 to 1, all of it lifted 12 dB), so the volume turned down keeps its shape.
   A Titanic match's loudness, by 0.4 s windows, spans 6.9 dB between its quiet tenth and its
   loudest twentieth, not 14.0; the limiter works 0.1 % of the time, not 2.0 %.
2. **Mono sound** (off): nothing placed to a side, so no sound reaches one ear late, and both sides
   given their mean. Summing sides that differ by the ears' gap would comb the highs out.
3. **Mute in background** (on): the master at nothing while another window is in front.

Each comes in over a moment, never as a jump; off, the mix is bit for bit what it was.

## Consequences

- `Controller::set_squeeze` and `set_mono` are the engine's; any game on it has them.
- `--example listen` takes `night` and `mono`.
- Translated (es, fr).
- Judged by measurement, not by ear.
