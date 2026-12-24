# 0443 — Every wall her water strikes throws its spray

Status: accepted (2026-12-24)

Summary: Her water's spray has room for all a flooded corridor throws (`MOST`, `CLUMPS_MOST`, `LUMPS_MOST`, `BEADS_MOST` in `flood_spray.rs`): its limits were full in 58 to 83% of steps, and water struck a wall and threw nothing; froth rises from the water up, most of it barely leaving, in smaller lumps whose largest fly least; past 2.5 m the grains are fewer and wider (`FINE_TO`, `COARSEST`), none are spent where the eye is too near to be shown them, and open crests throw a third as often, a film's blows no froth; a splash's grains have draws of their own; 31 of 32 blind, in the Titanic's corridor

Changes: extends 0331, 0372, 0418 (what throws spray); revises 0372 (the lumps' size and rise)

## Context

Round after round, reviewers named two faults where water meets her walls: a bare, saw-toothed edge, and
spray "of separate dots", like confetti. Changing the lumps alone drew 12 and then 16 of 32: whichever
version happened to have a splash at that door won the pair.

Counting said why. In 375 steps of film in the Titanic's flooded corridor, on main:

| Limit | Full in |
|---|---|
| 80 clumps | 68% of steps |
| 12,000 lumps of froth | 83% |
| 6,000 drops | 58% |

A burst that found no room was dropped, whatever its force. And lumps within 1.2 m of the eye, drawn
wholly clear since ADR 0418, took room from those that show.

## Decision

- **Room for all of it**: 320 bursts, 1,200 clumps, 60,000 lumps, 12,000 drops. A step fills at most a
  quarter of the room left (`FILLS`): asked for more, every splash thins alike and no wall goes bare.
- **Fewer, wider grains far off.** Past 2.5 m a grain is as much wider as it is farther, up to 2.5 times,
  and there are fewer by the square of it: as much of the picture is covered.
- **None where they are not drawn**, within 1.2 m of the eye.
- **Open crests throw a third as often** (5 a second and not 14): with room for them all, they strewed
  specks over dark water with no splash under them.
- **Froth rises from the water up.** Most lumps barely leave it and few fly high; the largest fly at a
  quarter of the smallest's speed, are at most 4.5 cm wide (7 before), and there are half as many again. A
  clump pours for 0.18 to 0.45 s (0.1 to 0.3 before). All as fast, they flew off as one flat cloud.
- **A film throws no froth**: off a wall struck, it comes with the water's depth, from 6 to 20 cm (`BLOWS`).
  With room for it, a sheet on the squash court's floor left snowballs along the wall.
- **A splash's grains have draws of their own** (`strewn`): sharing the clumps', one grain more moved
  every splash after it, and two builds could not be compared.

## How it was judged

Blind, 16 pairs to each of two new reviewers, against main with only its draws parted:

| | Won | Realism |
|---|---|---|
| Large lumps slower, half as many again | 12 of 32 | 5.4 to 5.6 |
| Froth from the water up | 16 of 32 | 5.5 to 5.5 |
| The same, with room for all | 32 of 32 | 5.9 to 5.2 |
| As shipped: far grains fewer, crests quieter | 31 of 32 | 5.9 to 5.1 |

The first two were held to main as it was, their splashes at other moments than its own.

## Consequences

- Over the 34 s of film as the corridor floods, alone on the card, the `clear` pass took 6.3 and 6.1 ms
  against main's 6.1 and 5.4: about 0.5 ms more, where two runs of one build differ by 0.6. Whole frames
  were no slower (21.3 and 21.0 ms against 21.6 and 20.8).
- A median step holds 21,000 lumps (12,000 before) and 3,400 drops.
- The sharing out of the room and `BLOWS` came after the last review and the timing: the corridor's films
  are all but the same with them (0.2 to 0.8 levels apart), the court's and the tug's looked at by eye.
- Reviewers still name grains of one size with no drop drawn out or glinting, and, where spray is dense,
  a band along the wall too even to be bursts.
- White made by crests folding over their lee, tried first, lost (15 and 12 of 32) and is not in.
