# 0118 — Online play: the reference's server-authoritative net layer, ported

Status: accepted (2026-12-12; the owner's decisions of a grilling session the same day); amended twice 2026-12-12; revised by 0120 (item 9: an online match is not recorded yet); revised by 0129 (the container's memory, the proxy's limit per address); revised by 0130 (snapshots told against one the client holds); revised by 0131 (the server warms her shapes, its bots made side by side); revised by 0604 (item 8: there is a browser build)

Summary: Online play: the reference's server-authoritative net layer ported (`game/net`, `game/server`, `shoal_net`'s Transport): private rooms by code and quick games filled with bots, 2–8 players, a dropped seat to a bot, prediction of the own seat, same build and data required, served from the mini PC over WebSocket

Changes: revises 0001 item 8 (online play comes)

## Context

ADR 0001 item 8 left online play out of the first release and kept the `InputFrame` boundary
clean for it. The Godot game (`../sinking_ship/net/`) and the Unity port
(`../sinking_ship_unity/Packages/com.sinkingship.core/Runtime/Net/`, its tests in
`sim/Core.Tests/`, its headless server in `sim/Server/`) both have a whole online layer: a host
that runs the match and its bots and sends quantized snapshots, clients that predict their own
seat, rooms with four-letter codes and quick games, a hostile-client hardened server. The
Godot server runs on the owner's always-on mini PC behind a Cloudflare Tunnel
(`wss://ship.vantage-ledger.com/ws`); ours runs beside it behind a tunnel of its own
(`wss://shoal.vantage-ledger.com/ws`, `data/net/server.json`'s `default_server_url`).

## Decision

What is played:

1. Online over the internet; LAN works the same way. No same-machine multiplayer.
2. Friends meet in a private room by its four-letter code; strangers ask for a quick game,
   whose room waits `quick_wait` for players and then fills its empty seats with bots. No room
   browser.
3. 2 to 8 players, bots in the other seats, up to each ship's `max_seats`. Normal matches only
   (no crowd online); scenarios only in a private room, whose host picks every setting. A quick
   game plays the server's ship rotation by the standard rules.
4. A player's display name only: no accounts, no chat.
5. A player who leaves or drops hands the seat to a bot that has watched every snapshot (no
   rejoin). Designed for round trips up to 120 ms.
6. Online, Esc opens an overlay and does not pause; there is no speed control.
7. Both ends must run the same build on the same data: the match's hash (the data hash, the
   net rules and the sim build) opens every packet, and another is refused at HELLO.
8. Windows and Linux players meet in one match. No browser build.
9. A match played online is recorded as a replay like any other.

How:

10. **Server-authoritative**, as the reference: the server runs the sim and the bots
    (`MatchRunner`, unchanged) and sends each client snapshots; a client predicts its own seat
    by re-running the sim from the newest snapshot over its own frames and is corrected
    (`MatchClient`), and draws every other seat a little behind, interpolated. The server's
    digest is the match's; clients need not agree bit for bit across Windows and Linux.
11. **The reference's net layer is ported, translated as the sim was** (`docs/porting.md`):
    the Unity port's `Runtime/Net` file for file, with its tests, into `game/net`; its
    `sim/Server` into `game/server`, a headless binary. Where we part from it, the part is said
    in the module and listed below.
