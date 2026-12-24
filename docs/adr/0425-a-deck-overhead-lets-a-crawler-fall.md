# 0425 — A deck overhead lets a crawler fall too

Status: accepted (2026-12-24)

Summary: A deck, or a wall's top, that a body's middle is in under by less than its radius, a crawl's height or more over its feet, holds it no more off a stair, nor do the decks that carry it on there; a strip narrower than a body holds as before; ours only, the reference's rules keep theirs

Changes: extends 0414 (a wall overhead lets a crawler fall)

## Context

ADR 0414 lets a body off a ledge fall past the wall over it, and says a deck has no such fault: a body
wholly in under a slab is at no edge of it. One less than its radius in from the slab's edge is. On
the tug stood on her end (seed 479 of the soak), a seat crawled in her wheelhouse's side window: the
wall's own edge, 20 cm wide, was its floor. The forward wall 1.3 m over it let it fall into the
wheelhouse, but that wall's top is a deck too, and put it back on the ledge 10 cm a tick, for twenty
seconds and more.

## Decision

- **A deck holds no body whose middle is in under it with a crawl's height to spare**, as a wall.
- A deck beside it whose nearest edge lies on it carries it on, and lets go with it: else the edge
  between two decks laid side by side, which is no edge, puts the body aside as it lands.
- Not on a stair: there a deck's edge is what keeps a head out of the deck.
- Not a strip narrower than the body: between two flights on the Titanic, 12 cm of deck let a body
  step from one stair onto the other, 24 cm in a tick.
- By `foot_round`, ours only.

## Consequences

- The seat falls into the wheelhouse. A body crawling off a ledge no wider than a wall is held to it
  by a test, under a wall and under a deck.
- The contact probe finds 357 against 356: 5 fewer on the Titanic, 6 more on the trawler. Bodies let
  fall into the double bottoms land where they fall, where some were put 15 cm aside, so its starts
  differ there: 65 fewer on the Titanic, 4 more on the trawler, whose 6 findings come from those 4.
- Over 3,840 matches on five ships as many are out (29,171); stuck seats go from 130 to 127, shaken
  seats from 285 to 273, shakes from 485 to 457 (the tug's from 41 to 27), throws from 379 to 370.
