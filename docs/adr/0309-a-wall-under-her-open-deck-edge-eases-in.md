# 0309 — A wall under her deck's open edge takes hold bit by bit; in the air, a body in a deck steps up

Status: accepted (2026-12-21)

Summary: A wall's top or a deck's edge a body could stand over (no railing by it, no wall on it) holds a body on the stair beside it by a share where the stair is under a step from it, so going down an open well off its middle it is put clear bit by bit; in the air, in a deck or stair under a step from its top, a body steps up onto it and is not put out by the deck's edge or dropped through a seam; lone seats thrown on their feet 5,742 to 5,122 over 3,840 matches, bots stuck even

Changes: extends 0275, 0271

## Context

The soak counts seats thrown: moved 20 cm in a tick by no speed of their own (ADR 0278). Of
the lone ones on their feet, a third were on the trawler, most at her two stairs down to the
side passages. Each is a stair 0.83 m wide through her working deck with a wall under the
deck's edge on either side and no railing on the deck over the outer one: a body walks onto
the stair's head anywhere across it, its body over the deck beside. Once the stair is a step
under the deck, the wall under that edge holds it by its whole radius at once and it is put
up to 0.4 m across in a tick. ADR 0275 gave a stair's own side a bevel for this; a wall or a
deck's edge beside the stair a body is on had none.

Measuring that turned up a second thing. A body knocked off a stair's head, in the air with
its feet a little under the deck it was thrown over, was in the deck: held by a ball's reach
at its edge (ADR 0271), but once its middle was in the deck's area the deck put it out by its
nearest edge, a metre or more in a tick, and where two decks met along a seam neither held
it and it fell through both. On the trawler that drops it into a closed place under the
stair's landing, 0.8 m square, for the rest of the match.

## Decision

- **A top a body could stand over holds it by a share, along the side of its own stair.**
  A wall's top or a deck's edge beside the stair a body stands on, where the stair is
  under a step from the top, holds it by `side_share` of its reach (ADR 0275's, over
  `end_bevel` of the stair's run; 0 in the reference's rules), if a body stood at the top's
  level would be held by none of her, both where the body is and over the top's own edge:
  no railing within its radius, no wall over it. A railed edge keeps its wall whole: a
  body let in under a railing comes up on its wrong side.
- **In the air, in a deck or stair under a step from its top, a body steps up onto it.**
  The deck or stair does not hold it then (`Foot::up`), and as it stops rising it stands on
  it (`Movement::ground`), as a body on its feet steps up. Ours only (`foot_round` over 0).
  Not the tops of blockers: a wall still puts a body out by its side.

## Consequences

Over 3,840 matches (seeds 1 to 768 on five ships), against main:

| | main | this |
|---|---|---|
| seats thrown | 25,823 | 25,550 |
| lone, on their feet | 5,742 | 5,122 |
| of those on the trawler | 1,927 | 1,445 |
| in the air, by another seat | 1,137 | 943 |
| lone, swimming | 3,477 | 3,717 |
| distinct bots stuck | 70 | 69 |
| seats out | 29,174 | 29,169 |

- Lone swimmers thrown are up 7% by findings and 2.5% by distinct swimmers (1,860 to 1,906),
  with no cause found: where it was looked at (the barque's deckhouse) main does the same.
- The first test of "could stand over", where the body is only, missed a railing 0.39 to
  0.46 m off a body on the steamer's short stair: bodies came up between that railing and
  the stair beside it, and bots stuck there went from 8 to 16. Asked over the top's edge
  too, 8 as on main. The strip itself, 0.5 m wide and open at both ends, is hers to close.
- Two sets of 1,920 matches of one build differ by 8 stuck bots (31 and 39 on main): one
  set cannot tell 13 more from none. Both sets are run from here on.
- The contact probe stands on 29 more starts, on stairs, where a body put in the stair now
  steps onto it: 478 findings, against 484 on those starts without the share and 476 on
  main's fewer starts.
- Tests: a body going down an open well's stair off its middle is put clear of the wall
  under 0.2 m a tick and held whole below (the reference's rules: over 0.25 m in one); a
  railing on the deck's edge keeps the wall under it whole; a body in the air in a deck
  0.08 m under its top stands on it where it is (the reference's: put out onto the stair).
- Not seen in the game.