12. **The transport is behind a trait** (`shoal_net::Transport`, the C# `Transport`): an
    in-process loopback with lies about latency and loss for tests and the soak, and WebSocket
    for play (through the Cloudflare Tunnel, which carries no UDP). Another transport (UDP,
    Steam) is another implementation.
13. **Crates**: `shoal/shoal_net` (the trait, and the WebSocket transport on threads of its
    own, no async runtime), `game/net` (codec, host, client, rooms, server rules), `game/server`
    (the headless server, run in Docker beside the Godot one on the mini PC, on its own
    subdomain; the Godot server retires once this game ships on itch.io).
14. Testing: the reference's tests ported; a match served to several clients over the lying
    loopback in CI, its digest held to the same match replayed from the server's input log.
15. Deployment is by hand (a `deploy/` stack, over Tailscale SSH), never from CI.

## Parts from the reference

- `MatchRunner` owns its sources boxed, while C# shares a client's `SeatBuffer` with its host
  and a `ClientSeat` with its room: each is held as an `Arc<Mutex<…>>`, the runner handed a
  `SharedSource` over it (`game/net/src/shared_source.rs`). `PlayedMatch` is a trait reaching
  its client rather than an abstract class with a field; `WireCodec` is `Clone`, where C# hands
  one codec to both ends of a `LoopbackMatch`.
- The prediction's tests play on a calm sea held for an hour, as the sim's tests do (ADR 0056:
  a sinking over ends the match). The headline test (item 14) is
  `game/net/tests/served_match.rs`: a barque of 5 seats, 3 of them clients, played to its end.
- The WebSocket transport is `tungstenite` over `rustls` rather than the Unity port's
  hand-written socket: the client needs TLS to reach the tunnel. Its handshake is still written
  by hand, as the reference's (byte by byte, so nothing after the head is taken from the frames).
- The client's TLS uses `rustls-graviola`'s pure-Rust crypto and the system's roots
  (`rustls-native-certs`): ring and aws-lc-rs need a C compiler, which the Windows toolchain
  (`gnullvm`) here does not have; `webpki-roots` is a licence `deny.toml` refuses.
- The rooms' events are queues the caller drains (`RoomServer::take_events`: `Logged`,
  `MatchFinished`; `RoomClient::take_events`: `Welcomed`, `Refused`, `RosterChanged`, `Began`,
  `Closed`), in the order C# raises them. A server and a client share their wire as an
  `Arc<Mutex<dyn Transport + Send>>`, the caller keeping its own clone to poll a socket.
- `RoomServer` keeps what it is besides its rooms in a `Hall`, so a room and the rest are two
  borrows; a connection names its room by code. Each room's match speaks a clone of the room
  codec's `WireCodec` (C# shares one): its state is a cache, the bytes the same.
