# 0139 — Steady keeps what a shove would knock loose

Status: accepted (2026-12-13); superseded by 0284

Summary: Steady keeps what a shove would knock loose: a bonus kind's `keeps_held` (Steady 1) takes that many off what a shove knocks out of its holder's hands (`knocked_loose` + the shover's `knocks_loose`), copies adding up; the reference's bonuses keep 0, `bonuses/steady.json` listed as reworked

Changes: revises 0105 (a landed shove knocks fewer loose from a Steady holder), 0117 (a bonus kind reworked)

## Context

Steady took a quarter off a shove's knockback (`knockback_share` 0.75) and did nothing else. A
landed, unbraced shove knocks `knocked_loose` (1) of the shoved seat's bonuses loose, and one
more for each Heavy hands its shover holds (ADR 0105, 0109, 0116). The owner: "steady should
also help prevent losing bonus when shoved".

## Decision

1. **A count kept.** A bonus kind gains `keeps_held` (a whole number, 0 or more, required in
   every bonus file): how many fewer of its holder's bonuses a shove knocks loose. A shove
   knocks loose `knocked_loose + shover's knocks_loose − target's keeps_held`, none below 0.
2. **Steady keeps one.** Steady's `keeps_held` is 1, its knockback share unchanged: a plain
   shove takes nothing from a Steady holder, a Heavy hands shove still takes one. Copies add
   up on both sides, as every power does (ADR 0104): two Steadys hold against one Heavy hands.
3. **Not changed:** a seat going out still drops everything; spills, the brace (ADR 0116) and
   the lifebuoy dropped on a charged hit are as before.
4. **The reference keeps its Steady.** `game/sim/tests/fixtures/reference/bonuses/*.json` hold
   `keeps_held: 0`, so the reference's goldens keep the reference's rules; `bonuses/steady.json`
   is listed as reworked in `reference_data.rs`.

## Consequences

- Steady is now the power for holding on to what a seat carries; the bots' worth of it (0.8)
  is left as it was.
- The data hash moves (a field more in every bonus kind): no replay recorded before plays;
  `data_numbers.txt`, the survival hashes, `ours/golden_1701_8.txt` and the quick soak's
  digests retaken.
- Tested in `game/sim/tests/powers.rs` (`steady_keeps_held`).
