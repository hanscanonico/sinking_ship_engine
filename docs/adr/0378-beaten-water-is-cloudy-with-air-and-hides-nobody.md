# 0378 — Beaten water is cloudy with air, and hides nobody

Status: accepted (2026-12-23); revises 0350 (its clear rooms, while their water is beaten); revised by 0394 (what water is cloudy, how much it hides, its hue); extended by 0537 (it dims the light down to the floor too)

Summary: Her water is cloudy with air all through where it is deep, fast and beaten (`AIR_HIDES`, `clear.wgsl`): dark sea green, thickest under foam, whole up to a wall, so the floor is not seen through a flood; clear again as it calms; whoever is in it is still seen (`water_body`, `set_water_bodies`); pale plumes of it lost, 15 of 32; 29 of 32 blind, in the Titanic's corridor

Changes: revises 0350 (its clear rooms, while their water is beaten)

## Context

Both reviewers of ADR 0373 named the same thing in both versions: a violent flood as clear as a pool,
the floor boards, a door's trim and the lit bathroom plain through it. Air was drawn only as `MILK`, a
pale patch right under foam. ADR 0350 had kept every room but her machinery spaces clear, as the
swimmer in a fouled corridor was all but lost.

## Decision

- **Where her water is beaten, fast and over some 10 cm deep, it holds air** (`AIR_BEATEN`, `AIR_FAST`,
  `AIR_DEEP`) and hides what lies behind it by the metre (`AIR_HIDES`). Calm or shallow, it is as clear
  as before.
- **Dark sea green, not white** (`AIR_HUE`): foam and froth must stand out on it.
- **Even, thickest under foam** as the mesh has it (`AIR_BARE`), drifting by less than half
  (`AIR_UNEVEN`), and shaded by the waves' lean (`AIR_SHAPED`).
- **Whole up to a wall**, as fouled water is (ADR 0357, 0358): else its waterline faded out there.
- **Whoever is in it is still seen.** The client gives the feet of the nearest eight others in water
  (`set_water_bodies`), and what stands within a metre or so of them, off the floor, is hidden a tenth as
  much (`water_body`, `AIR_SPARES`). The floor round them stays hidden.

## How it was judged

Blind, as ADR 0253 asks: sixteen moments evenly spaced over three views of the Titanic's corridor, to
two new reviewers a round. Three rounds, the air changed after each of the first two:

1. **15 of 32**: pale plumes. Smoke under glass, with dark holes in it, and foam lost on it. Kept on the
   branch `attempt/air-in-plumes`.
2. **25 of 32**: dark and even. Its waterline faded at the panelling, and its tint was flat as paint.
3. **29 of 32**, what is merged: 5.8 of ten for realism against main's 4.4. Nobody took either for footage.

The swimmer was found lost only after the third round, by looking: the reviewers judge the water alone.
Hiding by the square of the way through did not bring him back, as he swims nearly as deep as the
floor lies. Sparing bodies came after the review; films of two of its three views are the same to 0.0 %
of their pixels, and the third differs only by its spray, as two films of main do.

## Consequences

- Goods, props and holes in a floor under a flood are no longer seen through it until it calms.
- A ninth body in the water within sight is hidden as the floor is.
- The court's films are the same and the tug's differ by 0.1 % of their pixels at most.
- No cost that could be measured: six runs of each build held at the wave's worst second, with the
  graphics card to itself. In the last three of each the machine was quiet: medians of 12.6 to 12.8 ms,
  and main's 12.5 to 12.8; the one in a hundred 27 to 28 ms, and main's 27 to 28.
- All 19 looks are the same: none of them holds beaten water near the eye.
- Named still, on both sides: foam a flat picture with no thickness; the wave a smooth hump that never
  curls or tears, with a hill at the corridor's far end; spray with few sheets or strings; hard white
  squiggles near the eye. In the new one alone: fine regular ripple lines on the smooth green by the
  right wall, and a soft dark spot by the stair door.
