# 0198 — Her halls, sitting rooms and pantries furnished

Status: accepted (2026-12-18); revised by 0248 (a pantry by its size), 0428 (her halls by name)

Summary: Her halls, sitting rooms and pantries furnished: the furnisher (ADR 0134) gives a bare entrance or open space a seat to each 18 m² along its walls (settees, benches in third class), a sitting room or private promenade a settee and two armchairs, a pantry, servery, bar or workshop up to three counters, the maids' and valets' saloon a mess's tables; no piece faces a mast, lies on a stair or closes the way to one (her stairs shut in the furnisher's grid, their ends kept reachable); 115 boxes more in the Titanic's data

## Context

ADR 0134's furnisher gave the Titanic's bare messes, cabins, washrooms, linen rooms and bakery
their solid furniture. A count of what the game draws in each of her rooms (`rooms --show`,
frames, doors and linings left out) still found bare floors where a match is fought most: her
entrances, the halls round her stairs that every seat climbs through as she floods, held a clock
and nothing else (first-class entrance, D deck: 151 m², 3 things; second-class entrance, B deck:
96 m², 1). Her sitting rooms and private promenades held pictures and a coat on a hook, her
pantries and serveries two wall shelves on a tiled box up to 70 m², her maids' and valets' saloon
and linen drying room nothing on the floor.

Models for all of it are already in the kit (`furniture.glb`: settee, armchair, bench, counter,
mess table; `furnishings.glb`: linen press), and the furnisher already knows how to stand a piece
against a wall without closing a doorway, a lane or the bots' walk graph.

## Decision

1. **Four more plans**, each only for a room still bare (ADR 0134):

   | Room | Pieces |
   |---|---|
   | An entrance or an open space (`Public`) | a seat to each 18 m² of a piece's floor, four at most to a piece, 2.5 m apart: settees, or plain benches in third class |
   | A sitting room, a private promenade | a settee and two armchairs to a piece |
   | A pantry, a servery, a bar, the workshop (`Service`) | up to three counters to a piece |
   | The maids' and valets' saloon | mess tables and benches, as a mess |

   The linen drying room is furnished as a linen room.
2. **A piece's front is kept clear of her masts.** A round box (a mast, a pillar) standing in the
   lane before a piece, taken by the square round it as the room checker takes it, refuses the
   place: the mainmast comes down through her second-class entrance aft, and a settee faced it.
3. **Her stairs are part of a room's floor to the furnisher.** Until now its grid of a room knew
   her boxes and walls only, which was enough for cabins and washrooms; her halls are built
   round stairs. A stair that rises from a room's floor or comes down through it is shut to a
   walker (its plan grown by the walk graph's reach, as a box is), the point a body steps on or
   off each of its ends at that floor is one more place that must stay reachable, and no piece
   or its lane lies on a stair. The first run without it put a bench beside the stairwell of her
   third-class entrance on F deck, in the 1.2 m between the well and the wall: the bots' walk
   graph lost a piece of that floor, and two of their tests could no longer reach G deck.
4. **Her data is furnished again**: 115 boxes more (36 settees, 13 armchairs, 9 benches, 50
   counters, 3 mess tables, 4 linen presses). Of the 816 before, one linen press moves off a
   stair's plan; the rest stand where they stood. The room check goes from 410 findings to 403;
   none is new.

## Consequences

- Her data's hash changes: a replay recorded on the Titanic before is refused. The bots' walk
  graph golden for her is rewritten (2364 zones before, 2365 now) with her drawn snapshot; the
  whole-match goldens and the quick soak's digests, none of them played on her, hold (ADR 0059,
  0117).
- A hall's seats are solid: a body is pushed out of them and a shove does not pass, as with all
  her furniture (ADR 0134). Each keeps a lane a body wide before it and stands off every doorway,
  stair and spawn, so no way through a hall is narrower than before by more than a seat's depth.
- Still bare, for want of models: her gymnasium (wall bars only), her squash court, her mail and
  baggage rooms' floors, and the middle of every large floor, since a piece stands only against
  a wall.
