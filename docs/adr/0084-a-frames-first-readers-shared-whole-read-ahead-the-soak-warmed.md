# 0084 — A frame's first readers: its lists shared whole, her cells read ahead, the soak warmed as the game is

Status: accepted (2026-12-11); revised by 0087 and 0131 (item 6: the soak warms ahead, the rest at once)

Summary: A frame's first readers: a copy shares its lists whole (`SpatialIndex`, the walk graph), one map of her cells per piece and frame, a chain that looks only where the point is, her cells read ahead and brief frames met by the warmer, the soak warmed as the game is (`--cold`), a stock let go of with its match

Changes: revises 0020 (the soak builds her shapes ahead; its replay stays cold), 0060 (the warmer reads each tick of a stride she changes in; a stock let go of), 0067 (her cells primed in the warmer, faster column lookups: both done)

## Context

The soak reported single ticks of 0.2–0.6 s on the Titanic, "shortly after she parts". Timed
tick by tick and part by part (seeds 1 and 2, the soak as it was, cold: nothing built ahead):

| Seats | p50 / p99 / max, ms | The slowest ticks |
|---|---|---|
| 8 | 1.66 / 11.27 / 279.9 | seed 1: 30164 (279.9), 29101 (275.1), 28546 (206.6); seed 2: 10647 (175–218), 13088 (70), 24552 (63) |
| 64 | 19.07 / 50.22 / 603.6 | seed 1: 28545 (603.6), 29101 (593.9), 30160 (406.5), 30164 (380.1); seed 2: 10647 (399.8), 24549 (180), 13088 (113) |

Only seed 2's tick 10647 is her parting (she parts at 10639; the bots' delayed view shows it
8 ticks later). Seed 1 never parts: she goes on end whole at 28537, and at 29101, 30160 and
30164 a door fails while she stands there. Almost all of it is the bots' frames, and all of
it is one thing: **the first readers of a frame she has just turned onto, or of a piece she
has just parted into**. None of it is repeated: each is built once and kept.

What those ticks did, largest first:

1. **Cold only: the shapes themselves.** The walk graph every bot copies
   (`BotFloors::like_in`: `WalkGraph::new`, 150–290 ms for a piece's decks, most of it
   `WalkPieces::new`), the sim's own `Surfaces::new` of a piece (30 ms each) and of a frame
   (`Faces::frame_built`, 33–84 ms). The game builds all of these off its ticks
   (`ShapeWarmer`, ADRs 0060 and 0067). The soak did not, so it timed what no player's match
   plays.
2. **Each bot's copy, cold or warmed, times the seats.** A copy was meant to share what never
   changes. It did not share it whole:
   - `SpatialIndex::sharing` cloned the grid's `Vec` of lists, one `Arc` a cell: a frame of the
     whole Titanic on end has 55,515 platforms and 55,526 blockers over 100,000 cells and
     more. `Surfaces::shared_like` also asked `SpatialIndex::bounds_of` again, which gathered
     111,000 rectangles into a list to merge them. Together 2.5–7 ms a bot.
   - `WalkGraph::built_like` copied its portals, zones' platforms, ways and its still points'
     points: 1–2 ms a bot.
   - Each bot's `Faces` framed her cells into a map of its own (`Faces::framed`, 2.8 ms). ADR
     0067 made maps alike share their finds, and left each to be built.
3. **Cold or warmed: the cells under a frame's corners.** The first bot to ask how high its
   zones stand above the water in a new frame (`BotRefuge::look`, `WalkGraph::lowest_all`)
   chains every corner's cells (`StillPoints::chain_in`): 222,060 corners and 914,324 cells for
   the Titanic on end, 128–150 ms; 45–50 ms for a piece. `CellMap::cells_under` tried every
   cell of the point's metre along her, whatever its place across her, and each point's cells
   went through a list and a map of their own. ADR 0067 found this and left both.
4. **Warmed: a frame held for less than the warmer's stride.** `ShapeWarmer` read her timeline
   every 15 ticks. At seed 1 a door fails at 30160 and another at 30164; at seed 2 she turns
   at 24541 and a door fails at 24546. The frame between was never met, and was built by its
   first readers: 37 ms in the sim, 80 ms in the bots, then its corners (item 3).

Trying the soak warmed also showed a leak: 326 MB kept after a Titanic match. A kit the warmer
offers (`WalkKit`) holds `Faces` that hold their stock. A kit no bot claims stays in that
stock, and the two keep each other. The game's warmed matches kept it too.

## Decision

1. **A copy shares its lists whole.** `SpatialIndex` keeps its cells' lists behind one `Arc`
   (`Lists`); `sharing` takes that one, and a write copies them first (`Arc::make_mut`), as
   each cell's list already was. `Surfaces` keeps its `bounds`; `bounds_of` merges as it goes.
   `WalkGraph`, `WalkPieces`, `WalkDoors`, `WalkDoorLeaves` and `StillPoints` keep what is
   fixed once built behind `Arc`s, which `built_like`, `over` and `unread` take.
