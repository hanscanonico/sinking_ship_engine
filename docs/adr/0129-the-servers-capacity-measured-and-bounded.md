# 0129 — The server's capacity, measured and bounded

Status: accepted (2026-12-13)

Summary: The server's capacity measured on the mini PC with `crowd` (bots, not players, cost the server; 16 bot-heavy rooms take half the beat; a titanic room 6.4 ms and 120 MB): mimalloc on Linux (glibc kept closed rooms' memory and swapped), the container at 1.5 GB, `heavy_ships`/`max_heavy_rooms` (titanic, 2) refusing a START BUSY, the proxy at 8 connections an address

Changes: revises 0118 (the container's memory, the per-address limit)

## Context

ADR 0118 put the server on the owner's mini PC (an i5-12600H, in a container of 2 CPUs and
512 MB) and capped it at 64 connections, 16 rooms and 8 players a room. Nothing had measured
what that machine holds. `game/server/examples/crowd.rs` (PR #136) connects headless players
that make rooms, choose ships and play through the client's prediction. It was run against a
local server, the live one through Cloudflare (4 players, the proxy's limit per address), and a
copy of the live image on the mini PC capped as the live one is.

Measured on the mini PC, the time a room's tick takes on the server's one thread, out of 33 ms:

| Room | Tick | Memory | Bytes a player |
|---|---|---|---|
| steamer, 4 players + 4 bots | 2.0 ms | ~25 MB | 27 kB/s |
| freighter, 16 rooms of 1 player + 11 bots | 14.8 ms for all 16 | ~25 MB each | 41 kB/s |
| titanic, 4 players + 12 bots | 6.4 ms (p95 9.8) | ~120 MB | 431 kB/s |

Bots cost the server, players do not: a seat a client plays is a buffer. So the CPU's worst
case is every room bot-heavy, and 16 of them fit with half the beat to spare. Past the beat the
server does not fail: every match runs slow (locally, 48 rooms at 36 ms a tick played at 24 Hz).

What failed:

1. **Memory.** glibc's allocator, with a thread a socket, kept the memory of rooms long closed:
   16 freighter rooms filled the 512 MB, and a second round of them swapped 250 MB more, the
   matches slowed to 24 Hz by the swapping (Windows' heap gave it all back: 13 MB after four
   rounds, so nothing leaks). `MALLOC_ARENA_MAX=2` stopped the swapping but still grew 70 MB a
   round.
2. **The titanic.** A room of hers costs three of another's ticks and five of its memory; five
   at once would pass the 512 MB, and a container killed for its memory ends every match.
3. **One address held to 4 connections** at the proxy: a household or a LAN party of 5 could
   not play together; the fifth is dropped with no word why.

## Decision

1. The server's allocator is **mimalloc on Linux** (`game/server`'s `#[global_allocator]`,
   Linux alone, as the Windows toolchain has no C compiler; MIT). Measured on the mini PC, it
   gives the memory back: three rounds of 16 rooms each began again at ~70 MB. It holds more at
   a peak than glibc did, up to ~40 MB a room (16 freighters, 640 MB) and ~200 MB a titanic's.
   The container's memory is **1.5 GB**: 14 such rooms and 2 titanics are ~960 MB.
2. **`heavy_ships` and `max_heavy_rooms`** in `data/net/server.json` (`["titanic"]`, 2): a
   START of a heavy ship's match while that many heavy rooms bake or play is BUSY, the refusal a
   client already shows for a server busy building. No quick ship may be heavy, as a quick game
   starts with no START to refuse (`ServerRules::problems`).
3. The proxy holds an address to **8 game connections** (a room's worth, `players_per_room`),
   8 opened at a go, then one every 10 s.

## Consequences

- A full server of small ships, the 64 connections, fits the mini PC's CPU and memory.
- The titanic stays the outlier on the wire: her 594 props travel whole every tick (14 KB a
  snapshot, 3.4 Mbit/s a player, 28 Mbit/s up for a room of 8). Sending only what changed since
  the snapshot a client has is the next change, and a protocol change.
- The round trip through the tunnel was 68 to 158 ms at the median, up to 410 ms, over ADR
  0118's 120 ms: a server rented near the players, reached without the tunnel, is the way out
  should that matter; the stack moves as it is.
- A connection that stalls a few seconds then delivers its queued inputs at once passes
  `packets_per_second` (120) and is turned away (FLOOD): seen once, behind a choked tunnel. Not
  changed here.
- `crowd` is how a change to the server's load is measured again.
