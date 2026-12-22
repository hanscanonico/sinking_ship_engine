# 0294 — A body slammed into her is told, heard and felt

Status: accepted (2026-12-20)

Summary: A body slammed into her is told, heard and felt: `Slammed` for a body sent by a hit that loses `slam_speed` (4 m/s) into her walls or railings in a tick; a landing's thud, its dust, a blow on the pad and a short shake of the view; no body moves otherwise, and the reference's rules tell of none

## Context

A shove sends a body at 8 m/s, a charged one at 11, and most of her is within four metres of
a wall or a railing. The body met it in silence: its speed into it was taken and nothing
said so. The shove's own blow was heard and felt; where it ended was not.

## Decision

- **The sim tells it**: `Slammed` (event 52), for a body that is `sent` (staggering, or still
  moving as a hit sent it and not yet as its input says) and loses `slam_speed` (4 m/s, in
  `brawl.json`) into her walls or railings in a tick. It carries the surface stood on and the
  stagger left. A body that walks into a wall is told of nothing; nor is one pushed by a
  crowd, which hands on 2.8 m/s at most. No body moves otherwise than before.
- `slam_speed` 0 tells of none: `reference_rules()` sets it so.
- **It is heard** as a landing's thud on the floor stood on, 0.6 to 1 of it by the stagger
  left; **seen** as the dust a landing raises; **felt** on the pad as a blow between a tap and
  a shove taken, and in the view of the seat slammed as a short shake (`SLAM_SHAKE`).

## Consequences

- Tests: a seat shoved at a wall 0.7 m off is told once, one that walks into it never, and
  none under the reference's rules; the rumble and the shake for the seat slammed alone; the
  dust.
- In the quick soak, 8,883 slams to 22,389 shoves landed. Six in ten are a body's first in a
  second; most of the rest are a body pinned to a wall and shoved again.
- As seat 2 hears the steamer's seed 5 for 90 s (`listen`): 19 landing thuds to 53 blows.
- The rules' description gains `SlamSpeed`, so every match's hash moves; `data_numbers` and
  the survival's two hashes are rewritten. The soak's digests and the bots' goldens stay.
- Not heard or felt by the owner.
