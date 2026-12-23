# 0383 — What is struck turns by where it was struck

Status: accepted (2026-12-23)

Summary: A loose thing is drawn turning away from the side of its middle it was struck on, read from the body nearest behind it as it first leaves its place (`drawing::struck_hand::Hands`) and kept until it stands there again; struck straight, by nobody near or moved unseen, it turns by its index as before; drawn only

Changes: revises 0376 (item: which way a thing turns goes by its index)

## Context

How far a loose thing is drawn turned goes by how far it slid (ADR 0376), and which way went by
its index in her data: an armchair run into on its left side could as well turn into the body as
away from it.

## Decision

- **As it first moves off its place, the nearest body behind it is what struck it**: within 1.6 m,
  on its deck. The turn is that of a push there: the side struck goes with the push.
- **Under 4 cm off its middle, or with no such body, it turns by its index**: slid by her list,
  struck by another thing, or first seen already moved (a seek, a late joiner).
- **The way is kept until it stands at its place again**, as the turn is read from how far it is
  from there: another way would have it jump round.

## Consequences

- The client now remembers something of a loose thing: after a seek in a replay a chair may be
  drawn turned the other way from what was seen in play. Where it stands is the same.
- A second blow on the other side does not turn it back.
- Digests, goldens and replays are unchanged.
