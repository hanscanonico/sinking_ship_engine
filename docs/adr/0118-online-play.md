# 0118 — Online play: the reference's server-authoritative net layer, ported

Status: accepted (2026-12-12; the owner's decisions of a grilling session the same day); amended 2026-12-12

## Context

ADR 0001 item 8 left online play out of the first release and kept the `InputFrame` boundary
clean for it. The Godot game (`../sinking_ship/net/`) and the Unity port
(`../sinking_ship_unity/Packages/com.sinkingship.core/Runtime/Net/`, its tests in
`sim/Core.Tests/`, its headless server in `sim/Server/`) both have a whole online layer: a host
that runs the match and its bots and sends quantized snapshots, clients that predict their own
seat, rooms with four-letter codes and quick games, a hostile-client hardened server. The
Godot server runs on the owner's always-on mini PC behind a Cloudflare Tunnel
(`wss://ship.vantage-ledger.com/ws`, `data/net/server.json`'s `default_server_url`).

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
