# 0324 — A seat held on its own way is not thrown, and the soak counts every one by its sort

Status: accepted (2026-12-22)

Summary: The soak's `thrown` is what a tick moves a seat beyond its own way cut short by a wall or turned along one (`checks::beyond_its_way`), so a shoved seat a wall stops is none; every seat thrown is counted by its sort (alone or by a seat; swimming, on or off its feet, into or out of a swim), not a match's first twelve; 33,077 to 19,655 over the same 3,840 matches, earlier figures not comparable

Changes: revises 0278; notes 0314, 0323

## Context

The soak counts a seat thrown when a tick moves it more than 20 cm in her plane beyond its
speed (ADR 0278): the distance between where it is and where its speed would have brought it.
A seat walking goes under 20 cm a tick, so a wall that stops it was never counted. A seat
shoved is another matter: it goes 22 m/s, 0.73 m a tick, and the tick a wall stops it 0.29 m
along that way, it is 0.44 m short of where its speed led and was counted thrown. Followed tick by tick
(the tug, seed 7, seat 2 in her wheelhouse) that is all there was: a shoved seat stopped by a
wall, as it should be. Most of what the soak counted on seats on their feet was this.

The report keeps a match's first twelve findings of a kind and counts the rest. ADR 0314 and
0323 sorted the thrown by reading the kept ones, a quarter of the matches having more than
twelve: their sorts, and the "all seats thrown" they give, are of the kept, not of all.

## Decision

- **Thrown is what a tick moves a seat beyond its own way** (`checks::beyond_its_way`): the
  distance from its move to the nearest move its speed could have given it, cut short by a
  wall or turned along one. Those are the disc whose diameter is the way its speed gives, a
  slide along any wall lying on its rim. A seat standing still has a disc of one point, so
  nothing changes for it; a seat put back against its way, aside of it or further than it
  is thrown as before. Still held to the nearer of the speed it had and the speed it has.
- **The soak counts every seat thrown by its sort**, the kept and the rest: alone or by a
  seat (one within 1.2 m), and swimming, on its feet, off its feet or going into or out of a
  swim. Each match's `thrown` in `report.json` and `report.md`'s "Seats thrown, every one by
  its sort" say them; sort a run by those, and read the kept findings for where and why, each
  now with how fast the seat was going before and after.

## Consequences

- Over the same 3,840 matches (five ships, seeds 1 to 768, 8 seats; the measure moves no
  match), seats thrown fall from 33,077 to 19,655: the rest were seats held on their way.

  | | alone | by a seat |
  |---|---|---|
  | on its feet | 2,879 | 6,485 |
  | off its feet | 2,820 | 1,511 |
  | swimming | 2,938 | 632 |
  | into or out of a swim | 1,694 | 696 |

- Counted in full, what ADR 0314 and 0323 gained is more than they say, a swimmer put back
  every few ticks filling its match's twelve: all seats thrown 36,565 to 35,639 for ADR 0314
  and 37,336 to 33,077 for ADR 0323, by the measure of their day. Their sorts stand as
  shares of the kept. Figures before this ADR are not comparable with figures after it.
- The contact probe's own `thrown` (ADR 0271) is a walk's, under 0.2 m a tick: unchanged.
- Tests: `a_move_cut_short_or_turned_along_a_wall_is_not_beyond_its_way`,
  `a_move_no_slide_of_its_way_gives_is_beyond_it_by_what_is_over` (`game/bots/tests/checks.rs`).
