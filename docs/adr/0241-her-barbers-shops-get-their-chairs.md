# 0241 — Her barber's shops get their chairs

Status: accepted (2026-12-19)

Summary: Her barber's shops get their chairs: a `barber_chair` made here by its Blender script, a furniture kind drawn facing its basin, the furnisher's plan for a room named a barber's (two basins, a chair before each, a settee; a piece's seat now part of its `Spec`, the desk's chair too), a glass over each basin, and the room check asking the shop for its chair (the Titanic's two shops: 10 boxes more)

Changes: revises 0234 (the desk's chair stood as any piece's seat)

## Context

The Titanic has two barber's shops (C deck's and second class's on E deck). Each is a service
room no plan of the furnisher's named, so it was dressed as a store: two shelves on bare walls.
Seen in game, nothing said what the room was for.

## Decision

- A model made here, `barber_chair` in the furnishings kit (`tools/models/furnishings.py`, ADR
  0123), built by its script in headless Blender, no model generated and no credit spent: a
  leather seat, back and head rest on an enamelled foot, two arms, a nickel foot rest before it
  and the lever that raises it; 0.66 × 0.86 × 1.16 m, 2,356 triangles.
- A furniture kind, `BarberChair`, drawn as that model facing the nearest basin.
- The furnisher's `Plan::Barber`, for a room named a barber's: up to two wash basins along its
  walls, 0.7 m apart, a chair before each 0.3 m off it, and a settee to wait on. A piece's seat
  is now part of its `Spec` (`Seat`: its kind, its box, how far off it stands), so the desk's
  chair (ADR 0234) and the barber's are stood by the same code.
- `RoomDressing` dresses a barber's shop as its own kind: a glass over each basin (the public
  rooms' mirror at 0.6, its foot above the splashback), one shelf and a coat.
- The room check asks a barber's shop for its chair (`missing`), lets the chair stand before its
  basin's front, and finds a barber's chair in any other room out of place.

## Consequences

- The Titanic is refurnished: 1,138 to 1,148 boxes (4 basins, 4 chairs, 2 settees), no bonus
  spot moved. Her room findings stay at 222 (229 across the fleet): the new need is met.
- Her data changes, so `drawn/titanic.txt` is rewritten; the reference's goldens read their own
  fleet and do not move.
- The other ships have no barber's shop and are furnished and drawn as before.
