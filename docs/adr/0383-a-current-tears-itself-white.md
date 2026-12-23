# 0383 — A current tears itself white

Status: accepted (2026-12-23)

Summary: Running water whitens where it tears (`Pool::torn`): past slacker water, by how fast it turns on itself, and along a wall, by its speed there; the field carries its foam on and back to take off the smear (MacCormack, `Pool::froth`), so a streak stays a streak, and foam lasts 3 s for 2; white wraps the door jambs and trails off down the corridor; 30 of 32 blind

Changes: revises 0229 (what whitens the field, how long its foam lasts), extends 0382

## Context

With the flood standing level (ADR 0382) the Titanic's corridor lost most of its white. What made it
was tuned for water pumped to 5 m/s: the field whitened where water ran over 1.6 m/s and faster than
its own waves, or stood steep. Level water at 1.5 to 2 m/s, half a metre to a metre deep, does
neither. Reviewers named it at once: fast water that slipped past door frames without a mark.

Printed column by column, the field showed a second fault. Foam made at a jamb was gone two metres on,
and the whole corridor's width held an even 0.03 to 0.10 of it, less than is drawn at all. Each frame
moved the foam a tenth of a column by blending four neighbours, which spreads a streak by most of a
metre in two seconds.

## Decision

1. **Water tears where its speed changes across its way** (`torn`): by its turn (0.6 to 2.2 a second),
   and beside a wall by its speed along it (0.7 to 1.9 m/s), only where it is over some 5 to 20 cm
   deep. It whitens in a fifth of a second (`TEARS_AT`), as it is past a jamb in no more. The middle
   of an even current stays dark, which is what kept ADR 0229's carpet away, and does still.
2. **Foam is carried on and back again, and half the error taken off**, held between what its
   neighbours hold. A patch three columns wide keeps over three quarters of what time leaves it after
   1.5 m. Its hard front lags by a column in six.
3. **It lasts 3 s**, for 2.

## Consequences

- Two blind reviewers took it over main in 30 of 32 pairs (realism 6.0 to 5.0 of 10), the most of any
  round. Both named the white water at the bathroom's door as the most convincing.
- Both lost pairs are one moment: a patch in the middle of the corridor that the watcher's own body
  makes, wading, with nothing in the picture to say so.
- In the tug a man wading leaves a wake. Her squash court whitens a little further from its door.
- The foam step costs some 1.2 ms more a frame on the water's thread for a deck of 23,000 columns all
  under water (2.5 ms for 1.3), its first form 1.5 ms; no frame waits for it.
- Left to do, as they named it: foam seen close is a flat lace with round holes, the water's surface
  is too smooth for its speed, and it meets walls with no run-up.
