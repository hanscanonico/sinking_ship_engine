# 0419 — What is over a swimmer: a fallen funnel, and by the sea there

Status: accepted (2026-12-23)

Summary: A swimmer's head stops under a fallen funnel as under a deck, and it ducks for it (`Surfaces::ceiling_or_funnel`); it ducks for an edge by the sea over that edge, not over itself (`BodyHeadroom::sea_slope`); it was put out of either 10 cm a tick and swam in again; ours only, the reference's rules keep theirs

Changes: extends 0323 (what is over a swimmer's head)

## Context

The soak's fastest `shaken` seats (ADR 0409) that are left are swimmers, 26 in 3,840 matches with
six turns in 24 ticks or fewer. Traced:

- **An edge at the depth where ducking ends.** A swimmer ducks for an edge no deeper than
  `stand_depth` under the sea. The sea was taken where the swimmer is, and she heels, so it is 3 cm
  lower 10 cm further off: at the edge it does not duck, rises, its head meets the edge and it is
  put back; from there it ducks, and swims in again.
- **The steamer's funnel, down across her side.** It lies at the height of a swimmer's head. It held
  a body as a wall does but was over nobody: a swimmer under it rose into it and was put out from
  0.9 m in, sank back a little, and swam in again.

## Decision

- The sea that says whether a swimmer ducks is the sea over the edge: where the swimmer is, and what
  her heel makes of the way there.
- A fallen funnel's underside counts as a ceiling for a swimmer, over it and ahead of it.
- By `foot_round`, ours only.

## Consequences

- Each of the 26 played the same up to the shake, with the rules on from there: the sea over the
  edge cures 8, the funnel the 3 that were under it. The other 15 are not explained: four are at the
  aft edge of the tug's casing roof.
- A swimmer under a fallen funnel swims out from under it, as from under a deck, where it was put out.
- Over 3,840 matches (five ships, 8 seats) the bots do no worse: out 29,171 both before and after,
  stuck seats 130 both. Shaken seats go from 310 to 285, shakes from 507 to 485: fewer on the
  trawler (56 to 41), the steamer (157 to 145) and the ferry (233 to 228), one more on the barque
  (29 to 30), nine more on the tug (32 to 41), not traced.
