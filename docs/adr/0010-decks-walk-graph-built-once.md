# 0010 — Her decks' walk graph is built once; each bot gets a copy

Status: accepted (2026-12-06); revised by 0131 (item 4: `MatchSetup` builds the prototype before the copies)

Summary: Her decks' walk graph is built once; each bot gets a copy

## Context

Every bot has floors of its own (ADR 0005), and those floors start with a walk graph of her
decks. `BotInputSource::floors_of` built that graph again for every bot: about 320 ms each
on a Titanic. On a 128-seat crowd (ADR 0006) that was about 41–43 s of CPU at load.

The bots can't share one graph. A `WalkGraph` holds the bot's own `Surfaces`, which
`BotFloors::honour` changes to the snapshot that bot reads (broken railings, crates, the
pose). It also caches answers per pose: flooded zones, closed portals, the `StillPoints`
read under the pose, and the search it reuses. Sharing it would put a `Shared` borrow on
every bot's thread, and `Shared` panics on a conflict rather than waiting.

Two ways were open:

1. split `WalkGraph` into a built part behind an `Arc` and a per-bot cache part;
2. build it once and give each bot a copy of the built data, with fresh caches.

The built data isn't in one place. `WalkPieces` and `WalkDoors` each hold the bot's
`Surfaces`, the door-leaf lists hold its `DoorLeaves`, and lookups like `zone_on` go
through a `Shared<WalkPieces>`. A split would mean rewriting most of the 1,500-line file
and its helpers to take the `Surfaces` as an argument. A copy changes none of that code.

## Decision

1. **`WalkGraph::built_like(like, surfaces)`** gives the graph `new` would build over
   `surfaces`. It copies `like`'s zones, portals, ways, doorways, door depths, room pieces
   and door-leaf lists, and points them at the new `Surfaces` (`WalkPieces::over`,
   `WalkDoors::over`, `WalkDoorLeaves::over`). Everything that depends on a pose starts
   empty, as `new` leaves it (`StillPoints::unread`, a new `WalkSearch`). This is sound
   because building only reads what a `Surfaces` is built with. `ShipRoom::doors` takes
   `&mut Surfaces` but only reads it. It never reads what a pose or a crate changes. Both
   `Surfaces` are `shared_like` the same stock deck and are never honoured before the build.
2. **The prototype is kept in the match's `ShapeStock`** under `walk-like/0`, as her deck's
   `Surfaces` is kept under `deck/0`. `BotInputSource::decks_like` builds it the first
   time it is asked for. No bot walks or honours it. `decks_graph`, which `floors_of` and
   the `ShapeWarmer` call, now returns a copy of it.
3. **Nothing shared across bots stays in a hot path.** Copies are made only at load. A copy
   doesn't even share the `Arc<WalkWays>`, because a search clones that `Arc` every time it
   starts. While a copy is made it takes read borrows on the prototype's `Shared<WalkPieces>`.
   Readers never conflict with each other, and nothing writes to the prototype.
4. **`bots::with_seats` builds the prototype on its calling thread** before it makes the
   floors side by side. Otherwise every pool thread would find the stock empty and build
   one at the same time (`ShapeStock::take` builds without its lock held).

The ShapeWarmer path still works. The warmer's `decks_graph` builds the prototype and
offers a copy. The first floors made claim that copy, and every later bot copies the
prototype.

## Consequences

`cargo run --release -p bots --example load -- titanic N` with `POOL=16`. The example makes
each bot's floors in turn. Each case was run twice, on a 20-thread machine that was also
building other branches.

| | before | after |
|---|---|---|
| a bot's floors after the first | 312–580 ms | 3.3–5.0 ms |
| the first bot's floors (this one builds the prototype) | 317–400 ms | 314–326 ms |
| all floors, 8 seats | 2.69 s, 2.58 s | 0.34 s, 0.34 s |
| all floors, 128 seats | 42.9 s, 41.3 s | 0.78 s, 0.80 s |
| whole load and 3 ticks, 8 seats | 5.51 s, 5.24 s | 2.98 s, 2.98 s |
| whole load and 3 ticks, 128 seats | 45.7 s, 44.2 s | 3.70 s, 3.66 s |

- A copy costs about 1% of a build. Most of what is left of a load is the config and her
  sinking schedule: about 2.6 s, on any number of seats.
- Ticks are unchanged: the first tick takes 11–15 ms on 8 seats and about 100 ms on 128,
  before and after.
- Every sim and bots test passes unchanged, including the whole-match goldens and
  `tests/parallel.rs`. `game/bots/tests/copied_floors.rs` adds three checks:
  - a copy matches a fresh build on every ship: portals, decks, rooms, and the zone of every
    half-metre point of her floors;
  - a whole steamer match with 8 seats plays to the same digest with built floors and with
    copied ones, in turn and side by side;
  - so do 60 s of a Titanic with 8 seats.
- One extra graph is kept for each config with bots, in its stock, for the config's life.
- A new field on `WalkGraph`, `WalkPieces`, `WalkDoors` or `WalkDoorLeaves` must also be
  added to its copy. The struct literals in the `over` functions won't compile without it,
  but they can't tell a built field from a per-pose cache. The new tests can.
- The graphs of other frames and pieces (`BotFloors::graph` off the decks) are still built
  per bot. The same copy would cut their cost if they show up in a profile.
