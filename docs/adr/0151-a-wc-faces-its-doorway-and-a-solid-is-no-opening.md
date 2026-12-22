# 0151 — A WC faces its doorway, and a solid is no opening

Status: accepted (2026-12-15)

Summary: A WC faces its doorway, and a solid is no opening: a gap in a room's walls with boxes standing past it all the way across, floor to over 1.9 m, is no doorway (`RoomWalls::opens`); a lone WC across from a doorway keeps only 0.5 m of its lane clear, the doorway held reachable at its threshold, and the checker reads a piece facing a doorway 0.5 m in or more as what it leads to; the Titanic refurnished; lavatories with no WC 13 → 6, WCs 132 → 156, `doorway_blocked` 110 → 8

Changes: revises 0134 (a doorway's lane; what is an opening), 0148 (a doorway led to a piece), 0150 (a lone WC facing a doorway)

## Context

After ADR 0150, 13 of the Titanic's lavatories still had no WC, though all were big enough for
one: the smallest, #506, is 1.38 × 1.50 m, and #1318 is 11.5 m². Two rules of the furnisher
(ADR 0134) took their floor.

- **A solid counted as an opening.** `RoomWalls::opens` asked only whether a thin wall stood
  across a gap in a room's walls. Where a thick box stood in the wall's line instead, from the
  floor to the deckhead (a casing, a trunk), the gap counted as a doorway. The furnisher kept a
  body's lane clear inside it, and the checker held it to a doorway's width. #1318 has one
  whole side against a 2.1 × 5.8 m casing, kept clear 0.8 m deep.
- **A WC never stood in a doorway's lane.** Every doorway kept 0.8 m clear inside it, across
  its width and 0.1 m past either jamb. In a WC closet, the WC stands across from the door and
  you stand in the doorway to use it. In #506 the WC fits 0.12 m inside that lane and no
  further.

## Decision

1. **A gap past which solids stand all the way across is not an opening.** `opens` samples the
   gap every 0.1 m, 0.3 m past it (`PAST`). The gap is closed where every sample lies in a box
   standing from the floor to above a full wall's height (1.9 m). A pillar before part of a
   wide doorway leaves it open.
2. **A WC with no cubicle may face a doorway** (`Spec::faces_door`, on the WC kept 0.5 m clear
   before it):
   - standing against the wall across from a doorway into another room or out, it keeps clear
     only 0.5 m of the doorway's lane (`Way::facing`) instead of a body's lane. The open join
     to more of its own room is no such doorway: a WC facing it narrowed the room's way through
     below a body, and her walk graph found a piece of the room no route reached;
   - the doorway is held reachable at its threshold, the first 0.1 m cell inside it
     (`Way::threshold`), not 0.5 m in, so the floor before the WC may be too narrow for a body;
   - every other doorway, spawn and bonus spot still meets as before.
3. **The checker reads such a piece as what the doorway leads to** (`Look::led_to`): a piece
   facing a doorway from at least its front's depth (0.5 m) in does not narrow it.
4. The Titanic is refurnished.

## Consequences

- Lavatories with no WC: 13 → 6. The six are rooms a WC would cut a way through, a 0.94 m wide
  passage open at both ends, rooms with a spawn in them, and rooms the doorway lanes and open
  leaves fill.
- The closed gaps free floor across her: WCs 132 → 156 (124 cubicles), wash basins 150 → 170,
  bathtubs 54 → 66, berths 51 → 61, desks 39 → 48, linen shelves 16 → 20.
- `doorway_blocked` goes from 110 to 8: the rest were gaps into solids. Bathrooms with no bath:
  93 → 81. More desks bring more `desk_without_chair` (39 → 48). Fleet findings: 528 → 413.
