# 0353 — Fouled water is darker than her walls, and opaque water mirrors whole

Status: accepted (2026-12-22); revises 0350 (its colour), 0223 (its polarised mirror)

Summary: Fouled water is darker than her walls, and opaque water mirrors whole: the mirror is cut looked down on only as far as the water is seen through (`POLARISED_CLEAR`), and fouled water scatters half as much and absorbs half as much again, so the room shows in it; 31 of 32 blind

Changes: revises 0350 (its colour), 0223 (its polarised mirror)

## Context

Both reviewers of ADR 0350 named the same two faults in the fouled water it had just been given: it
was matt, "like milky coffee", with nothing of the room in it but the lamp and the door, and it
faded into the far wall over a wide band.

- Its mirror was cut to 0.4 looked down on (`POLARISED`, ADR 0223), so that what is drowned shows.
  Nothing drowned shows in opaque water.
- Its body was as bright as the painted walls it should have mirrored, and drowned their image.

## Decision

1. **The mirror is cut only as far as the water is seen through** (`POLARISED_CLEAR`): as before with
   half the light or more left, not at all under a tenth. It holds for all water, and so for clear
   water too where it is some metres deep.
2. **Fouled water scatters about half as much and absorbs half as much again** (`FOULED_SCATTER`,
   `FOULED_ABSORB`). A floor is lost under 30 cm of it, not 50.
3. **The eye under it keeps what ADR 0350 gave it**, now as figures of its own (`FOUL_ABSORB`,
   `FOUL_SCATTER` in `wet_eye`).

Held to main by a blind review as ADR 0253 asks, in the tug, sixteen pairs to each of two reviewers:
**31 of 32** (16 and 15), the bar being 24. Realism of ten, new and main: 5.8 and 4.7. The one lost is
a man wading, called even.

The mirror alone, with the denser water, moved no pixel of the tug by over 24: it is the darker body
that lets the mirror show.

## Consequences

- In the Titanic's boiler room 6 the buckets and the pipe on the wall show broken in the water.
- What lies on an engine room's floor is hidden sooner as it floods.
- Seen in the new water only, or far more in it: hard-edged grey blotches by the tug's near stairs and
  thin wiry lines beside the door's reflection. They look to be where the mirror found on the
  screen ends and the room's own begins; main has them faintly. Not mended here.
- Named in both versions, and next: foam as a flat white print, a wader who raises no swell before his
  legs nor waves to the walls, a waterline without a bright, moving edge.
- Of the 19 looks only `freighter-flooding`, her engine room, changes and is accepted.
- No frame was timed; the shader gains one smoothstep.
