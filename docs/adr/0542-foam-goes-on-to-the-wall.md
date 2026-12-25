# 0542 — Foam goes on to the wall

Status: accepted (2026-12-25)

Summary: Foam frays over the last 4 cm before a wall (`WALL_FRAYED` in `clear.wgsl`), where it was 16: the fraying was set when no wall had white of its own, and it wiped out most of what ADR 0408 and 0541 put there, so a soft dark band lay between foam and panelling; 32 of 32 blind, on edges shown twice their size

Changes: revises 0316 (how far off a wall foam frays), extends 0541 (white up to thin walls)

## Context

ADR 0316 frayed foam at walls lest it end there as a slab sawn off. ADR 0408 then had fast water beaten white along
them, 0487 took the fraying off a tumbling front, where it looked like a sliced loaf, and 0541 brought the white up to thin walls.
In that one's review both still named a dark wedge by a door's corner.

## Decision

4 cm: enough that foam does not end in a line. Nothing else changes.

## How it was judged

32 of 32 blind (16 and 16), 24 of 24 in views not opened while it was made; the bar, set before, was 24 and 13. Realism 6.3 of
10 to main's 5.2. At the film's own size the two could hardly be told apart, so each window was cut half as wide
as usual where the builds differ most, and shown twice as large. The scores are for the water's edge close up, not for the flood,
and are not to be set beside earlier rounds'.

## Consequences

- 1 % of a picture changes at most, all of it at walls; the hold and the tug hardly do.
- It adds no work: one constant.
- Named in both versions still: a straight seam in the water from a door post's corner, a waterline cut clean and in steps, with no
  wet film or run-up.
