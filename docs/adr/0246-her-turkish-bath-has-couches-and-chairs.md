# 0246 — Her Turkish bath has couches and chairs

Status: accepted (2026-12-19)

Summary: Her Turkish bath's floors are furnished (`Plan::Turkish`), with no new model: couches and two armchairs in the cooling room by its size, armchairs in the hot and temperate rooms, a bench in the steam room where one fits, a couch and a basin in each shampooing room; its lobbies stay clear (the Titanic: 15 boxes more)

## Context

The Titanic's Turkish bath has its walls (a Moorish dado, a frieze, niches, lanterns:
`service_fittings`) and nothing on its floors: its rooms are of kind Bath and no plan of the
furnisher's named them. Seen in game.

## Decision

`Plan::Turkish`, for a room named of the Turkish bath, by what a bather does in it. No new
model: the pieces her sitting rooms and her surgery use.

- **Cooling room**: a couch (a settee) along its walls to each 6 m² of floor, six at most, and
  two armchairs.
- **Hot and temperate rooms**: an armchair to each 5 m², four at most.
- **Steam room**: a bench along a wall, where one fits.
- **Shampooing room**: a couch to lie on (a berth) and a basin. The room check lets a berth
  stand there.
- Its lobbies stay clear: they are its ways.
- **Its tiles stay behind its furniture.** A wall part is left out where a box stands before
  the wall (`WallDresser::clear`), which took the dado, the frieze over it and the niches from
  every bay a couch stood in: the first stills showed plain white walls. The dado is 16 mm of
  tile on the wall, the frieze and the niches hang over 1 m up: `clear_behind_furniture` leaves
  the furnisher's own pieces out of that test, and the Turkish bath's three parts use it.

## Consequences

- The Titanic is refurnished: 1,191 to 1,206 boxes. Her cooling room holds three couches and
  two armchairs, her hot room two armchairs, her temperate room four, each shampooing room a
  couch and a basin; her steam room, 1.6 m deep with two doorways, takes no bench.
  One bonus spot moves 0.03 m within a shampooing room.
- Her Turkish bath keeps every dado, frieze and niche it had bare; a test holds the counts
  with and without her furniture.
- Her room findings stay at 222 (229 across the fleet).
- Her data changes, so `drawn/titanic.txt` is rewritten; the reference's goldens read their own
  fleet and do not move. No other ship has a Turkish bath.
