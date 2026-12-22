# 0080 — The soak's ticks timed by what their thread ran; a swimmer asks the way out before the wall

Status: accepted (2026-12-10)

Summary: The soak's ticks timed by what their thread ran (`Ran` in `soak.rs`: the thread's cycles on Windows, the wall elsewhere); a swimmer's edge asked whether it is a way out before the wall across the swim to it (`Surfaces::first_way_out`)

Changes: revises 0020 (tick times: what the thread ran, not the wall)

## Context

The quick soak (ADR 0020) reported, on every ship, a tick p50 of 0.3 ms, a p99 of 1–2 ms and a
max of 21–34 ms. Its slowest ticks all had one shape: one bot's frame taking 20 ms or more, with
no event that tick. It read as a bot thinking for a whole tick's budget (33 ms) now and then.

Two things were mixed in that list. Each tick of each quick match was logged with its wall time
and the cycles its thread ran (`QueryThreadCycleTime`), three runs over:

1. **Most were not the match's.** The ticks named changed from run to run, in matches that
   play the same every time. A run has 259,107 ticks. Of them 1,009 to 2,190 took over 5 ms by
   the wall, and four in five of those ran under 1 ms (0.6 ms at the median): their thread had
   lost its core. So had 179 to 835 of the 207 to 956 over 20 ms. The soak plays as many
   matches as the machine has threads, beside whatever else it builds. The sim's own part of a
   tick (0.1 ms) showed the same 25–30 ms, in 3 of a report's 10 slowest.
2. **A few were a swimmer's.** `barque seed=2 tick=7304` ran 27.5 ms or more in every run, and
   ticks 7769, 7799 and 7829, a think apart, 20.0, 12.6 and 10.0 ms. A bot in the sea with no
   way out in reach (`BotSwim::find`) asks `Surfaces::nearest_climb` from where it floats and
   from 24 points round it, the second time within a whole cold meter's swim: all of a small
   ship. Over her sunken decks that is 6,702 edges at that tick. Each was first asked for a
   wall across the swim to it (`blocked_hinted`: a list gathered along the line, 1.4–2.3 µs),
   then whether it is a way out (`climb_out`, 0.4–0.6 µs). No wall stood before any, and none
   was a way out. No other tick of the quick set ran over 13 ms.

## Decision

1. **A swimmer's edge is asked whether it is a way out first, and for the wall only if it is**
   (`Surfaces::first_way_out`, which `nearest_climb` ends on). The answer is the first edge,
   nearest first, that is a way out with no wall before it: both must hold, and neither
   question changes anything, so the order they are asked in finds the same edge. The wall's
   hint (the blocker last found across) is still tried first whenever a wall is looked for.
2. **The soak times a tick by what its thread ran** (`Ran`, in `soak.rs`): the thread's cycle
   count where the system keeps one (Windows; on Linux its CPU time), turned into milliseconds by a rate found once
   at the start (the most of eight 2 ms spins); elsewhere the wall, as before. The table's
   p50 / p99 / max, a tick's parts and its slowest seat are all on that clock. A slow tick
   also gives its wall time, and the report says which clock it read.

Not done:

- (Done since: on Linux the thread's own time is `clock_gettime(CLOCK_THREAD_CPUTIME_ID)`,
  its nanoseconds standing for cycles; built and run by CI's soak there, not here.)
- Asking the wall straight from the grid's cells, as a sight line is (ADR 0015's `any_along`).
  Tried before the order was changed, it cut the search's time by 30%. A wall is now rarely
  looked for, and `Surfaces::blocked` is the rules' too.
- The floor search (below).

## Consequences

- The bots answer as before: the quick soak's digests are the same, and every sim and bots
  test passes with its goldens untouched. `surfaces.rs` holds `first_way_out` to its order: no
  wall is looked for before an edge that is no way out.
