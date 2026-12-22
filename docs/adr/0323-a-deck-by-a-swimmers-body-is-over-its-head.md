# 0323 — A deck or a panel by a swimmer's body is over its head

Status: accepted (2026-12-22)

Summary: What is over a swimmer's head is the lowest underside within its radius, not only over its middle (`Surfaces::ceiling_by`, `Movement::swum_over`; ours only), so a deck's edge or a hung panel lowers its step before its body is past what that step holds; the soak's thrown finding says the water at a seat and what it swims over; lone swimmers thrown 3,346 to 2,138 over 3,840 matches, bots stuck even

Changes: extends 0314 (the swimmer it left unexplained)

## Context

A swimmer swims over whatever of her the water covers deep enough, up to what is over its
head: its step is `swim_step`, the lesser of the water's height less the depth it stands in
and the lowest underside over it less its own height (`Surfaces::ceiling`). That underside was
looked up at one point, the body's middle. A deck's edge or a hung panel is a ceiling only
while the middle is under it, so a swimmer drifting past one had its step fall in one tick.

ADR 0314 left one such swimmer unexplained: the tug, seed 377, a swimmer over her towing deck
by her stair's side, put back 0.26 m every five ticks. Followed tick by tick, it is this. A
panel hangs over the stair's edge, 0.1 m thick, its bottom 1.71 m up. The swimmer swims over
the stair's side, 0.8 m over its feet, its step 1.05 m. The tick its middle comes under the
panel, its step is 0.35 m: the side it was a third of a metre across is a wall again and puts
it out whole. A tick later its middle is clear of the panel and it swims across once more.
ADR 0314's share cannot ease that: what the swimmer swims over falls 0.7 m at once.

## Decision

What is over a swimmer's head is the lowest underside within its radius of its middle, not
only over its middle (`Surfaces::ceiling_by`, taken by `Movement::swum_over` for a swimmer's
contacts). A swimmer nearing a deck's edge or a panel has its step lowered before any of its
body is past what that step then holds, so it is held at the side and never put back out.

It is ours only, where `foot_round` is over 0: the reference's rules keep the one point. What
finds a swimmer's bottom (`Movement::bottom`) keeps the one point too: a swimmer by a deck's
edge is not under that deck.

The soak's thrown finding says the water over a seat's feet, and what a swimmer swims over
there after, before and where it was going (`MatchSim::swum_over`): a fall between the last
two is a wall the swimmer swam over coming to hold it, which is how this one was found.

## Consequences

- Over 3,840 matches (five ships, seeds 1 to 768, 8 seats), main against this, lone being no
  seat within 1.2 m: lone swimmers thrown 3,346 to 2,138; swimmers thrown by a seat 662 to
  448; all seats thrown 25,168 to 23,931. Lone seats on their feet (5,298 and 5,333), in the
  air (3,066 and 3,068) and going into or out of a swim (1,119 and 1,155) are as they were.
  Bots stuck 77 and 81, where two seed sets of one build differ by 8; seats out 29,175 and
  29,176. The contact probe finds 478 as before.
- A swimmer within its radius of a low deck's edge no longer swims over a crate or a wall's
  top there that it would not swim over under that deck: it goes round, as under the deck.
- One of the bots' own goldens (`survival_1_8.txt`) and 11 of the quick soak's 20 digests
  are rewritten: swimmers by a deck's edge are held where they were put out.
- Test: `a_panel_hung_by_a_bodys_side_is_over_its_head` (`game/sim/tests/squeezes.rs`).
- Its figures are of the twelve findings a match keeps and of the measure of its day: ADR 0324.
