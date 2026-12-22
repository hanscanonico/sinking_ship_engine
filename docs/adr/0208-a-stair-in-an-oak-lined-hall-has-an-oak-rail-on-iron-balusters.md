# 0208 — A stair in an oak-lined hall has an oak rail on iron balusters

Status: accepted (2026-12-18)

Summary: A stair in an oak-lined hall has an oak rail on iron balusters: in a landing or an entrance (ADR 0203's rooms) a flight's sides get one rail painted as wood, 2.2 times as thick, over the kit's stanchions painted as iron 0.14 m apart

## Context

ADR 0203 drew the railings round the stairwells of the Titanic's grand staircase and entrances as
balustrades: oak on iron. The flights themselves kept every lived-in stair's rails: two thin
brass tubes on stanchions 1.1 m apart. So a flight ran down from an oak balustrade as a ship's
ladder would, in the same hall.

## Decision

A stair that stands in a room whose style is a landing or an entrance (the room at its foot's
floor or its head's that holds its middle; ADR 0203's rooms) is given, on each open side:

- one rail, the kit's `stair_rail` painted as wood and 2.2 times as thick (`OAK_RAIL`), where
  another stair has a top and a middle rail in brass;
- its stanchions painted as iron and 0.14 m apart (`BALUSTER_SPACING`), as balusters.

The same kit parts, so nothing is modelled and nothing moves in the sim.

## Consequences

- Her stair fittings' placements go from 5,460 to 6,216 and her drawn snapshot is rewritten.
- A baluster is the kit's stanchion, a ball where each rail of a plain stair would cross it: not
  the balustrade's ovals.
