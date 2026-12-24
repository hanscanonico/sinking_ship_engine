# 0436 — A climber comes out of her side bit by bit

Status: accepted (2026-12-24)

Summary: A climber that takes hold of a ladder with its body in her side comes out of it by 0.1 m a tick at most, not all at once; ours only, the reference's rules keep theirs

Changes: extends 0359 (swimming too, a body is put a step a tick)

## Context

Every seat the soak still counted as thrown was sorted by where it was and what it did. About 265 of
the 284 thrown over 3,840 matches were one fault, on all five ships: a swimmer that took hold of a
ladder up her side.

Her side leans out over the water, and a swimmer's body, held by the water and not by her plates
alone, can be up to 0.38 m within the line a climber must hang outside of. The first tick of the
climb put it clear of her side in one go.

## Decision

- **A climber in her side comes out of it by `PART_STEP`, 0.1 m, a tick at most**, and hangs clear of
  it from then on. The whole of it takes four ticks, 0.13 s, while it goes up as before.
- By `foot_round`, ours only.

## Consequences

- Over 3,840 matches (five ships, seeds 1 to 768, 8 seats), before and after: seats thrown 284 to 18,
  shakes 449 and 451, stuck 165 and 164, lifted 4,064 both, out 29,171 both.
- For those few ticks a climber's body is still partly in her side, as it was in the water before.
- `a_climber_with_its_body_in_her_flare_comes_out_of_it_bit_by_bit` fails without the rule: put
  0.379 m out in a tick.
