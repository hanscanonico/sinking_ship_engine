# 0005 — Bots think side by side; the sim's shared caches never queue

Status: accepted (2026-12-06); revised by 0131 (item 2: `MatchSetup` makes the bots, their floors through `Spread::each_of`)

Summary: Bots think side by side; the sim's shared caches never queue

## Context

The engine is meant for agents working in parallel, and a match's bots are its agents:
each seat's bot reads a delayed view of the match and thinks on its own (D10). The C# sim
asked its seats in turn on one thread. Its architecture already gives each bot a world of
its own (docs/sim-architecture.md: one world per bot), so the seats could be asked side by
side. The first measurement showed the opposite: on a Titanic, 8 bots on 8 threads took 8
times as long per seat as in turn, and a match's first tick took 1.7–2.2 s either way.

The cause was a cache in shared, read-only data. Each point the schedule's `CellMap`
placed in a cell found its hull section through `ShipStructure::section_at`. That took a
lock, compared every section's outline to check nothing had changed, and copied the
section out, millions of times on a bot's first search. Every bot's thread queued on the
one lock.

## Decision

1. **Seats are asked through a `Spread`** (`sim::spread`): `InOrder` by default (the C#
   way, engine-free), `bots::JobSpread` on a `shoal_jobs` pool in the game and its
   benchmarks. Frames are gathered by seat, never by who finished first, so a match plays
   to the same digest on 1 thread or 20 (`game/bots/tests/parallel.rs`). The sim itself
   still starts no thread.
2. **Making the bots is spread too**: `bots::with_seats` makes each bot's floors (its walk
   graph of her decks) side by side, a third of a second each on a liner.
3. **A cache in data shared across bots must not serialise them.** What nothing can change
   is read by reference. A `CellMap` holds her structure behind an `Arc`, so her sections
   always stand (`StandingSections`). A cache that must stay shared, such as
   `SpatialIndex`'s kept blocks, gathers outside its lock and skips the cache when another
   thread holds it. Its answers are the same whoever gathered them, so nothing depends on
   who won.

## Consequences

- A Titanic match's first tick fell from 1.7 s to 39 ms in turn, and to 14 ms on 8
  threads. Every sim test and whole-match golden passes unchanged.
- A new shared cache in the sim needs the same care. The check is
  `cargo run --release -p bots --example load -- titanic 8` with `POOL=8`: a seat's time
  side by side should be close to its time in turn.
