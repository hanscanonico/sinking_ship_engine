# 0452 — Churned water hides the wall it stands against

Status: accepted (2026-12-24); revised by 0463 (a rail too); revised by 0518 (a sill is no wall)

Summary: Water cloudy with air counts as 0.8 m thicker where a wall stands behind it (`AIR_AT_WALLS` in `clear.wgsl`), for the 0.25 it shared with silt: a wave heaped against panelling by the eye was looked through for a few centimetres only, and with no foam on it read as a hump of gel; a repair, not held to the 24 of 32

Changes: extends 0406 (what cloudy water hides where thin)

## Context

Reviewers named a "smooth glassy hump" over the panelling at the left of one corridor film, "like gel" or "a
sheet of plastic". Painted apart, the water there was as full of air as the rest and had no foam, and no
swimmer was clearing it. A quarter of the wall still showed through it.

## Decision

Air gets its own share, `AIR_AT_WALLS`; silt keeps `SILT_AT_WALLS`, so the engine rooms are as they were.

## How it was judged

By eye, on films before and after: the panelling's lines are faint where they were hard. The court moves by
under 2 % of its pixels, the tug by none. It is a repair.

Together with ADR 0450's drowned floor it was put to two blind reviewers against main before both: 24 of 32
(13 and 11), realism 5.9 to 5.4. Their firm choices were by the lamps mirrored in the floor, which only main
had; of this change one said the hump was a little less seen through. They called 20 pairs too close.

## Consequences

The hump is as smooth as it was, and as bare of foam.
