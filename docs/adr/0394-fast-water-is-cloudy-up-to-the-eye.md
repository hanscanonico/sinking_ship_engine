# 0394 — Fast water is cloudy up to the eye, and its mirror fades past the frame's sides

Status: accepted (2026-12-23); revised by 0406 (how deep and how fast water is cloudy, how much it hides where thin), revised by 0424 (its hue); extended by 0537 (and the light on its way down)

Summary: Deep beaten water is cloudy with air from 0.3 m/s and wholly so at 1.2 (`AIR_FAST` in `clear.wgsl`), hides 4.5 a metre for 2.6, comes in from 8 to 35 cm deep and is paler where it is thicker, so no clear floor lies beside opaque green; a mirrored look out of the frame's side is believed less the further out it points, as one over its top was, where it drew hard-edged pale patches; 31 of 32 blind, in the Titanic's corridor

Changes: revises 0378 (what water is cloudy, how much it hides, its hue), extends 0355 (looks over the top fade: now past the sides too), 0388

## Context

Reviewers named two faults in both versions, round after round: water near the eye as clear as a pool
a step from opaque green, and reflections in flat patches with hard edges, "camouflage".

The first is a limit in metres a second set on the flood ADR 0382 found pumped, as ADR 0388's and 0390's
were, and a depth of 20 cm that hid two fifths of the floor at most.

The second was found by painting each branch of `water_screen_mirror` its own colour. A look that left
the frame by its side kept its full weight, however far out it pointed; its neighbour, a little steeper,
left by the top and had next to none, or pointed back past the eye and had none at all.

## Decision

- Air from 0.3 m/s, whole at 1.2 (0.4 and 2.0 before), in water beaten 0.1 to 0.6 (0.2 to 0.9).
- It hides 4.5 a metre (2.6), but comes in from 8 cm deep and is whole at 35 (6 and 20).
- Its hue goes from 0.65 of `AIR_HUE` where it is thinnest to 1.35 where it is thickest.
- A look out of the frame is trusted by how far past its top and its sides it points, together
  (`MIRROR_OVER`), and eases to that over the last 15 % of the frame's width (`MIRROR_IN_SIDE`).

## How it was judged

Blind against ADR 0390's water, two new reviewers a round:

1. **23 of 32**, one short: the air alone, from 6 cm deep and of one hue. A green stain ended softly over
   clear shallows, broad green was flat as paint, and the mirror's patches showed the more on it.
2. **31 of 32**, what is merged: 6.0 of ten for realism to 5.1.

## Consequences

- The swimmer in the corridor's `wade` film is about as clear as before (`AIR_SPARES`, `FOAM_SPARES`).
- The squash court's films and the tug's are the same, to 0.1 % of their pixels.
- Left to do, as they named it: foam is a flat picture with round holes and no thickness, water is
  smooth rounded humps with ribbon-like glints, its shallow edge is still clear beside the torrent, and
  bright trim shows through it as orange streaks.
