# 0258 — A leaf leans on a side wall

Status: accepted (2026-12-19); extended by 0412 (a curtain where no leaf has a wall)

Summary: A leaf leans on a side wall: a wooden leaf with no wall to fold back on or stand square to is swung past square till its edge rests on a side wall 0.3 to 0.6 m off its jamb, only where it passes 0.1 m short of anywhere a body's centre comes, only into a cabin, bath, berths, service room or hold, laid last, and never at the cost of a berth or washstand; 38 leaves on the Titanic, rooms with no door 157 to 128; drawn only

Changes: extends 0149

## Context

The room check (ADR 0148) still found 157 cabins, bathrooms and dormitories on the Titanic
with a framed doorway and no leaf. A leaf stands open folded back on its own wall, square on a
side wall at most 0.3 m from its jamb, or as a pair (ADR 0149); no leaf stands where a body's
centre can come, since leaves are drawn and bodies walk through doorways.

For 103 of 168 such doorways no way had a wall at all. Most are a 1.1 m doorway in the narrow
end of a room 1.6 to 2.4 m wide: under a metre of wall beside either jamb, and the side wall
0.3 to 0.6 m off, too far for a square leaf.

## Decision

1. **A fourth way, `Open::Leant`**: a wooden leaf swung past square until its edge rests on a
   side wall 0.3 to 0.6 m from its jamb, 3 cm short of it. `Laid::lean` holds how far past
   square. It rests there: its hinge has no swing.
2. **Only where no centre comes.** A body's centre keeps its radius, 0.4 m, off the door's wall
   and off the side wall. The leaf must pass at least 0.1 m short of the nearest such spot,
   the margin a folded leaf has (`SWING_OFF`). For a 1.1 m leaf that allows a side wall up to
   about 0.48 m off.
3. **Into a room of one's own or of her work**: a cabin, bathroom, berths, a service room, a
   hold. Never across a passage, a stair or a public room: in her grand staircase two leaves
   leant cost two windows their frames.
4. **Laid last**, after every folded, square and paired leaf, so none of those loses its wall.
5. **Never at the cost of a berth or a washstand.** Her cabin fittings keep clear of the
   leaves, so a leaf leant can take the wall a berth hung on. The cabin fittings are placed
   with and without the leaves leant (about 30 ms each on the Titanic), and a leaf is taken
   back from any room that would hold fewer berths, folded berths and washstands.
6. **Her furnisher lays no leaf leant** (`lay_unleant`): her data was furnished clear of the
   other leaves, and stays as it is. A piece of hers in the corner refuses the leaf there.

## Consequences

- The Titanic: 38 leaves leant, in 18 cabins, 10 bathrooms, 6 service rooms, 3 stores and a
  dormitory. Rooms with a doorway and no leaf: 157 to 128 (`STILL_WRONG` lowered). No other
  ship has one: the fleet's findings go from 229 to 200.
- What it costs: 14 wall pieces that stood where the leaves now lean: seven lockers (in
  third-class rooms, their only one), three greatcoats, two pigeonholes of four, a mirror, a
  shelf. No berth; two washstands more, one folded berth fewer in a room that gained one of
  them.
- Still without a leaf, 128: the side wall over 0.48 m off, or furniture in the corner. Her
  furnisher keeping those corners free would hang more, but changes her data and so her
  matches: not done here.
- Drawn only: no match plays otherwise. Tests hold every leaf leant within 0.35 m of a wall
  along all its width, and no room the poorer by a berth or washstand. Looks the same, 19 of
  19; the Titanic's drawn snapshot is rewritten.
