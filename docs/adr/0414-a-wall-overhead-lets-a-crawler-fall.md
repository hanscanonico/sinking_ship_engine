# 0414 — A wall overhead lets a crawler fall

Status: accepted (2026-12-23)

Summary: A wall that a body's middle is in under, a crawl's height or more over its feet, holds it no more once it is off its floor (`Foot::low`): it was put back on the ledge it had crawled off, 10 cm a tick, and crawled off again; on its feet or in the air, not swimming; ours only, the reference's rules keep theirs

Changes: extends 0271 (what is ours of how a body meets a top)

## Context

The soak's `shaken` (ADR 0409) found seats on their feet turned back six times in about ten ticks,
at one place in five of the tug's matches. She stands on her end; they are on the jamb of her
wheelhouse's side door, 20 cm wide, with the wheelhouse's forward wall 1.3 m over it. A body crawls
under a wall where there is a floor for it to crawl on. A step off the jamb there is none, so the
wall it was already under held it as if it stood in it, and put it back toward the wall's near side.
One seat went to and fro so for seven seconds.

A deck overhead had no such fault: a body wholly in under a slab is at no edge of it.

## Decision

- **A box wall holds no body whose middle is in under it with a crawl's height to spare.** It falls
  off the ledge, low, and is held again by whatever it meets lower down.
- A body comes in under a wall by its edge as before, where there must be a floor to crawl on.
- A stair's handrail holds as before: none ducks under it.
- By `foot_round`, ours only. The bots' own floor plan is as it was: it still takes such an edge for
  closed.

## Consequences

- Over 3,840 matches, with ADR 0415 beside it, the bots play as before (29,172 and 29,171 out, 129
  and 130 seats stuck); shakes counted go from 635 to 507, the tug's from 159 to 32. The recorded
  matches play as before.
- A body that drops into a crawl space under a wall lands where it falls; it was put 10 cm aside. The
  contact probe keeps 409 more starts in the Titanic's double bottom for it, so its count is 365
  where it was 360: compare with 365 from here on.
