# 0454 — A soaked wall looks soaked

Status: accepted (2026-12-24)

Summary: What her water has soaked of a wall is darker (`WET_WALL_DARKENS` 0.88 of the way to its colour squared, floors still 0.6) and, while water stands against it, threads of clear water run down it (`shed_at` in `wet_map.wgsl`, a relief with no colour of its own); drops flung over the line are small, soft and faint where they were hard-edged blotches; 25 of 32 blind, in the Titanic's corridor; white froth left on walls drew 11 of 32 and is not in

Changes: extends 0418 (walls slapped and wet), 0335 (its tide line)

## Context

Reviewers named how water meets her walls in every round: "bare, dry wood against violent water". Painted by
how wet they are, the walls were soaked in a broad band all along the flood, up to where it slaps. In the
picture that band could hardly be told from dry wood.

## Decision

- A wall soaked through goes nearly all the way to its colour squared. A floor goes as far as it did: under
  her lamps its planks must still be read.
- Threads some 3 cm wide and 34 long run down flat walls at 0.45 m/s where water stands now. They lean the
  face and no more, so they show by what they mirror. Not over a rail's round, where each was a white dash.
- They are measured along the wall itself. Along her axes, a door standing open got a comb.

## How it was judged

Blind against main at 459's merge, two new reviewers a round:

| | Won |
|---|---|
| White lace left by each slap, sliding down | 11 of 32: "frost", "scratches", "blades of grass" |
| Darker, with clear threads | 16 of 32: main's blotches stood out on the darker wall, and dashes on the rail |
| The same, both mended | 25 of 32, realism 5.9 to 5.5 |

They said the water itself was alike in every pair, and called 11 of the last 32 too close. The squash court
and the tug were looked at by eye in the second build: a soft damp band on the court's plaster, the tug as it was.

## Consequences

- One reviewer took the streaks on dark panelling for brush strokes: they are close to one height.
- No cost was measured: the `main` pass took 7.5 and 7.3 ms on average without it and 7.6 and 6.9 with it,
  over the corridor's wave (1600x900, two runs each, alone, the order swapped).
- The wet map knows the mark water left and not its level. The level was tried (`attempt/froth-left-on-walls`)
  as the test for a drowned floor (ADR 0450) and was worse there.
