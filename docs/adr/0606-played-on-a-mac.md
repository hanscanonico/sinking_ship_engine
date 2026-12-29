# 0606 — Played on a Mac

Status: accepted (2026-12-29)

Summary: the game runs on macOS from this checkout (`./play`, or an app made by `scripts/mac_app.sh`): on Metal the lit pass is drawn by pipelines with only what each draw asks for (`shoal_render::made`) and loops have no counter; on a GPU too weak for Low's half resolution the automatic scale goes lower with the window (`graphics_quality::low_scale`); a cluster tells its rooms, lamps of one place share one shadow lookup; the keys' marks, the language, the local time and the screen kept on ask macOS

Changes: revises 0560 (Low's scale goes with the GPU and the window), 0063 (the render scale's least is 0.25), extends 0592 (the keyboard's marks on macOS), 0594 (the screen kept on on macOS), 0114 (`./play` without PowerShell), 0045 (a face's room looked for among its cluster's)

## Context

The game built and started on a Mac, and was not playable there. On an Apple M1 (7 GPU cores, a 2880x1800 screen) Low
took 66 ms a frame on the steamer and 86 on the Titanic. `./play` needs PowerShell, which a Mac has not. The hints said
WASD on an AZERTY keyboard, times were UTC's, nothing kept the screen on in a match, and a game opened from the Finder has
no `LANG` to tell its language by.

## Decision

- **A lit pipeline with only what a draw asks for, on Metal.** Apple's GPUs give each pixel registers for the whole
  shader, taken branches or not, so few pixels are shaded at once: half of the lit pass went there. `made.rs` makes
  pipelines apart by what the draw asks (plating, a shading model, inside her, lamps, their shadows, cut out), with
  `HAS_*` constants. Each is made on a thread of its own the first time it is asked for, and the one with all there is
  draws till then. Elsewhere only the one with all is made.
- **No counter in loops, on Metal.** `naga` puts one in every loop so that none runs for ever. Ours all end, by a count
  or a value stepped towards its end: a new loop has to as well.
- **Low's scale follows the GPU.** Low was half the window's size whatever the window. Where the timed GPU does not hold
  60 frames a second at that, the automatic scale goes down, to about 960x540 drawn at the least. A scale the player picks
  stands, now from 0.25 instead of 0.5.
- **For every GPU, the same picture for less**: a cluster lists the rooms that reach it, so a face's room is looked for
  among those rather than all of hers; lamps hung from one place share a shadow and look it up once; the wakes' kernel
  adds the texels of one weight before it weighs them.
- **macOS answers what Windows did**: a key's mark (`UCKeyTranslate`), the language (`CFLocaleCopyPreferredLanguages`),
  the hour (`localtime_r`), the screen kept on (`IOPMAssertionCreateWithName`).
- **It is played from the checkout.** `./play`, `./play now` and `./play bot` need no PowerShell. `scripts/mac_app.sh`
  makes an app for the Finder that reads this checkout's art and cache, signed for this Mac only.

## Measured

Apple M1, 7 GPU cores, 2880x1800, Low, a bot's match of 45 s, median frame:

| Ship | before | after | after, drawn at |
|---|---|---|---|
| steamer | 66 ms | 23 ms | 864x540 |
| Titanic | 86 ms | 33 to 38 ms | 864x540 |

At 2560x1600 and the same half scale as before, the pipelines made apart alone took the tug from 77 to 40 ms, the freighter
from 44 to 23 and the Titanic from 76 to 44.

The 25 looks, taken on that Mac on High: with what is Metal's own switched off, at most 3 of 255 off main's anywhere and
0.000 on average; with it, 0.015 on average at most, and 0.013 % of the pixels off by more than 8.

Tried and left out: a disc of shadow taps turned as a whole, and the lamps' loop at the shader's end (no gain); four taps
rather than eight (2 ms of 48, for another picture).

## Left

- **A room under many lamps is still slow.** The steamer's engine room takes 48 ms on that M1: nearly every pixel has 16
  lamps or more listed, and two thirds are lit by 4 or more. The lamps drawn in a pass of their own would save about
  6 ms, for a second set of pipelines and draws.
- The first match after a change to the shaders is slower while the pipelines are made; macOS keeps them after that.
- No CI runs on a Mac, and the looks' baseline is Windows'. An app to give to others needs a developer's signature and its art inside it.
- What Low costs, in the passes that are timed (`LOW_PASSES`), was measured on that M1 alone: a weak PC card above 1080p
  gets a smaller scale by it too.
- Online play and a gamepad were not tried on a Mac.
