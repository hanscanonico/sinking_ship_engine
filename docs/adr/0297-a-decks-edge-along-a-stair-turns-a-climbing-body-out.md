# 0297 — A deck's edge along a stair turns a climbing body out from under it

Status: accepted (2026-12-21)

Summary: A deck's edge along a stair's side takes hold of a body climbing under it by a share of its reach as its head comes up (`head_share`), where no floor waits to duck to; probe 740 to 477, thrown 209 to 124; narrows what ADR 0279 did not take

## Context

A stair rises through an opening in the deck above, and the opening's edge runs along the
stair's side. A body that walks to the stair's foot along a wall stands partly under that
edge. Nothing holds it there: its head is under the deck. As it climbs, its head comes up to
the deck's underside, the edge takes hold of it at once, and it is moved up to 0.4 m
sideways in a tick. With her rooms under the waterline probed (ADR 0296), this is the
largest group of throws in the fleet: every finding on the barque (145), and groups on the
steamer, the Titanic, the trawler and the tug.

ADR 0279 tried a deck's edge "holding by less while the head comes up" for every edge, and
did not take it.

## Decision

A body on its feet on a stair is held by a deck's edge its head has yet to come up to, by a
share of its reach (`head_share`): none while its head is 0.5 m or more under the deck's
underside (or at the stair's foot, if the room is lower), all of it once its head is there.
Only where all of this holds:

- the edge runs along the stair's side: an edge across its run is one a body comes out from
  under, ducking, and is left as it was;
- the body stands beside the edge, not under the deck;
- the stair rises far enough for its head to pass the underside;
- no floor waits under the deck at that height for it to duck to (`ducks_at`).

Off under the reference's rules (no `end_bevel`).

## Consequences

- The probe, fleet: 740 findings to 477; thrown 209 to 124, sunk in 463 to 285. The barque
  145 to 8, the tug 6 to 2, the steamer 163 to 133, the Titanic 398 to 304; the trawler 23
  to 25 (thrown 8 to 3, sunk in 11 to 18). No snag, no new buzz.
- 1,920 bot matches against the same main: distinct bots stuck 272 to 245, shoves landed
  +0.5%, bonuses taken +2.2%, bodies thrown in matches 16,096 to 15,292, falls 38,243 to
  35,209.
- Tried and not taken: the same share for a body ducking under an edge that will hold it a
  step on (554 findings), and the hold begun a step up the stair (517).
- Left: a low room, where the stair's foot is already within the 0.5 m (the Titanic's
  double bottoms: the share comes in over a few centimetres), and a body that steps onto a
  stair's side at its rail's first post (the Titanic's well decks).
- The bots' own goldens and 16 of the 20 soak digests move.
- Not seen or played by the owner.
