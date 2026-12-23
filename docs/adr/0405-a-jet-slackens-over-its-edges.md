# 0405 — A jet slackens over its edges

Status: accepted (2026-12-23)

Summary: The jet through a wall's opening slackens over 0.8 m at its sides and over the last 3 m of its reach (`currents::jet`), where it stopped at once: a swimmer pressing at it was thrown back at the edge and swam in again, over and over; ours only, the reference's rules keep theirs; `swims` (bots' example) puts swimmers all over a flooding ship, presses one way and counts those that shake

Changes: extends 0396 (the same fault at a stair's hole)

## Context

ADR 0396 found a swimmer thrown back and forth where a current began at once. `swims` looks for the
same everywhere: 14,000 swimmers afloat in the steamer's cells at any second of her sinking, clear of
her walls, pressing one way for two seconds. 203 shook (six turns of 5 cm or more), 64 of them where
the current changed by 0.8 m/s in a tick: at a jet's side, or at `current_reach`, where a jet
ended.

## Decision

- **Its side is 0.8 m wide**, half within the jet's spread and half without: full within, none past it.
- **It is spent over the last 3 m of its reach.** A swimmer it is too fast for finds the place where
  the two are even, and stays there.
- By `foot_round`, ours only, as 0396.

## Consequences

- Those that shake at a current's edge: 64 to 32. Those left are not traced.
- About 130 shake with no current and are not explained: the ferry's are mostly among her cars, where
  the check may put a swimmer no body would get. A cornered swimmer let rest, as 0389 lets one on its feet, moved that count little and
  was taken back.
- The drawn water runs by the same currents. Replays from before play no more where a seat swims or
  wades by a jet.
