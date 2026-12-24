# 0463 — Churned water hides a rail as it hides its wall

Status: accepted (2026-12-24)

Summary: Water cloudy with air hid only what stands upright close behind it (ADR 0452), so a handrail's top, which lies level, passed for a floor and was looked through to in hard straight lines; what lies more than some 0.1 to 0.2 m above the water's own floor (`PROUD` in `clear.wgsl`) is now hidden as a wall is, people apart; a repair, not held to the 24 of 32

Changes: extends 0452

## Context

A wave heaped over the rail beside the eye was named by a blind reviewer as the worst spot of the set: "a smooth,
glassy green hump with hard straight dark lines, like plastic over the panelling". Its mirror, its own light and
what is seen through it were filmed apart: the lines were the rail, a few centimetres behind.

## Decision

- Told by height over the floor, not by the face's slope: the mesh knows its water's depth up to 0.5 m.
- Whoever is in the water is spared (`somebody_seen`): the first build hid a swimmer's back.

## Consequences

- A dark patch with a hard edge stays on that hump: it is in the lamps' light alone, the wall's and rail's shadow.
- Furniture just under churned water is hidden too. Calm water is as it was.
- No cost could be told from the runs' own spread, over the corridor's wave (1600x900, two runs each, alone, the
  order swapped): the `clear` pass took 6.35 and 7.29 ms with it, 6.70 and 6.43 without.