- `SecureDraws` is in `game/net` (the C# socket package's), its bytes a closure a test replaces
  for C#'s virtual `Bytes`; the socket's limits from a server's rules (C#'s `Listen(rules)`) are
  `ServerRules::limits`. The rooms' fixture has one server end doing what both C# test
  subclasses do (a stalled backlog, a spoilt digest: BEGIN's, here).
- A client drops a snapshot holding a number for one of the sim's enums that names none
  (`match_client::readable`): C# casts it and plays on, where the sim's `from_dict` panics.
- `game/server` is `sim/Server`: `--key VALUE` is read beside `--key=value`; the log's time of
  day is UTC (std has no time zone; a container's is UTC); Ctrl+C and SIGTERM stop it (`ctrlc`).

## Consequences

- One code path for everything that plays a match: the server steps `MatchRunner` as the game
  does, with a seat's source a buffer filled from the wire.
- The sim's snapshot fields become a wire format: a field added to a record's table travels;
  one a `to_dict` gains without its table is caught by the codec's round-trip test.
- A change to the sim, the bots or the net rules that plays the same data differently bumps
  the codec's `SIM_BUILD`, so two builds that would not agree refuse each other.

## Amendment (2026-12-12): each player bakes her sinking; the server off the beat

The reference's server bakes the match's sinking and streams its timeline (TIMELINE, a page at a
time, `timeline_lead` ahead of the tick); its client never bakes. Measured on the shipped rules,
that stream cannot be whole by the countdown's end (90 ticks) on every ship: the titanic's
timeline is 2.75 MB (337 beats at 8192 bytes a beat), the small titanic's 2.09 MB, and their
pages (up to 298 KB, the freighter's 78 KB) are past the socket's limits (65,535 bytes in,
131,072 out). The sim also holds a received timeline whole, so a client's sinking stopped
where its pages stopped. So:

1. A client bakes the match's sinking itself, as the offline game does, and plays only once
   its timeline's digest is the one BEGIN carries; another is TIMELINE, the connection let go.
   The sim's bake is its own deterministic code (the soak's digests of physical sinkings hold
   on Windows and Linux alike). No timeline travels: TIMELINE's kind number stays reserved,
   `timeline_lead` and `timeline_bytes_per_beat` are gone (skipped in the reference's data).
   `RoomClient` runs `bake_per_poll` steps a `poll` (all of them by default; a scene spreads
   them, its progress in `baking`).
2. The server bakes off the beat, on a thread per room (`room::Baking`), so no room's beat waits
   on another's bake (a titanic's takes seconds): the room is `Starting`, its roster as it
   waits, and sends BEGIN once baked. At most `max_bakes` (2) at once, those of rooms closed
   mid-bake included; past it, or with no thread to be had, START is BUSY. A bake that panics
   closes its room alone. `bake_on_the_beat` waits for each, for tests and tools.
3. A match steps once every player in it has sent a frame, or load_timeout after BEGIN, so a
   player baking slowly plays from the countdown's first tick; one still loading then is let
   go (its seat a bot's), so no client holds every match it is in for load_timeout.

## Amendment (2026-12-12): the host's choices, the whole data at HELLO, the server deployed

Item 3 says a private room's host picks every setting, and items 13 and 15 that the server is
served from the mini PC; the port had neither. So (protocol 14):

1. A private room's host sends CHOICES: the online part of the offline game's `MatchChoices`
   (`RoomChoices`: ship, scenario, seats, bot tier, pace, bonuses) and the time of day. The
   server checks them as hostile input (`RoomOffer`: names matched against the fleet, scenarios
   and tiers it read at its start, one plain-name check, `MatchChoices::is_plain`, for them and
   its rules; seats within her range and no fewer than the room's players; no crowd) and
   refuses bad ones with the new refusal CHOICES. ROSTER shows a room's choices; a JOIN, or a
   watcher's WATCH to play, past its seats is ROOM_FULL. BEGIN carries them with the match's
   hash: each client makes the match as the offline menu does (`MatchChoices::config`) and
   hangs up with DATA on another hash. The seed stays the server's, drawn from its `Draws`:
   no host chooses it. The time of day is drawing alone (no digest knows it): every member
   draws the host's; a quick game, and a room until its host chooses, the server's
   `time_of_day`, as its `fast` and `bonuses`.
2. A quick game plays `quick_ships` (`data/net/server.json`) in turn, round robin across the
   server, so no seed's draw is spent on it; each must take `players_per_room` seats
   (`RoomServer::problems`). The reference's rules, which have none, play its one ship.
3. HELLO's hash covers every file under `data/` but `locale/` and `net/server.json`, by path and bytes in path order
   (carriage returns aside), with `SIM_BUILD`, the protocol, and the match hash of the rules'
   own match at each pace, as read. It held the last alone, so a client of another ship's or
   scenario's data passed HELLO and failed at BEGIN; BEGIN's match hash stays, a second check.
   A data folder that does not read is an error (`RoomServer::data_hash`, `new`), never a hash.
   So any change to `data/` is a release of the game, but the server's own rules
   (`net/server.json`, left out of the hash: what of them a match reads travels in BEGIN).
4. A room whose step panics is closed, its members told ROOM_CLOSED, and the server's other
   matches play on (`catch_unwind` about each room's step).
5. The WebSocket server holds at most `Limits::max_connections` sockets, those still shaking
   hands among them (C# spawns for every one): one more is closed as it is accepted, no thread
   started. A server's rules give it twice `max_connections`, as many again as it tells
   SERVER_FULL before letting them go.
6. `deploy/` builds the server alone in Docker, the Rust `rust-toolchain.toml` names installed
   by rustup, and runs it locked down as the Godot stack is (read-only roots, no capabilities,
   capped memory, CPUs and processes), behind the same nginx proxy (its web build left out) and
   a `cloudflared` of its own (the tunnel `shoal`, its token in the gitignored `deploy/.env`,
   its image pinned by digest). The proxy keys each client on `CF-Connecting-IP`, trusted from
   `cloudflared`'s fixed address alone: the per-address limit the server cannot hold, seeing
   one address. Its subdomain is `shoal.vantage-ledger.com`.
