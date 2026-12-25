# 0471 — Own hands climb over the edge

Status: accepted (2026-12-24); extended by 0545 (others see it too)

Summary: A seat climbing out by no ladder has its own hands on the edge it climbs over (`arm_poses::mounting`): flat up her side while the edge is out of reach, then over it, palms down, till the eye has gone by; the edge is the top of her side where that stands over the deck (`HerSide::top`), the deck's or the ledge's own elsewhere; the sim unchanged

Changes: ADR 0457, whose rungs are now held only on a ladder

## Context

A climber's hands held rungs under the deck's edge (ADR 0457), ladder or none. Her bulwark stands
0.7 m over the tug's towing deck, so who climbed over it had its hands far under the picture:
the eye rose up her side and over the rail with no hands to do it.

## Decision

- **By a ladder** (the climb's place to stand is as far in from the ladder as a climb puts it, on
  the ladder's deck): the rungs, as before.
- **By none**: both hands, a little uneven, 0.12 m over the eye at most; from there they close
  over the edge as it comes in reach and stay on it as the eye rises.
- **The edge** from the sea is the top of her side by the climber, up to 1.2 m over the deck.
  In a drowned room it is the ledge's own.
- Known on her first piece, on her own decks; elsewhere the rungs, as before.

## Consequences

- Presentation only: no digest, golden or replay changes. Others' figures are as they were.
