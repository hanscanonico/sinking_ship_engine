# 0427 — What bore a swimmer up to an edge bears it over

Status: accepted (2026-12-24)

Summary: A swimmer whose middle comes in over an edge goes over it by the water it began the tick in, not that of the room under the edge; holding it off an edge under a leaning funnel was tried and taken back; ours only, the reference's rules keep theirs

Changes: extends 0314 (what a swimmer swims over)

## Context

The soak's fastest shakes left, 27 seats of 3,840 matches, were each replayed with every push on the
seat logged. Two causes made ten of them:

- **An edge over a room with other water.** A swimmer goes over an edge by how high its water stands
  over it, and its water is that of the cell its middle is in. Outside, the sea bore it over her
  forecastle's edge; a step on, its middle was in the hold's cell under the forecastle, which was
  dry, so the edge was a wall again, met from inside, and put it back over 0.4 m. Six seats, on the
  steamer, the ferry and the trawler.
- **A leaning funnel.** The tug's lies propped over her casing roof's edge. The current drew a
  swimmer in under it, the roof set it up 0.2 m, and up there its head was in the funnel, which put
  it out past the edge again. Four seats, all at that place.

## Decision

- **A swimmer goes over an edge by the water it began the tick in, once its middle is in over it.**
  Short of that it is held by the water it is in: a swimmer that has come into lower water before an
  edge is not borne over it.
- By `foot_round`, ours only.
- **Nothing for the funnel.** Letting a swimmer over an edge only as far as a fallen funnel leaves
  room for its head was tried over the 3,840 matches: it ended the four seats' shakes, and four
  others shook 19 times beside the same funnel. Kept off the roof's low wall as well, they pressed
  there, floated up and were ducked 12 cm by the funnel, again and again.

## Consequences

- Turned on just before each shake, the rule ends five of the 27. A swimmer comes up over the
  steamer's edge and on along her deck.
- The other 22 are not cured. Some are seats that only turn about fast; those by the tug's propped
  funnel, those that press at a loose prop afloat, or at the round of a corner, are still faults.
- Over 3,840 matches (five ships, seeds 1 to 768, 8 seats), before and after: seats thrown 370 to
  284, shakes 457 to 449, stuck 164 and 165, out 29,171 both. Seats lifted go from 3,823 to 4,064:
  swimmers set up over an edge that had thrown them back; what is drawn eases over it (ADR 0375).
- `a_swimmer_crosses_an_edge_over_a_dry_room` fails without the rule.
