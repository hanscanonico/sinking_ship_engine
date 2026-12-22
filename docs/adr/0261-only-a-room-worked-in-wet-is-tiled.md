# 0261 — Only a room worked in wet is tiled

Status: accepted (2026-12-19)

Summary: Only a room worked in wet is tiled: a service room is lined by what is done in it, read from its name; an office (the Marconi, chart and navigating rooms among them) as a cabin, a dry workroom (carpenter's shop, lamp room, linen and wardrobe rooms) painted on boards, a workshop as its cell, the gymnasium in painted pine over an oak dado on its linoleum, and only the rest in a galley's tile

## Context

A room's lining comes from its kind and its name (`room_lining::for_room`). Every service room
took one lining: white wall tile over red quarry tile. That is right for a galley, a pantry, a
lavatory or a butcher's shop. It is wrong for the rooms her officers and clerks work in, which
are service rooms too: on the Titanic the Marconi room, the chart room, the navigating room and
the enquiry office stood in a galley's tile, with their desks and pigeonholes hung on it, and
so did her carpenter's shop, lamp room and the linen and wardrobe rooms among her cabins. Her
workshop, beside the engines, was tiled too. Her gymnasium had linoleum underfoot (#279) and
tile to the deckhead, and read as a bathroom with a rowing machine in it.

## Decision

A service room is lined by what is done in it, read from its name:

1. **An office** (`room_kinds::is_office`: an office, the Marconi and silent rooms, the chart
   and navigating rooms) is lined as a cabin: white paint over a mahogany dado, boards
   underfoot.
2. **A dry workroom** (`Says::Workroom`: a carpenter's shop, lamp room, darkroom, instrument
   room, printer's room, wardrobe room, cloak room, linen room) is painted, on boards, with no
   dado.
3. **A workshop** (`Says::Workshop`) takes its cell's lining: among her engines it is plated as
   they are.
4. **The gymnasium** keeps its linoleum, under painted pine and an oak dado, as hers was.
5. **Every other service room** keeps the tile: where food is made or kept, where her people
   wash, the surgery, the barber's.

`is_office` moves from the service family to `room_kinds`, where her rooms' words are read.

## Consequences

- On the Titanic 13 offices, 34 dry workrooms, the workshop and the gymnasium change their
  lining; no other ship has such a room, and only her snapshot's `rooms linings` moves.
- Drawn only: her data, the sim and the bots are as they were.
- A new name for a dry working room is tiled until its word is added to `Says::Workroom`.
