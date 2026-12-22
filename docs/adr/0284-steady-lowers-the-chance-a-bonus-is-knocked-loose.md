# 0284 — Steady lowers the chance a bonus is knocked loose

Status: accepted (2026-12-20)

Summary: Steady lowers the chance a bonus is knocked loose: a bonus kind's `loose_share` (Steady 0.5) in place of `keeps_held`; each bonus a shove would knock out of a holder's hands goes at its `loose_chance`, the product of its copies' shares (50 %, 25 %, 12.5 %), drawn from the shove's stream only under a whole chance; the reference's bonuses keep 1

Changes: supersedes 0139

## Context

Since ADR 0139, Steady took a whole count (`keeps_held` 1) off what a shove knocks out of its
holder's hands: one Steady meant a plain shove never took anything. The owner: "It should
reduce the percentage of chance to have an object knocked and the more we have the bonus the
more it reduces the chance".

## Decision

1. **A chance, not a count.** A bonus kind's `keeps_held` gives way to `loose_share` (0…1,
   required in every bonus file): what one copy leaves of the chance that a shove knocks each
   bonus loose. A seat's `loose_chance` starts at 1 and is multiplied by each held copy's
   share.
2. **Each knock drawn.** A shove still tries `knocked_loose` + the shover's `knocks_loose`
   bonuses; each one goes at the holder's `loose_chance`, drawn from the shove's own stream
   (`bonus loose {tick} {seat}`). Under a whole chance nothing is drawn, so a seat without
   Steady loses exactly what it did before.
3. **Steady halves it.** Steady's `loose_share` is 0.5: a 50 % chance for each knock with one,
   25 % with two, 12.5 % with three. The chance never reaches nothing. Its knockback share
   (0.75) is unchanged.
4. **The reference keeps its Steady.** `game/sim/tests/fixtures/reference/bonuses/*.json`
   hold `loose_share: 1.0`.

## Consequences

- A Steady holder can still lose a bonus to a plain shove, but more copies make it ever less
  likely; Heavy hands' extra knocks are each drawn at the same chance.
- The data hash moves: no replay recorded before plays; `data_numbers.txt` and the survival
  hashes are retaken.
- Tested in `game/sim/tests/powers.rs` (`steady_loose_chance`, over 400 seeds).
