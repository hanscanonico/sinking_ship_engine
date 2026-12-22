# 0262 — Her galleries over her engines are machinery spaces

Status: accepted (2026-12-19)

Summary: Her galleries over her engines are machinery spaces: the Titanic's switchboard platform, CO2 evaporator room and brine pump room, a hold and two steerage rooms by their shape, are engine rooms by their name (plated, piped, grated as a gallery over machinery is), and the platform holds her main switchboard, a panel made here stood side by side down its longest clear wall; drawn only

## Context

A room's kind comes from its name, and where its name says nothing, from its shape
(`room_kinds`). Three of the Titanic's rooms on her orlop deck are named for machinery no word
in the table knew: the switchboard platform, the CO2 evaporator room and the brine pump room.
All three are galleries over her electric and reciprocating engine rooms, reached by a stair
from the engine room's floor. By their shape the platform came out a hold, lined in battens
and stowed with mail sacks, crates and coils of rope, and the other two steerage rooms, in
bare boards.

## Decision

1. **Named for machinery, a machinery space.** "switchboard", "evaporator" and "pump room" say
   an engine room's kind: plated as her engine rooms are, piped along the sides her shell is
   beyond, lit as they are, and grated underfoot, as any gallery over a machinery space with a
   stair up to it already was (`engine_gratings`; the steamer's flat).
2. **The platform holds her main switchboard.** A panel is made here
   (`tools/models/furnishings.py`, headless Blender, nothing generated): `switchboard`, a
   metre wide and two high, marble in an iron frame stood off its wall, two meters over three
   double-pole knife switches, four fuses and a rheostat's wheel, bus bars behind its foot.
   `RoomDressing` stands panels side by side down the wall of the platform that takes the
   longest unbroken run of them, each where the wall is clear from floor to its top
   (`Dressed::Switchboard`).

The panel stands 0.2 m out of its wall and is drawn only, as a coat on its hook is: a body's
centre comes no nearer a wall than its radius, 0.4 m.

## Consequences

- On the Titanic: 11 panels on the platform, 77 grating panels over her engine rooms, her
  hold dressing 59 pieces fewer. No other ship has such a room.
- Drawn only: her data, the sim and the bots are as they were.
- The evaporator and pump rooms are plated, piped and grated, and still hold no machine: one
  that stands on their floor is a solid, and waits on her data.
