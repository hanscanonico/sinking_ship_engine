# 0359 — Swimming too, a body is put a step a tick

Status: accepted (2026-12-22)

Summary: What takes hold of a swimmer puts it no more than 0.1 m a tick beyond its own way, so the cap (`Movement::put_a_step`; ours only) holds for every body; seats thrown 6,410 to 3,483 over 3,840 matches, those swimming 3,199 to 542

Changes: extends 0340

## Context

With what holds a body putting it out a step a tick on its feet and in the air (ADR 0332,
0340), swimmers were half of what was left: 3,199 of the 6,410 seats thrown over 3,840 matches,
2,771 of them alone. Their commonest places are inside her, each put 0.3 to 0.6 m at once, some
of them again every five ticks. What brings a swimmer within reach of what then holds it was
not traced place by place.

## Decision

- **`Movement::put_a_step` holds for every body**: on its feet, in the air or swimming, it is
  put no more than 0.1 m a tick beyond its own way. Ours only (`foot_round` over 0).

## Consequences

- Over 3,840 matches played with and without it on one main (five ships, seeds 1 to 768, 8
  seats), seats thrown fall from 6,410 to 3,483:

  | | alone | by a seat |
  |---|---|---|
  | on its feet | 193 to 160 | 9 to 13 |
  | off its feet | 832 to 739 | 430 to 441 |
  | swimming | 2,771 to 458 | 428 to 84 |
  | into or out of a swim | 1,303 to 1,177 | 444 to 411 |

  Bots stuck go from 64 to 61 and seats out from 29,172 to 29,173, within what two sets of
  seeds differ by.
- The contact probe: 397 findings, as before. It walks and does not swim.
- What is left is mostly into or out of a swim: 1,588 of the 3,483.