2. **One map of her cells per piece and frame**, kept in the stock under `cells/<piece>/<up>`
   (`Faces::framed_cells`) and framed by the first to ask.
3. **A chain looks only where the point is.** `CellMap` keeps each metre's cells again by the
   metre across her (`squares`, made at the first chain): the same cells in the same order,
   less those that cannot hold the point. `cells_under_into` adds to the caller's list, and
   `chain_in` writes each point's cells straight into the chain.
4. **The warmer reads her cells ahead** for each frame it builds (`WalkGraph::read_ahead`: the
   still points' cells and the corners' chain, in the map of item 2). Every copy shares them.
5. **The warmer reads each tick of a stride she stands otherwise after** (`Kit::walk`): a
   frame held for a few ticks is met as any other.
6. **The soak builds her shapes ahead, as the game does** (`ShapeWarmer::warm` in its load;
   `--cold` leaves them to their first readers). Its replay of each match stays cold, so every
   match it plays is also held, digest for digest, to the same match without warming.
7. **A stock is let go of with what kept it** (`ShapeStock::let_go`, when a match's config or
   a warmer's `Rest` is dropped): no kit left in it keeps it.

Nothing a match computes changes: these are the same lists, cells and graphs, shared, found
sooner or found faster. The new chain was held, point for point, to the old one on the
Titanic's frames at both seeds before the old one was removed.

Not done:

- **What a bot's think costs on the whole Titanic on end**, every time, not once:
  `WalkGraph::lowest_all` 10–20 ms and `flooded_share` 8–10 ms, over 73,134 zones and the
  914,324 points of the chain. It is a crowd's p50 and p99 there (19 and 39 ms at 64 seats).
  It needs the heights kept from pose to pose, or fewer points.
- **A swimmer's search**, 25–39 ms at `titanic seed=1` ticks 32109–32213 (`BotSwim::find`, ADR
  0080's leftover, grown with her).
- **The cold builds themselves** (item 1 of the context). They are what `--cold` still shows.
- `BotFloorWay::find_on` (ADR 0080's leftover), another change's.

## Consequences

- The quick soak's digests are the same (20 held), and so are the Titanic's at seeds 1 and 2,
  warmed and cold. Every sim and bots test passes with its goldens untouched.
- Titanic, 8 seats, seeds 1 and 2, the soak's tick p50 / p99 / max in ms and each seed's
  slowest tick, two matches at once:

  | | p50 / p99 / max | seed 1 | seed 2 |
  |---|---|---|---|
  | before (cold) | 1.66 / 11.27 / 279.9 | 279.9 (30164) | 175.3 (10647) |
  | after, as the soak now plays | 1.56 / 8.50 / 38.6 | 38.6 (32109, a swimmer) | 12.9 (11249) |
  | after, `--cold` | 1.57 / 8.48 / 313.5 | 181.2 (30164) | 313.5 (10647) |

  The cold run played beside the warmed one; its tick 10647 (the graph of a piece's decks,
  built by its first bot) ran 168 ms beside one other match.
- The same at 64 seats (the warmed run played beside a build and the test suites):

  | | p50 / p99 / max | seed 1 | seed 2 |
  |---|---|---|---|
  | before (cold) | 19.07 / 50.22 / 603.6 | 603.6 (28545) | 399.8 (10647) |
  | after, as the soak now plays | 18.68 / 39.01 / 98.0 | 98.0 (29101) | 93.9 (10647) |
  | after, `--cold` | 15.10 / 43.32 / 263.6 | 263.6 (30164) | 198.8 (10647) |

  What is left of those ticks warmed is every bot of the crowd taking its copy of the new
  frame on the one tick, 1.5 ms each (its own of what a pose or a crate changes).
- The parts, timed alone on the Titanic on end (8 copies of a frame): 8 `Surfaces` from
  53.9 ms to 1.3 ms, 8 graphs from 14.4 ms to 0.4 ms; the first chain of her corners from
  128–150 ms to 73–75 ms, a piece's from 45–50 ms to 25 ms. Warmed, no tick pays a chain.
- Memory, Titanic at 8 seats (seed 1, seed 2), in MB: a cold match's most went from 804 and
  506 to 689 and 407. A warmed match holds 677 and 395 once loaded (551 and 389 before: the
  chains read ahead, the brief frames) and 887 and 520 at its most (970 and 593 before). At
  64 seats a cold match's most went from 2,426 and 1,576 to 1,687 and 957; warmed it is 2,059
  and 1,069. The soak's estimate of a liner's match follows (`memory_mb`).
- A warmed Titanic match keeps 0.25 MB once over, as a cold one does (326 MB before).
- The soak's load grows by the warming: 1.3 s on the Titanic (3.7 to 5.1 s at seed 1), nothing
  that shows on the quick set (15 s as before).
- Tests: `spatial_index.rs` holds a copy to its lists' sharing; `shape_stock.rs` holds two
  `Faces` of a piece to one framed map, a warmed frame to its corners' cells found, a warm to
  every frame she stands on at any tick (the small liner at seed 1 holds two for a few
  ticks), and a match let go of to its stock's end.
