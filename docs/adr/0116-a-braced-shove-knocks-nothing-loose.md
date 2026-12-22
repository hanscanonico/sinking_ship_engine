# 0116 — A braced shove knocks nothing loose

Status: accepted (2026-12-12)

Summary: A braced shove knocks nothing loose: a shove the target braces against (front arc, not a full charge) knocks none of its bonuses loose; the first unbraced hit of the tick does; a lifebuoy still drops on a charged hit

Changes: revises 0105 (a landed shove knocked bonuses loose, braced or not)

## Context

A landed shove knocked `knocked_loose` of the shoved seat's bonuses loose (ADR 0105), braced or
not. The owner, playing: "When some shove me but I parried I should not lose items." The brace
(facing the shove, within `brace_arc_deg`) already took `brace_reduction` off its knockback,
held off its stagger and shortened its hit-stop; it did nothing for what the seat carried.

## Decision

1. **A braced hit keeps the bonuses.** A shove the target braces against (`braced_against`: in
   its front arc, not a full charge) knocks none of its bonuses loose, Heavy hands' extra
   included. A full charge still breaks the brace, staggers and knocks loose as before.
2. **Several hits in one tick.** The bonuses are knocked loose by the first unbraced hit on the
   seat that tick, and its shover's `knocks_loose`; a seat met only by braced hits keeps them.
   `last_hit_by` is unchanged: still the first shover of the tick, braced or not.
3. **Not changed:** a prop held with `loose_on_charge` (the lifebuoy) still drops on a charged
   hit, braced or not: that is the reference's rule and its goldens hold it.

## Consequences

- Bracing is now how a seat holding bonuses keeps them in a fight, which gives the brace a
  reason beyond its knockback.
- The bots' matches move (they brace): `game/sim/tests/ours/` match goldens and the quick soak's
  digests rewritten. The wide soak (every ship, seeds 1–3, 8 seats): 0 hard findings, 3 soft
  stuck reports against 7 before.
- Tested in `game/sim/tests/bonus_loose.rs`: a braced shove knocks nothing loose; a full charge
  through a brace still knocks one loose.
