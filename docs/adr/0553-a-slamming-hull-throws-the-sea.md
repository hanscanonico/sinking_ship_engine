# 0553 — A slamming hull throws the sea, and a sinking one leaves it quiet

Status: accepted (2026-12-25)

Summary: intro film's great waters: a hull that strikes the sea flings it out ahead of its plates (`slams` in `waters.py`, `slammed` in `flip.py`), and thrown over so many metres its skin is rags and then drops (`airs`); a water may begin before its shot (`lead_in`), and what a hull leaves behind it is a well that closes (`wells`); such a sea is seen from 30 m or more; in `gone` she goes under in nine seconds at an even pace, turning 60 degrees, and the sea shuts on her with no burst, her air coming up after her

Changes: revises 0398 (what a hull does to a water), 0505 (thin water), 0524 (`gone`: her turn and its pace)

## Context

Her stern falls back on the sea from thirteen metres up, and the sea parted round it like cream. A solver that keeps
water out of a hull pushes it aside; it does not throw it, for the few centimetres of water squeezed out from under a
plate are finer than its cells. And her end was a round white burst the reviewers called a cauliflower.

## Decision

- **A slam is told**: water within so many metres of plates that come down on it faster than so much is given their pace
  some times over, outward and up. What is known of slamming is that it leaves at a multiple of the hull's own.
- **Thin water is drops.** A skin half a cell thick is drawn as rags from one height and as nothing from another; its
  water is thrown as drops from there.
- **The lens stands off it.** Nearer than thirty metres the foam of a large sea is speckled, whatever is done to it.
- **Quiet after loud.** The crash is the film's loudest picture, so the last plunge is its stillest.

## Consequences

- A hull's path is told in the shot's own seconds; with a lead-in it begins before nought.
- A large water is simulated again for any change of her fall: `paths.json` first.
