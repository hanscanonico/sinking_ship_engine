# 0103 — The finder pings on the floor underfoot

Status: accepted (2026-12-11)

Summary: The finder pings on the floor underfoot: a bonus over 1.5 m over or under the seat's feet, along her up on its piece, is not sought, so a bonus on the deck above or below makes no ping

## Context

The bonus finder (the Unity game's BonusSeeker) pings faster and higher the nearer the bonus
nearest the listening seat's feet, within 30 m. Nearest was measured straight through her
decks, so a bonus on the deck under the player, or over them, pinged as if it lay beside
them: the ping said "here" where there was nothing to pick up.

## Decision

1. **A bonus more than `bonus::LEVEL` (1.5 m) over or under the seat's feet is not sought**:
   the finder takes the nearest of the rest, and pings for none if none is left.
2. **Over or under along her up on the seat's piece** (the snapshot's `up`, `Faces::axis`),
   in her space: when she lies on her side and her walls are floors, a bonus on the wall the
   seat stands on is on its floor.
3. 1.5 m is over a jump (0.9 m), so a seat jumping beside a bonus still hears it, and under
   a deck stacked over another (a body's 1.7 m and the deck), so the floor above and the one
   below are both silent. Floors a step or two apart in one room (the steamer's, 0.5 m) are
   one floor.

## Consequences

- The finder differs from the Unity game's here; the hums, each sounding where its bonus
  lies, are unchanged.
- Nothing reaches the sim: `sound::readings::sought` alone reads the floor. Tested in
  `game/sound/tests/readings.rs`.
