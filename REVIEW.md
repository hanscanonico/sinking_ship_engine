# What a diff is asked before its pull request

The faults that came back in the pull requests merged from 2026-12-13 to 2026-12-27 (ADR 0582),
as questions no tool can answer. Ask every one of your own diff, or of the one you review. A "no"
is mended in the same change, or told in the description under what is left. What a tool can
hold is in `tools/lint.py`, the hooks and CI, not here.

## What she is, read alike by all

1. **Does each fact about her come from the one function that answers it?** Indoors or out, a
   doorway or a gap, a room's kind, whose power a lamp is on, where a rail holds: a second reading
   of it drifts from the first. Figures stood black where her faces were lit (#168), a rail was
   drawn where it did not hold (#324), a lamp hung unlit in a powered room (#297).
2. **Has a new kind of thing reached everyone who reads its like?** For a prop, a solid, a window,
   a word in a room's name: the bots, the contacts, the furnisher, the room check, the drawing.
   Wares made solid shut stairs to the bots (#306, mended by #313); windows made for a house were
   unknown to the racks hung over them (#262).
3. **Is a thing judged by its whole extent, and is a search bounded every way?** Its middle alone
   took promenade walls for boats (#158), and missed the deck's edge over a swimmer (#353) and a
   current at its corners (#432). A search upward with no ceiling found a wall 11 m above a door
   (#163).

## What changes from tick to tick

4. **Does what crosses a threshold ease over it?** A body goes at most a step a tick
   (`Movement::put_a_step`), a light fades, a set chosen by nearness or by room changes by shares.
   Walk the eye and a body over the edge, both ways. Lamps ranked by room blinked at each doorway
   the day they were merged (#170, mended by #171).
5. **Has the same fault been looked for in its siblings?** On its feet, in the air, swimming,
   crawling, climbing, on a prop; a wall and a deck; a stairwell and a door. The throw mended for
   feet (#360) was mended again in the air (#372), swimming (#386), off a crate (#397) and on a
   ladder (#460); the pull at a stairwell (#420) again at a door (#426). Name in the description
   the siblings you looked at.
6. **Does a bot's waiting end?** Whatever it presses at, it gives up after a time that other
   intents pause and never start again. A brace restarted the count, and two bots stood at a wall
   for minutes (#326).

## Limits and numbers

7. **What does a full limit drop, and who sees it?** For the nearest N, a cap on splashes, the
   batches: count what is dropped at her busiest place. Walls stayed bare because the spray's
   limits were full in most steps (#452); a new staircase took the corridor's place among the four
   floors of detailed water (#430, mended by #433).
8. **Which numbers were tuned while the fault stood?** A mended fault leaves them wrong. With the
   doorway's false pump gone (#403), the flood lost its foam (#407) and its chop (#409).

## Proof

9. **Is each difference you did not expect traced to its cause?** Before a look or a digest is
   accepted as stale, take it on main's own build: only one that differs there too was stale. A
   look that hung on how busy the machine was got accepted as a change (#252, found by #351).
10. **Does each test set up what it asserts?** One that plays a seed and waits for something to
    happen breaks when the bots change (#312, #382): place the seats. One that reads a cache of
    the whole process shares it with the tests beside it (#197).
