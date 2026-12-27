# 0576 — No berth in a door's path, no sun past her side, and hazed panes on Low

Status: accepted (2026-12-27)

Summary: a cabin whose door swings at every place for a slung berth has one folded on a wall, 1.5 or 1.1 m long, its washstand moved off (`fold_one`), and none where no wall is long enough; a floor inside her looks for the sun as far in as the shadows' biases reach out, so none falls on its edge through her side (`SUN_MOST_INWARD`); with reflections off no picture is drawn past a pane, which is then hazed by salt (`WINDOW_HAZED`), not a clear view of a bare sea

Changes: revises 0564 (berths behind a door, thin decks, panes with no picture)

## Context

ADR 0564 left three of its faults in part. 32 of the Titanic's small cabins kept a slung berth in their door's path. On
Low a pane still showed a bare sea beside an open door that showed her deck. The steamer's dotted line of light had not
been found again. The run that first showed it, played once more, has it: along the foot of her side in the stokehold, on
the outer edge of the plate floor. That is behind the room's wall, where only a free eye comes.

## Decision

- **A berth folds where none can be slung.** These cabins are some 1.6 by 1.4 m. The longest stretch of wall clear of
  panes and of the door's swing takes a folded berth of 1.5 m or 1.1 m: two lengths, as each is a mesh of its own in six
  materials, and cut to each wall they took the Titanic from 1,991 batches to 2,093, over her 2,000. The washstand
  and locker, which stood there first, are placed again on what is left. Two cabins 1.1 m wide on F deck have no such
  wall and go without: `room_check` holds them at two.
- **A floor inside her looks for the sun from further in.** The bias of the shadow read, up to 2 cm, and that of the
  casters, 4 to 5, both go toward the sun. At a floor's outer edge they went through her plating, which was then no
  shade. The floor's own place is moved away from the sun, along the floor, by as much. Past 12 cm it is not: there the
  texels are wider than a wall is thick, and moved so, a fitting on the ferry's end wall caught the sun from outside.
- **A pane with no picture is hazed** where none is ever drawn (Low): 0.85 of it is the day its outer face stands in. It
  costs nothing, and gives the light it gave.

## Consequences

- `nothing_hangs_where_a_door_swings_nor_across_its_doorway` holds the Titanic as it does the others.
- The edges of sunlight on floors inside her move by 2 to 8 cm toward the sun, where they should be: 4 of 25 looks, by at
  most 891 pixels.
- A hazed pane shows no horizon, so on Low her list is read from her rooms alone, or through a door.
- The ring that filled a seat's view (ADR 0570) was played again to the same second, on the ferry at 07:08: it was the
  seat's own, and now stays at the foot of the view.
