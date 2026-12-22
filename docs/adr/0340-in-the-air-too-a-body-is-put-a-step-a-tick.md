# 0340 — In the air too, a body is put a step a tick

Status: accepted (2026-12-22)

Summary: What takes hold of a body in the air (a deck's side fallen past, a stair well) puts it no more than 0.1 m a tick beyond its own way, as on its feet (`Movement::put_a_step`; ours only), swimming still at once; seats thrown 9,340 to 6,412 over 3,840 matches, those off their feet 3,953 to 1,262, the contact probe's findings 403 to 397

Changes: extends 0332

## Context

With what holds a body on its feet putting it out a step a tick (ADR 0332), 3,953 of the 9,340
seats thrown over 3,840 matches were off their feet, 2,796 of them alone. Their commonest
places were deck edges fallen past (the steamer's, put 0.3 m outward) and stair wells (the
trawler's, put 0.6 to 0.7 m): a body falling comes within the reach of a wall or a stair's
side that did not hold it from above, and was put clear of it at once.

## Decision

- **`Movement::put_a_step` holds for a body in the air as for one on its feet**: no more than
  0.1 m a tick beyond its own way. Ours only (`foot_round` over 0).
- Swimming, a body is still put at once.

## Consequences

- Over the same 3,840 matches (five ships, seeds 1 to 768, 8 seats), seats thrown fall from
  9,340 to 6,412:

  | | alone | by a seat |
  |---|---|---|
  | on its feet | 210 to 193 | 6 to 9 |
  | off its feet | 2,796 to 832 | 1,157 to 430 |
  | swimming | 2,888 to 2,770 | 445 to 430 |
  | into or out of a swim | 1,343 to 1,304 | 495 to 444 |

  Bots stuck go from 78 to 64 and seats out from 29,175 to 29,172, within what two sets of
  seeds differ by, or near it.
- The contact probe: 397 findings against 403.
- A body falling past a deck's edge may be within the deck's side for up to four ticks, where
  it was clear of it at once.
- What is drawn of a seat put out over several ticks (ADR 0279's easing) adds the steps up, to
  0.043 m a frame at most in a trawler's match: more than a third of the most a tick now moves
  a seat. The test that a throw is drawn a third as fast is played with bodies put at once.
- What is left is mostly swimming, or into and out of a swim: 4,948 of the 6,412.
