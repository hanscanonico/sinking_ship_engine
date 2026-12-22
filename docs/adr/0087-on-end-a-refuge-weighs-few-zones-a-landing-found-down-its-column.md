# 0087 — On end, a refuge weighs the few zones that could be it, and a landing is found down its column

Status: accepted (2026-12-11); revised by 0089

Summary: On end, a bot reads less for the same answers: a refuge keeps the poses it looked at and marks down only a zone that could be it (`WalkGraph::lowest_under`), a landing is found down its column of levels (`LevelColumns`, `Surfaces::highest_scanned` the plain answer), wet platforms read by height alone, her deck areas summed once

Changes: revises 0084 (a think on end and a swimmer's search, its "Not done": done)

## Context

ADR 0084 left two costs a bots-only Titanic match pays every time once she stands on end
(seed 1: whole, on end at tick 28537; her frame there has 55,515 floors and 55,526 blockers,
73,134 zones in a match, 222,060 corners and a chain of 914,324 cells under them): what a
bot's think costs, and a swimmer's search. Timed again part by part on the code as it was
(seed 1, the soak's thread cycles, scopes that are not kept):

- **A think on end** ran 4.8 ms at 64 seats, 3.6 ms of it `WalkGraph::lowest_all` (3.4 ms a
  think at 8 seats, 12.7 at its worst; 0.26 ms upright). `flooded_share` was 0.39–0.46 ms,
  not the 8–10 ms ADR 0084 gave it: that was a timer inside `platforms_wet`, asked millions
  of times, timing itself.
- **Why every think paid it**: `BotRefuge::look` copied every zone's floor over its water
  under each pose it looked at, and a think reads a new pose. It did so to mark down, by the
  water seen rising, every zone the search reached: 168 of them on end (1,330 upright), of
  which 3 to 9 could be the answer.
- **The swimmer's search** (tick 32109, 40.8 ms): 41 `nearest_climb`s made 12,083
  `climb_out`s, and nearly all of it was `Surfaces::landing` under them. On end a grid column
  holds some 433 surfaces one over another, and `highest_at_or_below` asked every one of them
  at each call. The same lookup ran 10.5 million times in ticks 24000–28000 at 8 seats.

## Decision

Nothing a match computes changes: each answer is the same number or surface as before, to
the bit, found by reading less.

1. **A refuge keeps the poses, not every zone's height under them.** `BotRefuge` keeps the
   pose of its latest look and of the one a window ago (`walk_graph::LowestSeen`: the pose
   and the chain of cells under her corners in its map, the shared lists themselves). A
   zone's floor over its water under either is read when the zone is weighed
   (`WalkGraph::lowest_under`, `StillPoints::above_water_under`): the same corners, cells and
   levels in the same order as `lowest_all`, with no pose read and nothing kept.
2. **Only a zone that could be the refuge is marked down.** A rise is never under 0, so
   while `refuge_rise_s` is not either (the data's is 30; were it, every zone is marked down
   as before) a zone marked down stands no higher than it stands. A zone that stands no
   higher than the best so far cannot become the best, and is passed over unless it is the
   refuge kept, whose marked height the choice needs. Zones are still weighed in number
   order, so a tie still goes where it went.
3. **A landing is found down its column.** `LevelColumns` keeps, per column of the surfaces'
   grid, its level surfaces by height, highest first, a height shared going to the lower
   number; a column is read off the grid the first time a point in it is asked, and shared
   by every copy of that `Surfaces` (`shared_like`). `highest_at_or_below` starts at the
   point's height (a binary search) and takes the first surface that holds the point: under
   the bound, in a band the grid would hand (`SpatialIndex::column_up_to`), not gone, the
   point inside it. A stair, and a blocker a funnel stands on, are no level: they are asked
   how high they are at the point, as before, and so are the crates' lids.
   `Surfaces::highest_scanned` is the scan that was: the plain answer the tests hold the
   column to, and the answer itself where the grid hands every surface for any point.
4. **Wet platforms read by height alone.** `StillPoints::wet_all` works out each point's
   height (`Transform3D::height_of`: the y of `transform * point`, the same sum) and no x or
   z, and its cell's floor only for a point under that cell's level. `flooded_share` reads
   her platforms' areas and their sum off the layout once, summed in the order they were.

## Consequences

- The quick soak's digests are the same (20 held), and so are the Titanic's at seeds 1 and 2
  at 8 and at 64 seats. Every sim and bots test passes with its goldens untouched.
- Titanic, seeds 1 and 2, the soak's tick p50 / p99 / max in ms by what the thread ran, and
  each seed's slowest tick. The binary before and the one after played in turn, never side by
  side; other work ran on the machine throughout.

  | Seats | | seed 1 | its slowest tick | seed 2 | its slowest tick |
  |---|---|---|---|---|---|
  | 8 | before | 1.10 / 8.06 / 38.2 | 38.2 (32109, a swimmer) | 1.18 / 4.24 / 12.8 | 12.8 (25178) |
  | 8 | after | 0.84 / 6.76 / 10.9 | 10.9 (32109) | 1.00 / 2.98 / 9.9 | 9.9 (24549) |
  | 8 | before, again | 1.13 / 9.34 / 42.4 | 42.4 (32109) | 1.17 / 3.72 / 11.9 | 11.9 (25178) |
  | 8 | after, again | 0.84 / 6.16 / 10.3 | 10.3 (32109) | 0.97 / 2.92 / 7.6 | 7.6 (24549) |
  | 64 | before | 15.86 / 34.19 / 112.6 | 112.6 (29101) | 14.44 / 37.08 / 119.5 | 119.5 (10647) |
  | 64 | after | 12.50 / 30.06 / 80.9 | 80.9 (29101) | 12.08 / 30.09 / 54.6 | 54.6 (10647) |

  At 8 seats a match was played alone, seed 1 then seed 2; at 64 the two seeds side by side.
  The slowest ticks at 64 seats are a crowd's copies of a new frame (ADR 0084), which
  nothing here touches: what they ran moved with the machine, not with this.
- Timed part by part once she is on end (seed 1, ticks 28000–32000, both with the scopes'
  own cost, the runs not in turn, the one at 64 seats before item 4 was in): a think from
  4.71 ms to 0.49 ms at 8 seats and from 4.79 ms to 0.94 ms at 64; a swimmer's search from
  4.1 ms (14.4 at its worst) to 2.4 ms (7.7); every bot's every decision of those ticks,
  summed, from 77.1 s to 41.2 s at 64 seats.
- `tests/on_end.rs` holds each part to the plain answer over every ship of the fleet along a
  sinking of hers, in each frame she turns onto: a zone under a pose kept to `lowest_all`, to
  the bit; the flooded share to her platforms summed one by one; a refuge chosen to one that
  marks down every zone reached (and on a liner fewer than a zone in twenty is marked down);
  the floor under a point to `highest_scanned`, whole, wrecked and in every frame, each
  column read once.
- A bot no longer holds two lists of every zone's height. A Titanic match's most memory
  (seed 1, seed 2), in MB: at 8 seats from 888 and 525 to 761 and 487, at 64 seats from
  2,118 and 1,083 to 1,269 and 925.

Not done, timed on the code as it now is (Titanic, seed 1):

- **Her crates read by every bot every tick.** Each bot has floors of its own (ADR 0005:
  they think side by side), so `BotFloors::facts_of` makes a snapshot's 594 crates once per
  bot: 0.01 ms while they rest, 0.12–0.14 ms once they slide (tick 20000 on). At 64 seats
  that is 28.6 s of the 4,000 ticks before she goes on end, 7 ms a tick. A snapshot's facts
  are the same for every bot and could be made once for all of them; that is state shared
  between the bots' threads.
- **The seats framed by every bot every tick on end.** `BotView::snapshot` takes 0.11 ms per
  bot per tick at 64 seats, 7 ms a tick, 0.06 ms of it `Faces::framed_snapshot` copying every
  seat's entry, for the seats that are out too (three in four by then).
- **A think on end** still reads every platform's and every zone's height under each new
  pose: 0.5 ms a think at 8 seats, `wet_all` 0.2 ms and the search's flooded zones 0.3 ms.
- **A swimmer's search** is 2.4–3.0 ms on end at 8 seats (10 ms at its worst):
  `nearest_climb` gathers every surface of her at each call (0.15–0.2 ms).
- **A crowd's copies of a new frame** on one tick (ADR 0084), her slowest tick at 64 seats.
