# 0440 — Water meets thin walls with its waves and foam

Status: accepted (2026-12-24); extended by 0518 (shallow water too)

Summary: The strips that run water on to a wall thinner than its column (`aprons`, ADR 0429) now end on the face of the water round the wall's end, one strip to a place, where one hung 15 cm over the slope through a doorway; a wall whose face lies on a column's middle is met too; and the ripples run on into that column (`run_on` in `flood_ripples`), where they had stopped 17 cm short; the bright line where water touches a wall goes where it rushes (ADR 0435's `rushes`); 20 of 32 blind, merged as a repair

Changes: extends 0312 (what the ripples run on), 0429 (how its strips end); revises 0435 (its white patch at the door's post was such a strip, not froth)

## Context

A white scrap stood at the post of the stair room's door through every round of a day. ADR 0435 took
it for froth filling a crevice, and broke it finer. Filmed without ADR 0429's strips, it was gone.

- The corridor's water stands 65 cm over the stair room's, and slopes down through the doorway. The
  strip along the corridor's wall ran on level past the wall's end, over that slope. Round the end two
  strips covered one place at two heights.
- The next wall's face lies on z -3.125, a column's middle. `wall` in `flood_plan` began one row late
  there, so 12.5 cm of floor lay bare along it, and the strip beside it ended in the air.
- With water up to that wall, a dark band showed: the ripples end 4 cm inside the column, and lent
  foam and height to 8 cm past it.

## Decision

- A strip's outer corner at a wall's end lies on the edge of the column met round it, as that edge is
  rounded. Strips along x leave off where the one before the wall begins.
- `wall` begins with the column before the face, on a tie too.
- A column a thin wall fills is given to the ripples as its neighbour's water, up to the wall's face.
  It can hold one side's only: the deeper's. The other side is lent water from 16 cm off.
- The bright line of still water at what it touches fades as it rushes. Up against the panelling it
  was ruled the length of the corridor.

## How it was checked

- `water_round_a_thin_walls_end_is_one_face_from_the_high_side_to_the_low` and
  `water_reaches_a_wall_whose_face_is_on_a_columns_middle`, which failed before, and
  `water_runs_on_to_a_wall_thinner_than_the_column_it_fills_from_its_deeper_side`.
- Filmed beside main in the squash court and the tug: all but the same.
- Blind against main, 16 pairs each to two reviewers. The strips alone, with foam only lent: 16 of 32,
  for the ruled line. As merged: 20 (10 and 10), realism 5.6 and 5.6 for 5.1 and 5.3. That is under the 24 a
  change of look needs (ADR 0253); it is merged as a repair, as 0416, 0417 and 0429 were.

## Consequences

- An open door's leaf stands off its wall, and water now lies behind it: a crest there is cut on the
  leaf's upright edge. It was so before, but smaller. Both reviewers marked it once.
- The clear lip of water by the hand (`gb` 32 to 45) is as it was, and is not these strips' doing.
- Foam with harder edges was tried first, and lost (3 of 32, "peeling paint"): `attempt/torn-foam-edges`.
- The cost is not timed: a walk over the window's columns a frame for each deck near, and for a wall's
  texels up to 8 reads more.
