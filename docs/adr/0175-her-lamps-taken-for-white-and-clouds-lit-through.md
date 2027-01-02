# 0175 — Her lamps taken for white, and clouds less milky within

Status: accepted (2026-12-17); revised by 0658 (the clouds' light from a low sun)

Summary: Her lamps taken for white, and clouds less milky within: the meter reads the frame's warmth and the film takes off a share of it, a low sun's gold spared; a cloud's later orders of scattering weaker

Changes: revises 0158 (the film, the clouds' light)

## Context

A room lit by her lamps came out one amber wash: the lamps' light is that warm, but an eye in such a
room soon takes it for white, and tile, paint, brass and skin keep their own colours. Clouds had the
opposite fault: the light scattered many times within them hardly fell with depth, so their bases
were a flat grey-brown.

## Decision

1. **The exposure's meter reads warmth too.** Beside the light's amount it sums `log2(red / blue)`
   over the same pixels, and eases toward it as it eases the exposure (`WhiteBalance`: `speed`).
2. **The film takes off a share of it** (`balanced` in `tonemap.wgsl`): nothing under `spare` stops,
   then `share` of what is over, up to `most`. The gains are normalised, so the light's amount is
   the exposure's alone. It acts before the night's blue (ADR 0158), which is left as it was.
3. **A low sun's gold is spared** (`dusk::warmth_left`): as the sun nears the horizon, `spare` rises
   to `GOLD_LEFT`, so a dusk deck stays gold while a lamplit room at noon reads white.
4. **Clouds**: each order of scattering brings 0.55 of the last, not 0.7; the sun's share and the
   sky's at the base are raised to match, so tops are bright and bases take the sky's colour.

## Consequences

- `shoal_render` balances only when asked: `Lighting::white_balance` is `None` by default.
- A fixed exposure is unbalanced, and a shot's first frame starts balanced, as it starts exposed.
- Every lamplit and every clouded shot of the looks changes.
