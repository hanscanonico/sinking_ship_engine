# 0201 — Her gymnasium given its machines

Status: accepted (2026-12-18)

Summary: Her gymnasium given its machines: a rowing machine, a cycle racing machine and an electric horse modelled in `furnishings.glb`, three kinds of furniture the furnisher stands along her gymnasium's two longest walls, clear of its wall bars

## Context

The Titanic's gymnasium, a room 13.8 m by 4.8 m on her boat deck with windows down both sides,
held four sets of wall bars and a mirror and nothing on its floor: a tiled corridor. The ship's
own had an electric horse, cycle racing machines before a dial and a rowing machine, and the room
is named for them.

## Decision

1. **Three models** in `tools/models/furnishings.py` (`furnishings.glb`), built from the kit's
   own finishes, each to the box the furnisher stands it in:

   | Part | Box (m) | Triangles | What |
   |---|---|---|---|
   | `gym_rower` | 2.0 × 0.7 × 0.6 | 1,900 | a sliding seat on two rails, a stretcher, two sculls on their outriggers |
   | `gym_cycle` | 1.5 × 0.5 × 1.2 | 2,820 | a cycle's frame and spoked wheel on a stand, a dial on a post before the rider |
   | `gym_horse` | 1.2 × 0.6 × 1.15 | 2,332 | a saddle on a ram over its motor's housing, stirrups, a handle |

2. **Three kinds of furniture** (`FurnitureKind::GymRower`, `GymCycle`, `GymHorse`), drawn as
   one model each, and a furnisher's plan for a room named a gymnasium (ADR 0134): a horse, a
   cycle and a rower, twice over, each 1.5 m from the last, along her two longest walls turn
   about.
3. **No piece stands before wall bars.** The furnisher reads where the service fittings hang
   them (`service_fittings::placements`) and keeps a body's lane round each set clear, as it
   keeps a door's leaf.
4. **The room check** holds a machine to a gymnasium and a gymnasium to a machine.

## Consequences

- Six more furnished boxes in `data/ships/titanic.json` (937), so her drawn snapshot and her walk
  graph's golden are rewritten; whole-match goldens and the quick soak's digests, none played on
  her, hold. The room check's findings are as they were (403 on her, none new).
- The machines are solid and still: nobody rides one.
- Not made: the camel, the punching bag, the weights and the dial on the wall.
