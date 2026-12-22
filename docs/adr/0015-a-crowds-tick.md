# 0015 — A crowd's tick: the bots' work cut, never their thinking

Status: accepted (2026-12-06)

Summary: A crowd's tick: the bots' work cut, never their thinking

## Context

On a 128-seat Titanic (ADR 0006) the CPU benchmark gave a tick median of 12.3 ms and a p99 of
27.4 ms, the bots 23.4 ms of that p99. The rule was to bring it down without changing what any
bot decides: every golden and every match digest the same, on any thread count.

A per-seat profile (`cargo run --release -p bots --example profile -- titanic 128`, which
times each seat of each tick on the game's pool, with temporary timers inside the bots) found,
over 60 s of match at seed 1701:

| Where | CPU per tick | |
|---|---:|---|
| All 128 seats' frames | 141–170 ms | over 18 threads: 8–9 ms of wall time at best |
| Perceiving (`BotView::perceive`) | 105–119 ms | |
| — sight lines (`Surfaces::line_of_sight`) | 96–109 ms | 1,860 a tick, 51–58 µs each |
| — of which gathering the grid's cells (`SpatialIndex::along_shared`) | 81 ms | 43 µs a line, ~320 items |
| Honouring the snapshot (`BotFloors::honour`) | 12–15 ms | 8 ms of it copying `Facts` (hundreds of crates) three times a reading |
| Thinking (`BotBrain::think`, ~15 seats a tick) | 13–15 ms | |
| Everything else | ~10 ms | the crates, the edges, the shove, the steering |
| The sim (the rest of the tick) | 1.3–2.6 ms median | |

Nothing was an all-pairs scan that could be cut without changing what a bot sees: every bot
looks at every other once a think (`look_every`), as it should, and the 1,860 sight lines a
tick are that. What made them cost was the list each one gathered: a line across her is cut into
stretches two cells long, and each stretch gathered, sorted and de-duplicated its cells'
items, then kept them in a cache of 1,024 blocks that sight lines, rarely asked twice, emptied
again and again.

The p99 was something else: one seat taking 5–20 ms while most took well under a millisecond.
Three causes:

- A bot's first `WalkGraph::floor_height` of a room under a new pose set every one of its
  walk graph's tens of thousands of corner points in the world (`StillPoints`), to read a
  few rooms' corners: 5–9 ms, in a hundred or so thinks a match.
- When the pose's `CellMap` changed (her hit, her flooding), every bot found every point's
  cells under it again (`StillPoints::chain`), 5–8 ms each, all within a few ticks.
- A seat about to think, handed to a worker last, held up the whole tick.

## Decision

Every change below leaves each answer what it was, so the bots decide as before.

1. **A sight line asks the grid's cells straight** (`SpatialIndex::any_along`,
   `Surfaces::line_of_sight`). It visits the same cells and bands as `along_shared` (one
   `reach` works them out for both) and asks each item of each cell, an item over two cells
   twice, stopping at the first that hides the line. Whether a line is hidden is whether any
   item hides it, so the order and the repeats change nothing; nothing is gathered, sorted
   or kept. Other questions still read `along_shared`, whose order they may depend on.
2. **`BotFloors::facts_of` hands its `Facts` out as an `Arc`**, as the C# hands out its one
   object: the snapshot's crates are no longer copied for every reading.
3. **`BotView::perceive` keeps its per-seat books in arrays by seat number** rather than
   hashed maps, reads its own position once, and asks its own eyes' height once a perceiving
   rather than once a look.
4. **`StillPoints` sets a point in the world when it is asked**, not all of them at once,
   until a caller asks for the whole array. One point is set with the same arithmetic as the
   whole array sets it (`transform * point`), so the heights are the same to the bit.
5. **What a `CellMap` makes of a set of points is shared by its copies**
   (`StillPoints::unread`): every bot's walk graph is a copy of one prototype (ADR 0010), and
   the first copy to need a map's cells finds them for all (a `OnceLock` per map, the last 8
   maps kept). They are a function of the points and the map alone, so it does not matter
   which bot finds them. It is asked once per map per bot, never in a hot path.
6. **The heaviest seats are handed out first** (`InputSource::weight`, `bots::JobSpread`): a
   bot about to think weighs 2, one about to look for its way over the floor 1. Seats are
   sorted by weight (stable, so the lower seat first) before the pool claims them. The order
   is only the workers'. Frames are still gathered by seat (ADR 0005).

Not done: thinking less often, seeing less, sharing one bot's sight lines with another
(their `Surfaces` are their own and may differ), or caching across ticks anything that a
pose changes.

## Consequences

- Measured with `cargo run --release -p bots --example benchmarks` (seed 1701, 120 s, pool of
  18 threads, i7-13650HX). Before and after were each run twice, alternately, with no other
  build running; each row is the better of its two runs by p99. (The 27.4 ms p99 this ADR
  started from was measured while other builds loaded the machine; the same code on a quiet
  machine gives 14.1 ms.)

  | Titanic | Tick median | Tick p99 | Tick max | Bots p99 | Sim p99 |
  |---|---:|---:|---:|---:|---:|
  | 8 seats, before | 0.98 ms | 1.88 ms | 6.7 ms | 1.62 ms | 0.38 ms |
  | 8 seats, after | 0.74 ms | **1.17 ms** | 3.6 ms | 0.94 ms | 0.39 ms |
  | 64 seats, before | 3.58 ms | 7.92 ms | 15.1 ms | 7.31 ms | 1.07 ms |
  | 64 seats, after | 2.04 ms | **3.75 ms** | 15.0 ms | 2.98 ms | 1.06 ms |
  | 128 seats, before | 9.68 ms | 14.07 ms | 25.9 ms | 12.56 ms | 2.05 ms |
  | 128 seats, after | 4.61 ms | **6.81 ms** | 22.9 ms | 5.38 ms | 2.05 ms |

  The load and the first tick are unchanged but for the crowd's first tick (85 to 41 ms).

- The digests are the same as before at 8, 64 and 128 seats over 120 s (`profile` prints
  them). `game/bots/tests/crowd_parallel.rs` holds a Titanic of 8 and of 128 seats to one
  digest on pools of 1 and 18 threads; the 128-seat case runs in release only.
- The bots' CPU on a crowded tick is about a third of what it was (about 50 ms summed over
  128 seats, from 140–170). The p99 is now set by the single slowest seat: a floor search
  (`BotFloorWay::find_on`, `BotSwim::find`), 3–17 ms in a few dozen of a match's ticks.
  Those are the next to look at, and must keep their answers.
- `StillPoints` copies now share a lock, taken once per map per copy. That is the only
  shared state ADR 0010's copies have, and it is never in a hot path.
- `cargo run --release -p bots --example profile -- titanic 128` prints the per-seat
  breakdown: wall time, CPU summed over seats, the slowest seat and the fork-join's wait.
