# 0270 — Skin in full shadow takes nothing of the sun

Status: accepted (2026-12-20)

Summary: Skin in full shadow takes nothing of the sun: Penner's penumbra becomes a gain on the shadow share, capped at 1.6, so its floor no longer leaks the sun's red onto skin in dark rooms (the player's hands glowed red at EV 0)

Changes: revises 0039

## Context

Skin takes the sun's shadow by Penner's penumbra (ADR 0039): a shadow share `s` lets
`s^(0.78, 0.93, 1.0)` through, so red bleeds into a shadow's edge. The curve was kept off
`pow(0, y)` by a floor, `max(s, 1e-6)`, and so in full shadow it let through 2.1e-5 of the
sun's red against 1e-6 of its blue. Under a noon sun that is some 0.2 cd/m² of pure red on
skin, more than middle grey in a room metered at EV 0: in her unlit passages and lamp-lit
holds by day the player's hands glowed red (the trawler's side passage: 20,498 saturated red
pixels on the hands; her fish hold: 6,750), and so did any face there.

## Decision

The curve is a gain on `s`, `s * min(s^(p - 1), SKIN_PENUMBRA_MOST)`, with the most it may
gain 1.6. Red reaches that at `s = 0.12`, so a penumbra is as it was down to an eighth of the
sun, and deeper in shadow skin takes `1.6 s` at most: nothing at none.

## Consequences

- The same stills hold no saturated red pixel on the hands (0 and 0).
- Looks: `ferry-car-deck` moves (159 px, the hands' creases in the car deck's shade) and is
  accepted. `steamer-late` and `freighter-flooding` are retaken with it: they were stale on
  main since the sim's contacts changed (ADR 0264), the same pixels off on main's own shader
  (1,753 and 93: people standing elsewhere, a seat more left dry).
- Lamps cast no shadow on skin and are not touched.
