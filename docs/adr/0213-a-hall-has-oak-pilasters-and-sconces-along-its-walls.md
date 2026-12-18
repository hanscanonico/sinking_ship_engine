# 0213 — A hall has oak pilasters and sconces along its walls

Status: accepted (2026-12-18)

## Context

The Titanic's landings and entrances (a room named a staircase or an entrance: the grand
staircase's six decks, the aft staircase, the first-class and second-class entrances) are her
largest rooms after the saloons, 150 to 190 m² a deck. Their walls were dressed with one carved
clock panel a room and nothing else: runs of flat panelling 10 to 20 m long from the deck to
the deckhead. The smoking room and the reception room, lined the same way, have pilasters.

## Decision

A landing or an entrance is dressed along every wall as the smoking room is:

- a pilaster each 2.5 m (`PILASTER_PITCH`), base, shaft and capital, where the wall is clear
  of doors, glass, stairs and the clock panel;
- a sconce each 3 m between them (`SCONCE_PITCH`), none within 0.4 m of a pilaster.

Its pilasters are painted as wood, like the smoking room's, and their capitals as brass, like
the dining saloon's: oak under gilt, as its balustrades are (ADR 0203).

The parts are the kit's own. A sconce glows; it is no lamp and lights nothing.

## Consequences

- The Titanic's public fittings go from 787 placements to 1,569; her drawn snapshot is
  rewritten. No other ship has such a room.
- Nothing moves in the sim: a pilaster stands 0.15 m either side of its middle against a wall
  and blocks nobody.
