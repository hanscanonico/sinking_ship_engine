# 0067 — What her bots wait on as she parts, warmed and shared

Status: accepted (2026-12-09); revised by 0084

Summary: What her bots wait on as she parts, warmed and shared: her pieces' walk-graph prototypes warmed, a cell map's finds shared by maps alike

Changes: revises 0060 (the tick after she parts no longer stalls)

## Context

ADR 0060 warmed her shapes, which fixed the tick she parts at. The tick after it (7704 on the
Titanic, 8 seats, fast) still took 0.19–0.32 s warmed. Nobody knew why.

Timed tick by tick, all of it was in the bots' frames. Every bot reached her new piece's decks
at once: the tick at which their delayed view first shows her parted. Each bot's floors
(`BotFloors::graph`) need a walk graph of that piece:

- One bot claims the warmer's kit (`WalkKit`, ADR 0060).
- Every other bot copies a prototype kept under `walk-like/<piece>/<up>` (ADR 0010's way, which
  `BotFloors::like` applies to pieces and frames). Nothing warmed that prototype. The first bot
  to ask built it (`WalkGraph::new`, 0.14–0.19 s), and the others waited on its `OnceLock`.

A harness that times every tick of a warmed match on each ship found a second cause on the
Titanic, in her last minute (ticks 14391–14420). There, 8 ticks took 45–85 ms, each one a single
bot thinking. `BotRefuge::look` asks the height of every zone's corners above the water. The
walk graph's `StillPoints` chain those corners' cells once per `CellMap` (100,000 points, about
45 ms) and share the result between copies of the graph. They tell maps apart by pointer. But
each bot's `Faces` frames her cells into a new map of its own (`Faces::framed`), so every bot
chained them again.

## Decision

1. **The warmer builds the prototype too.** `BotFloors::like_in` builds and keeps the prototype.
   Both `like` and the warmer's `warm_piece` and `warm_frame` call it. The kit a bot claims is
   now a copy of that prototype (`WalkGraph::built_like`), as in a cold match, where every bot's
   graph is a copy. The warmer's own build of the graph is no longer needed.
2. **Maps alike share their finds.** `CellMap::same` holds when two maps are one map, or were
   made of one structure (`Arc`) for one frame (`to_ship`). A map is built from nothing else
   (`new_to_ship`) and never changes once built. `StillPoints::found_for_map` matches on that
   test instead of the pointer.

Results stay as they were. A prototype is the same graph whoever builds it, and finds depend
only on the points and the map. Unchanged: every sim and bots test, including
`a_warmed_match_plays_as_a_cold_one`, which now also checks that the prototype is warmed. The
quick soak's digests are also unchanged.

## Consequences

Both builds were timed in turn, on a 20-thread machine shared with other builds.

- Titanic, 8 seats, fast, `cargo run --release -p last_one_dry --example parting`:
  - The slowest warmed tick within 2 s of her parting went from 160–198 ms to 7–21 ms (3 runs
    each).
  - Cold stays at 0.15–0.32 s: nothing warms a cold match.
- Her last minute: before, 8 ticks took 45–57 ms. Now 2 ticks do, at 50–69 ms. Those are the
  first bot to read a new frame's map, which still chains its 100,000 corners
  (`StillPoints::chain_in`: about 35 ms in `CellMap::cells_under`, and 15 ms deduplicating
  points that are 98% unique).
  - Not done: priming those finds in the warmer. They are about 10 MB per frame and map, so
    priming would keep them for frames no bot ever reaches.
  - Not done: faster column lookups in `cells_under`.
- The other ships stay under 33 ms per tick in the same harness (8 seats, fast; 6 on the tug):
  small Titanic, steamer, freighter, ferry, barque, trawler and tug.
