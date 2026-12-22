# 0130 — Snapshots told against one the client holds

Status: accepted (2026-12-13)

Summary: Snapshots told against one the client holds (protocol 15): an INPUT says the newest snapshot tick its client holds, a SNAPSHOT names a base and sends a mask of 8-number chunks and the changed ones alone, each end keeping its last 32 bodies; a titanic's 14.2 KB down to 2.2 KB, a steamer's 889 B to 310

Changes: revises 0118 (the reference's whole snapshots)

## Context

The server sends every client a whole snapshot each tick (ADR 0118, the reference's codec). The
codec's prop cache (#410) saves only the walking: every prop's numbers still travel. Measured
with `crowd` (ADR 0129), a titanic snapshot is 14.2 KB, 10.7 KB of it her 594 props and 2.5 KB
the hits of her 721 railings, nearly all at rest: 431 kB/s a player, 3.4 Mbit/s, and 28 Mbit/s
up from the owner's home for a room of 8. Another ship's is about 900 bytes.

## Decision

Protocol 15:

1. A client's INPUT carries `held`, the tick of the newest snapshot its codec decoded and still
   holds (`WireCodec::newest_taken`); the host keeps the highest a seat said (`SeatBuffer::held`).
2. A SNAPSHOT carries a base tick before its numbers. With a base, its body (the numbers after
   ack, heard and early) goes as a mask, a bit for each 8 numbers (`DELTA_CHUNK`) set where any
   differs from the base's body, then the numbers of those chunks alone; without, the whole body
   as before. The host tells against `held` when it still has that tick's body among its last
   `BODIES_HELD` (32, a second) and it is as long as this one; otherwise it sends the whole.
3. Each end keeps the last 32 bodies it sent or decoded, by tick. A packet whose base the client
   lacks is dropped, as a malformed one is; the next comes against a tick it holds, as it says
   only ticks it holds.

It works on whatever the snapshot holds, props, railings, seats alike, and a lost packet costs
nothing: the base is a tick the client says it has, never the last one sent. A watcher sends no
inputs, so it is sent whole snapshots, as before.

## Consequences

- Measured locally on 8 players: a titanic snapshot 2.2 KB on average (14.2 before), 66 kB/s a
  player; a steamer's 310 bytes (889), 9 kB/s. The numbers each snapshot decodes to are the
  same: `snapshot_bytes_and_what_they_make_are_pinned` keeps its payload and snapshot digests,
  only its bytes' changed.
- A step off the reference's bytes, as protocol 14 was: `the_bytes_are_the_reference_codecs`
  pins ours. A client of protocol 14 is refused at HELLO (VERSION): server and clients ship
  together.
- 32 bodies a match on each end: about 2.3 MB for a titanic's on the server, a room.