- The quick soak, 20 matches at once on 20 threads, tick p50 / p99 / max in ms, two runs each.
  "By the wall" is the report as it was; the other two are on the thread's clock.

  | Ship | by the wall, before | thread, before | thread, after |
  |---|---|---|---|
  | barque | 0.34 / 3.17 / 26.3, 0.34 / 2.63 / 33.1 | 0.35 / 1.83 / 27.9, 0.43 / 2.20 / 28.2 | 0.35 / 1.49 / 4.6, 0.34 / 1.44 / 4.7 |
  | ferry | 0.34 / 1.00 / 20.0, 0.28 / 0.94 / 30.7 | 0.38 / 0.83 / 7.5, 0.38 / 0.83 / 9.7 | 0.30 / 0.59 / 7.6, 0.34 / 0.64 / 7.5 |
  | steamer | 0.52 / 2.93 / 27.0, 0.43 / 2.58 / 34.3 | 0.56 / 2.79 / 8.5, 0.52 / 2.89 / 7.2 | 0.43 / 2.26 / 6.2, 0.53 / 2.39 / 6.9 |
  | trawler | 0.45 / 1.65 / 26.6, 0.40 / 1.26 / 32.7 | 0.47 / 1.17 / 7.1, 0.52 / 1.13 / 4.2 | 0.41 / 0.81 / 3.7, 0.42 / 0.81 / 3.9 |
  | tug | 0.25 / 0.94 / 30.3, 0.23 / 0.81 / 30.7 | 0.25 / 0.61 / 5.5, 0.30 / 0.67 / 7.4 | 0.23 / 0.49 / 5.7, 0.22 / 0.46 / 5.7 |

- The work, counted over the quick set's 20 matches: the walls a swimmer's search looks for
  went from 1,579,792 to 15,620, the edges asked for a way out from 635,994 to 1,579,792 (each
  edge once, as each was asked for its wall before). At `barque seed=2 tick=7304`: 6,702 walls
  to none, the same 6,702 edges asked for a way out.
- That match played alone, three runs each: tick 7304 ran 12.2, 12.5 and 21.1 ms before, and
  2.7 ms after (in two of the runs after it was no longer among the match's three slowest).
  A match beside 19 others runs about twice as slow as alone (shared cores, the slower
  cores), and the thread's clock takes out the waits, not that. The soak's times are for
  finding spikes; `examples/benchmarks.rs` is for the game's.
- A crowd is as it was, within what one run differs from the next. 64 seats in turn, tick
  p50 / p99 / max in ms on the thread's clock, the digests the same before and after:
  - barque, three runs each, in turn: before 1.70 / 7.81 / 10.7, 2.34 / 7.44 / 9.0,
    1.60 / 7.15 / 8.9; after 1.60 / 7.07 / 9.7, 1.80 / 12.81 / 15.3, 1.58 / 6.47 / 7.8. Her
    slowest ticks are her first 500, every seat brawling, none in the sea.
  - ferry, one run each beside the barque's: before 2.61 / 11.58 / 15.7, after
    1.94 / 11.27 / 15.8.
  - The steamer has no room for 64 (the soak skips her).
- What is left over 4 ms in the quick soak is a search that is simply long:
  - `BotFloorWay::find_on`, up to 7.6 ms (4 ms alone): `ferry seed=1 tick=720`,
    `ferry seed=2 tick=1112`, `tug seed=3 tick=2106`. A way round by the floor that is not
    found over `CELL`'s squares is looked for again over `FINER`'s, up to 16,384 of them, each
    asked once whether a body stands there. `finds` and `beyond` already keep it from being
    asked again and again. Cutting it means a cheaper square or a search spread over ticks,
    and the second would change what the bots answer. It grows with her: on the small Titanic
    (seed 1, 8 seats, outside the quick set) one ran 14 ms beside one other match and 28 ms
    beside five (tick 360), both searches at their caps (4,096 and 16,384 squares settled,
    24,044 asked). Timed inside, over a third of it was `any_obstacle` and `any_rail`, a tenth
    `Surfaces::under`, the rest the search's own books.
  - The swimmer's search, up to 5 ms (2.7 ms alone): its edges are still each asked for a way
    out (`climb_out`, most of it `landing`).
