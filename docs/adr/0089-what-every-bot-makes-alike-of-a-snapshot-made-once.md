# 0089 — What every bot makes alike of a snapshot is made once: its crates, its seats from a piece, its seats in a frame

Status: accepted (2026-12-11)

Summary: What every bot makes alike of a snapshot is made once for the match (`ai::SeenOnce` in her stock, the first bot to ask making it behind a `OnceLock`, kept by the snapshot's tick as far back as the slowest bot reads): its crates and broken railings, its seats from a piece, its seats in a frame; a Titanic crowd's tick at 64 seats from 12.1–12.3 ms to 9.6–10.9 ms (p50), 19–25 ms to 13–14 ms while her crates slide and 10 ms to 2–3 ms once she is on end, every digest the same

Changes: revises 0087 (its "Not done": her crates and the seats' framing, done)

## Context

ADR 0087 left two costs every bot of a crowd paid every tick, late in the Titanic's sinking
(seed 1, 64 seats, about 7 ms a tick each):

- **Her crates.** Each bot has floors of its own (ADR 0005), and each floors made a
  snapshot's 594 crates for itself (`BotFloors::facts_of`): 0.01 ms a bot while they rest,
  0.12–0.14 ms once they slide (tick 20000 on).
- **The seats in a frame.** Once she stands on end every bot's view copied every seat's entry
  with its points turned into the frame (`Faces::framed_snapshot`), the bots that are out
  too: 0.11 ms a bot a tick with the copies let go of.

A third has the same shape and was found reading for these: once she has parted, each floors
carried every seat into its piece's space (`Pieces::seen_from`), once a bot a tick.

Each is a function of the snapshot alone, or of the snapshot and her pose, a piece or a
frame: every bot that reads that snapshot makes the same lists.

## Decision

1. **A match's bots make these once** (`ai::SeenOnce`, kept in the match's `ShapeStock`
   under `seen-once`, taken by each `BotFloors` when it is made). The first bot to ask for a
   thing makes it; the rest read that one:
   - `facts`: a snapshot's broken railings and crates (`SeenFacts`), by its railing and
     crate lists. `bot_floors::Facts` is now a floors' working out of them (`made`) over the
     match's `SeenFacts`, which it reads as its own (`broken`, `props`).
   - `seen_from`: a snapshot's seats in a piece's space, by the snapshot, the pose and the
     piece.
   - `framed`: a snapshot's seats in a frame, by the snapshot (as seen from the piece) and
     the frame. A view that perceives every seat is shown that snapshot itself. One that
     sees only some takes those seats' entries from it (`BotView::placed` says which of the
     snapshot's seats each perceived one is) and frames what it remembers itself
     (`Faces::framed_seat`): a memory is that bot's alone.
2. **A key is the lists themselves** (`Arc::ptr_eq`), and holds them, so no address comes
   round again while a key is kept. Nothing is keyed on a number compared.
3. **A thing is kept while its snapshot's tick is within the slowest bot's reach** of a
   newer key's (`BotFloors::reads_back`: 12 ticks for an easy bot), not while fewer than so
   many were made since. Counting let a snapshot made again push out one a slower bot had
   yet to read, which was then made again in its turn, for good: a test caught it (two
   makings a snapshot in a lobby of three tiers). A cap on how many are kept bounds a match
   that jumps or a test's snapshots of one tick.
4. **The list of keys is locked only to find a key's place**, never while a thing is made;
   the thing is made behind a `OnceLock` in that place, so a bot waits only for the very
   thing it would otherwise make itself (ADR 0005, item 3: shared data must not queue the
   bots). The sim still starts no thread.

Why the shape: an `Arc` made before the seats are spread would have the runner, which knows
nothing of bots, make what only bots read, and for the snapshot of this tick, where each bot
reads one 4, 7 or 12 ticks old, in the piece and frame it stood in then. Filled by the first
asker, only what is read is made, and nothing outside `ai` changes.

Why nothing a match computes changes: each thing is made by the function that made it per
bot, from the same lists, and is only read. Whichever bot makes it, on whichever thread, it
is the same; a thing let go of too soon is made again, the same. A floors still counts its
workings out as it did, so it stands its `Surfaces` again exactly when it did.

The stock is a config's, so matches made of one config share it. A key is a match's own
lists, so none is handed another's; what an earlier match left is let go of at a later one's
first key, its ticks far from it. Two played at once would only make things more often.

Not done: **a bot that is out still perceives every tick**. Skipping that is the same match
only if a seat that is out never comes back to its view, and that was not proven here (a
view shown an earlier moment again is the case to rule out), so it perceives as it did. With
the framing shared, a whole tick on end at 64 seats is 2–3 ms.

## Consequences

- The quick soak's digests are the same (20 held), and so are the Titanic's at seeds 1 and 2
  at 8 and at 64 seats. Every sim and bots test passes with its goldens untouched, those
  that play a match in turn and on pools of 1, 3 and 8 threads among them
  (`bots/tests/parallel.rs`, `crowd_parallel.rs`).
- `tests/seen_once.rs`: a lobby of eight bots of three tiers on the weak hull, which parts
  and turns: every tick each bot is shown, to the bit, what it perceived framed seat by seat
  as before, and far fewer framings are made than shown. Three floors asked every tick for
  the crates of the snapshots 4, 7 and 12 ticks old are handed the one list, the crates one
  bot alone makes, made once a snapshot. Twelve threads asking at once find each thing made
  once. A thing let go of is made again the same.
- Titanic, seeds 1 and 2, the soak's tick p50 / p99 / max in ms by what the thread ran, and
  each seed's slowest tick. The binary before (ADR 0087's) and the one after played in turn,
  never side by side, a binary's two seeds side by side; other work ran on the machine
  throughout, and it shows in the p99 and the max (59.71 is one run's, not the code's).

  | Seats | | seed 1 | its slowest tick | seed 2 | its slowest tick |
  |---|---|---|---|---|---|
  | 8 | before | 0.87 / 6.82 / 13.3 | 13.3 (32547) | 1.04 / 3.52 / 8.7 | 8.7 (24549) |
  | 8 | after | 0.78 / 6.23 / 12.4 | 12.4 (26728) | 0.96 / 3.41 / 8.0 | 8.0 (24549) |
  | 8 | before, again | 0.90 / 6.96 / 15.1 | 15.1 (26012) | 1.07 / 3.51 / 7.6 | 7.6 (24549) |
  | 8 | after, again | 0.77 / 5.44 / 10.6 | 10.6 (32109) | 0.93 / 2.68 / 8.4 | 8.4 (24549) |
  | 8 | before, a third time | 0.87 / 6.68 / 12.5 | 12.5 (26090) | 1.04 / 3.58 / 8.2 | 8.2 (25490) |
  | 8 | after, a third time | 0.75 / 6.06 / 12.1 | 12.1 (25238) | 0.90 / 2.90 / 10.2 | 10.2 (25178) |
  | 64 | before | 12.12 / 26.84 / 51.3 | 51.3 (22962) | 12.19 / 32.15 / 52.2 | 52.2 (11287) |
  | 64 | after | 9.90 / 16.22 / 46.1 | 46.1 (22962) | 9.64 / 15.90 / 35.5 | 35.5 (10647) |
  | 64 | before, again | 12.25 / 59.71 / 84.0 | 84.0 (25355) | 12.09 / 23.18 / 40.5 | 40.5 (10647) |
  | 64 | after, again | 10.48 / 20.85 / 45.8 | 45.8 (22962) | 10.91 / 19.53 / 39.5 | 39.5 (10647) |

  The last pair at each count is the code as committed; the earlier ones the same code with
  the soak printing each 2,000 ticks' mean (not kept), which is where the next table is from.
