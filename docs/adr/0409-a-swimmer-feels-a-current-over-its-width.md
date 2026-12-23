# 0409 — A swimmer feels a current over its width

Status: accepted (2026-12-23)

Summary: A swimmer is carried by the mean of the current at 12 points within 0.3 m of it (`current_over`), not by the current at its middle, and one held by what it can no longer swim over stays where it stood free, not 10 cm behind; the soak counts the seats shaken in its matches (`shaken`), in place of the `swims` example; ours only, the reference's rules keep theirs

Changes: extends 0396 and 0405 (currents that stop at once), replaces 0405's `swims` check

## Context

After 0396 and 0405 `swims` still counted swimmers shaken with no current near. Many were the
check's fault: when she lies on her side, floating up runs across her, and it read that as being
turned back. Counted in the bots' own matches, a seat pressing one way and turned back along it six
times in two seconds by 5 cm or more, swimmers are shaken by two things:

- the corners of a current: a hole's corner, a door's end, the cell above or below, where it still
  changes at once over a few centimetres;
- the sea's level is each cell's own: a swimmer free in one cell is held by a ledge in the next,
  whose water is lower, was put 10 cm behind where it stood free, and swam in again.

## Decision

- **A swimmer feels the current over 0.3 m about it**: the mean at 12 points spread evenly over that
  disc. Eight points on a ring left 0.12 m/s of trembling at a strong stair's hole.
- **Held where it stood free, it stays there**, if what holds it does not hold it there too.
- **The soak counts `shaken`**, a soft finding: it fails nothing. `swims` is removed.
- By `foot_round`, ours only, as 0396.

## Consequences

- Over 1,280 matches, seats shaken go from 209 to 101, those on their feet counted too.
- Over 3,840 matches the bots play as before: 29,172 out both times, seats stuck 125 and 129,
  thrown findings 362 and 379, a match's slowest ticks (p99, median match) 1.21 and 1.22 ms.
- Left: the ferry's steep wet deck, which a seat slides back down; crowds shouldering on their feet;
  a head that rises into a wall's lower edge where it would duck. Curing the last could hold an idle
  swimmer under a deck's edge.
- Replays from before play no more where a seat swims by a current or a ledge.
