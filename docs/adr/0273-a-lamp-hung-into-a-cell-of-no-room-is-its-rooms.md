# 0273 — A lamp hung up into a cell of no room is its room's

Status: accepted (2026-12-20)

Summary: A lamp hung up into a cell of no room is its room's: the sim powers only cells that list a room, and the steamer's steering gear rises into her poop space, so its two lamps hung unlit; a lamp whose light stands in no cell, or in one of no room, takes the power of the cell that lists its room, the nearest of several

Changes: extends 0272

## Context

A lamp is lit by the power of the cell its light stands in (`ShipLamps::lit_at`), and the sim
powers only the cells that list a room (`ShipPower`: a cell of no room has no lamp of its
own, so it is dark from the start). A room may rise out of the cell that lists it: the
steamer's steering gear stands in her aft peak and its deckhead is her poop's, so its two
lamps hang in her poop space, a cell that lists no room. They hung there unlit, the room
metering at EV 0.1 by day.

ADR 0272 left it as a fault of her data. It is the drawing's: the lamp is the steering
gear's, and her cells say whose power that room is on.

## Decision

Each lamp keeps the cell that lists its room by name, the nearest to its light where several
do (313 of the Titanic's names are several rooms'). Where its light stands in no cell, or in one that
lists no room, the lamp takes that cell's power instead.

## Consequences

- The steamer's steering gear is lit (EV 1.6 by day) and goes dark with her aft peak
  (`a_lamp_hung_up_into_a_cell_of_no_room_takes_its_own_rooms_power`). No other lamp of the
  fleet changes: these two were the only ones in such a cell.
- A lamp in no cell at all was always on mains; one whose room a cell lists now follows it.
- Drawn only: her data and the sim are as they were.