- The mean tick in ms over each 2,000 ticks of seed 1, where the two costs were (her crates
  slide from tick 20000, she is on end from about 28500), one run each at 64 seats and the
  two at 8:

  | Ticks to | 64 seats, before | after | 8 seats, before | after |
  |---|---|---|---|---|
  | 20000 | 12.16 | 10.57 | 1.08, 1.14 | 1.01, 0.96 |
  | 22000 | 12.91 | 10.31 | | |
  | 24000 | 19.18 | 12.80 | 3.16, 3.02 | 2.46, 2.35 |
  | 26000 | 24.89 | 13.72 | | |
  | 28000 | 18.23 | 9.81 | 4.74, 4.67 | 3.80, 3.73 |
  | 30000 | 11.52 | 6.23 | | |
  | 32000 | 10.25 | 2.67 | 0.58, 0.56 | 0.54, 0.51 |
  | the end | 10.13 | 1.88 | 0.57, 0.53 | 0.49, 0.47 |

  Seed 2 at 64 seats ends the same way: its last 1,352 ticks from 8.71 to 3.89. The wall
  clock of a 64-seat match: seed 1 from 497 s and 560 s to 337 s and 374 s, seed 2 from 355 s
  and 341 s to 258 s and 297 s.
- At 64 seats the first 6,000 ticks, her crates at rest and no frame turned, went from
  11.4–12.8 ms to 8.2–9.9 ms in that run: more than the 0.6 ms a tick her crates at rest
  were timed at (ADR 0087). It was not looked into; the p50 of both pairs agrees with it.
- The most memory of a match is the same or a little less (seed 1 at 64 seats 1,269 MB to
  1,241 MB): the lists kept span the slowest bot's reach, and each bot no longer has its own.
- On a pool (`bots --example bench -- titanic N 1000 1`: the first 30,000 ticks, the seats
  asked in turn and then on 20 threads, by the wall clock, base then final) the bots do not
  queue for what is shared. At 64 seats their share of a tick, median / p99 in ms: on the
  pool 1.35 / 4.19 before and 1.33 / 3.29 after, in turn 10.34 / 22.20 and 8.63 / 15.70. At
  8 seats: on the pool 0.65 / 1.37 and 0.65 / 1.48, in turn 0.71 / 2.41 and 0.75 / 2.07,
  within that clock's noise (the sim's share, which nothing here touches, moved as much).
  In turn and on the pool agree on the digest in each run, and before agrees with after.
