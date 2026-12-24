# 0429 — Her water reaches thin walls, and slumps onto a dry floor

Status: accepted (2026-12-24)

Summary: The drawn water runs on from its lattice line to the face of a wall thinner than the 25 cm column it fills (`aprons` in `flood_mesh`; up to 12 cm of dry floor lay bare beside deep water, as at the stair room's door), its shared corners left where they are so that nothing parts; and a current crossing from deep water onto a film counts by how even the two depths are (`Pool::speed`), where it had held 20 cm of water upright beside a dry floor behind a door's post

Changes: extends 0159 (how its face is meshed, how its water is moved), 0417 (whose corners are shared)

## Context

Four blind reviews of the Titanic's deeper flood named dry floor beside deep water at the foot of the
stair room's open door. Two faults were found, at two doors.

1. **In the plan.** Her walls are some 6 cm thick. One that covers a column's middle takes the whole
   column out, and the water beside it ended at the column's edge, up to 12 cm short of the wall.
2. **In the flow.** Behind the post a current comes past, the floor stayed dry beside 20 cm of water: the
   current's own way was carried through the door and outweighed the fall onto the dry floor.

## Decision

- The plan says where a wall's face is, past the lattice line too (`up_to`). The mesh lays an apron from
  the line to it, off the same corners. Moving the corners themselves was tried: it opened a black slit
  at the wall's end, where columns no longer shared them.
- What a crossing current carries over a face is taken by twice the shallower depth over the deeper, one
  at most. Where the shallower is half as deep or more, nothing changes. Dropped only where the floor is
  quite dry, a film came and the wall of water stood again.

## How it was checked

- `no_floor_is_bare_between_water_and_a_wall_thinner_than_a_column`,
  `water_reaches_a_wall_thinner_than_the_columns_it_stands_in`, and
  `a_current_past_a_door_leaves_no_dry_floor_beside_its_post`, which failed before (0 beside 20 cm).
- The deck's flood is as it was: 185.5 m3 for 185.3 at 415 s, the same speeds.
- Filmed beside main in the corridor (three ways), the squash court and the tug. No blind review: it
  mends holes, as 0416 and 0417 did.

## Consequences

- An apron has cuts along its wall and none across. Cut as a whole column is, they were 12 % more corners;
  what they cost now is not timed.
- Froth lies flat white, a hand wide, at the foot of a post water laps round, with the hinge seen in it.
- Where water had stopped short of a wall it now meets it, so its thin bright line is drawn there too.
