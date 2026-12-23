# 0388 — Water is rough at the speed it runs

Status: accepted (2026-12-23)

Summary: Deep running water is in short chop from 0.6 m/s and wholly so at 1.8 (`RAPID_RUNS` in `ripples.wgsl`), for 1 and 3: the limits were set on water the field pumped to 5 m/s, and level water at 1.6 m/s had a fifth of its chop; 32 of 32 blind, in the Titanic's corridor

Changes: revises 0363 (the speeds the chop begins and is whole at)

## Context

ADR 0363 gave deep fast water a chop of its own near the eye, by eye and by review on the corridor's
flood as it then ran. ADR 0382 found that flood was pumped through a doorway, and it now runs at 1 to
2.3 m/s. Its chop all but went out with the speed, and two reviews in a row named a surface too smooth
and glassy for how fast it moved.

## Decision

The chop begins at 0.6 m/s and is whole at 1.8. The depths it takes, its width, its pace and its
strength stand as ADR 0363 left them.

## Consequences

- Two blind reviewers took it over main in all 32 pairs (realism 6.2 to 5.1 of 10).
- Still water, a room filling slowly and the tug's films are the same to the pixel's rounding; the
  squash court differs by 1 % of pixels at most, at its door.
- What else was tuned on the pumped flood may stand too high as well: the froth thrown at walls and off
  crests (`STRIKES`, `RUNS` in `flood_spray`) is to be looked at next.
- Left to do, as they named it: foam is a flat picture with round holes, water meets walls and door
  frames with no run-up, reflections break into flat hard-edged patches.
