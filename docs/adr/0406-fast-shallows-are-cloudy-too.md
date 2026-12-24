# 0406 — Fast shallows are cloudy too

Status: accepted (2026-12-23); revised by 0441 (slow water that was beaten is cloudy too), 0466 (racing shallows, however thin)

Summary: Fast beaten water is cloudy with air from 2 cm deep and wholly so at 14 (`AIR_DEEP` in `clear.wgsl`), from 0.1 m/s, and hides up to four times as much a metre where little of it is looked through (`AIR_THIN`), so a flood is green up to the feet and not glass over planks beside a torrent; two ways to part foam by water welling up lost, 6 and 17 of 32; 29 of 32 blind, in the Titanic's corridor

Changes: revises 0394 (how deep and how fast water is cloudy, how much it hides where thin)

## Context

Clear still water a step from opaque green was in every reviewer's first three faults, ADR 0394
notwithstanding. Painted by its depth, stir and speed, the clear part was fast and beaten: only its
depth, whole at 35 cm, kept it clear. Where the current slackens in mid-corridor its speed did.

## Decision

- Air comes in from 2 cm deep and is whole at 14 (8 and 35 before), from 0.1 m/s and whole at 0.9 (0.3
  and 1.2).
- What it hides a metre is up to four times as much where thin, easing off over 30 cm looked through:
  such water is beaten through to the floor, and by the metre alone 10 cm of it hid a third.

## How it was judged

Blind against main's water, two new reviewers: **29 of 32**, 5.8 of ten for realism to 5.1. Of the
three lost, all were pairs their reviewer called a coin toss.

## What lost first

Foam slides along whole, so water welling up was made to part it (`ripples.wgsl`, not merged):

- Foam cleared where water wells up and gathered between: **6 of 32**. Separate white blots, "cow hide";
  what won was one broad sheet with holes. Mine to look at was the better: the review was needed.
- Foam only thinned there, to a holed sheet, and lace lasting longer: **17 of 32**, most pairs too close
  to call. Foam under 0.4 is drawn as next to none: a floor of 0.3 is bare water.

## Consequences

- The swimmer in the corridor's `wade` film and the man wading in the tug are as clear as before.
- The squash court's floor is no longer seen through the water that rushes in at its door.
- Left to do, as they named it: the cloud ends in a soft edge over the last of the planks, foam is a
  painted sheet that never tears, water is smooth humps with a rounded shoulder at the walls, orange
  smears of trim show through it, and flakes of spray at the stair door read as confetti.
