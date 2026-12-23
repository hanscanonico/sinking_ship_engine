# 0381 — A skirt holds in the boot kicked up behind

Status: accepted (2026-12-23)

Summary: On her feet, a skirted figure's calf, then her thigh, is let down by the least that keeps her boot in the cloth (`skirt_hang::tuck`), and the cloth opens round the whole calf, not only where a leg crosses the hem's height; before, a boot stood out through the cloth by up to 0.37 m as she ran

Changes: none

## Context

`skirt_hang::hang` turns the skirt's eight bones out to go round each leg where it crosses the
hem's height. A foot kicked up behind is above the hem, so nothing went round it: a running or
shoved woman's boot stood out through the back of her skirt. The moves are made for trousers.

## Decision

- **The leg gives first.** `tuck` turns the calf toward straight down, then the thigh with it, in
  twelfths, and stops at the first that has the calf and the boot inside the cloth spread as wide
  as it goes. A leg already inside is not turned. Afloat nothing is: her skirt hangs along her legs.
- **Then the cloth opens** round three places down each calf, for the bones beside the leg, and by
  the corner cut between two of them.

## Consequences

- A woman in a long skirt runs with a lower kick than a man.
- Drawn only: no rule, digest or replay knows of it.
- `no_womans_boot_is_kicked_out_through_her_skirt` holds each move but those lying down.
- A skirt lying along the floor in a crawl is not held so.
