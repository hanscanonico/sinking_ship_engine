# 0314 — A top just over what a swimmer swims over holds it by a share

Status: accepted (2026-12-22)

Summary: A top just over what a swimmer swims over holds it by a share of its reach, whole 0.3 m over that (`Movement::AWASH`, `Foot::awash`; ours only), so water falling past a crate or a wall's top puts a swimmer out bit by bit and not a radius at once; lone swimmers thrown 3,717 to 3,082 over 3,840 matches, bots stuck even; a swimmer whose step falls over 0.3 m at once (leaving the water by a stair) is left

Changes: extends 0271, 0275

## Context

A swimmer swims over whatever of her the water covers deep enough: its step is `swim_step`,
the water's height less the depth it stands in, so a crate, a hatch or a wall's top under
that is no wall to it. The water moves every tick: she sinks, she heels, a wave passes, the
swimmer drifts to where the water stands lower. The moment a top came a hair over what the
swimmer swims over, it held the swimmer by its whole radius, and a swimmer already over its
edge was put out up to 0.4 m in one tick. The soak counts that as a seat thrown (ADR 0278):
over 3,840 matches, 3,717 lone swimmers thrown, about one a match, the third largest kind.
ADR 0271 and 0275 took the same step out of a body in the air and a body by a stair's side;
a swimmer had none.

## Decision

A top over what a swimmer swims over holds it by a share of its reach: the top's height over
that, across `Movement::AWASH` (0.3 m), whole from there up (`Foot::awash`, the `swum` share
in `obstacle_contacts::gather`). The share multiplies the reach a round foot has (ADR 0271),
so it is a matter of where the body is, never of a force or of time: the same place and the
same water give the same hold. The water falling 1 cm a tick past a top brings its hold in
over 30 ticks, 1.3 cm a tick at most.

It is ours only: a body takes it where `foot_round` is over 0, so the reference's rules, held
to their goldens, keep a top whole from the first hair.

## Consequences

- Over 3,840 matches (five ships, seeds 1 to 768, 8 seats), main against this: lone swimmers
  thrown 3,717 to 3,082, the swimmers they happen to 1,906 to 1,424; swimmers thrown by a
  seat 779 to 671; all seats thrown 25,550 to 24,937. Lone seats on their feet (5,122 and
  5,164) and in the air (2,743 and 2,760) are as they were. Bots stuck 69 and 71, where two
  seed sets of one build differ by 8; seats out 29,169 and 29,173. The contact probe finds
  478 as before.
- A swimmer may lie up to its radius into a top that is under 0.3 m over what it swims over.
  It is drawn there afloat over a top the water just covers, as it was a tick before.
- What is left of the lone swimmers is not all this. One traced on main (the tug, seed 377:
  a swimmer over her towing deck drifts 0.26 m toward her stair's side unheld, then is put
  back whole, every five ticks) was the same with this share: what it swims over falls there
  by more than 0.3 m in one step. Why it does is not found; a swimmer leaving the water by
  a stair's head, its step back to `step_height` at once, is one such case seen.
- Test: `a_top_just_over_what_a_swimmer_swims_over_holds_it_by_a_share`
  (`game/sim/tests/squeezes.rs`).
- Its figures are of the twelve findings a match keeps and of the measure of its day: ADR 0324.
