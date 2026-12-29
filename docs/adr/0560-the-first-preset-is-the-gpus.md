# 0560 — The first preset is the GPU's

Status: accepted (2026-12-26); revised by 0606

Summary: a graphics quality left to the game (automatic) is Low, Medium or High by the graphics card, timed at start on a pass of its own (`shoal_render::pass_ms`, 0.3 s) and by the window's pixels (`graphics_quality::suited`); the best time is kept in the settings by the GPU's name; scripted runs, shots and tests stay on High; `SHOAL_LOW_POWER=1` runs a dev build on the integrated GPU

Changes: revises 0063 (what the automatic preset is)

## Context

`quality` was "automatic" until the player picked one, and automatic was High on every machine. A weak GPU started at a
few frames a second, and its player had to find the Graphics page at that pace.

## Decision

- **The GPU is timed, not looked up.** A list of names is never complete, and a card's memory says little of its speed.
  The pass is 1920x1080 with 24 scattered reads of a 16-bit float target and some sums at each pixel. It is drawn over and
  over for 0.25 s, since an idle GPU's clocks are low, and the best round counts. A software adapter, or a GPU that
  takes over 2 s to answer, is too slow without a time.
- **High** where a GPU holds 60 frames a second on the Titanic, the dearest ship: 20 passes a frame at 1920x1080.
  **Medium** where it does on the freighter: 12 passes. **Low** under that. Both grow with the window's pixels.
- **The best time is kept** in `settings.json` (`gpuName`, `gpuPassMs`), so the preset does not change from start to
  start. A GPU not on High is timed again at each start and its best kept: a GPU busy elsewhere reads slower than it is,
  never faster. Another GPU is timed anew.
- **The player's pick stands** whatever the GPU, as before. "Defaults" goes back to the GPU's preset.
- **Scripted runs are not timed** and stay on High: looks, films and playtests draw the same on every machine.

## Measured

At 1920x1080, a pass and a frame's GPU time (busy, ms):

| GPU | pass | frame | suited |
|---|---|---|---|
| RTX 5070 Laptop | 0.47 to 0.50 from idle, up to 0.7 just after a match | High: Titanic about 9 (ADR 0559), freighter about 6.2 | High |
| Intel UHD (the same laptop's) | 9.3 to 9.5 | Low: freighter 96 to 114; High: freighter about 400 a whole frame | Low |

Medium saves little on the RTX: about 15 % of High. Low takes a quarter to a half of High's.

## Left

- The Intel UHD plays the freighter at about 10 frames a second on Low: the best preset there is, and still too slow to
  play. Its time there goes in more than pixels, which no preset cuts.
- A pass has no geometry, so it flatters an integrated GPU: a High frame is some 43 passes on the Intel, 13 to 20 on the
  RTX. The Intel is far under every limit either way.
- The limits are set from these two GPUs. None between them has been tried, so Medium's is reckoned, not seen.
- The window's size is read at the start: a window made larger keeps its preset until the next start.
