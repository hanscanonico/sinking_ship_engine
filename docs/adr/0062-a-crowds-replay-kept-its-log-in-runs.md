# 0062 — A crowd's replay kept; its log in runs

Status: accepted (2026-12-09)

Summary: A crowd's replay kept; its log in runs

Changes: revises 0019 (a crowd's match saved; replay format 3)

## Context

ADR 0019 recorded every match but saved only those its choices rebuild. A crowd's (ADR 0006)
was not one: the menu made it by asking for her own match at her most seats and crowding it
(`crowd::crowd_config`), and the choices kept in the file said only "128 seats", which no ship
takes. Yet that crowd depends on nothing but her own config and the seat count.

Its log was also the largest: an `InputLog` kept a row of seven `i32` a seat a tick, seat and
tick included, 28 bytes. A 128-seat Titanic to her end is about 140 MB, in memory for the whole
match and again on disk.

## Decision

1. **`crowd` is a match choice** (`MatchChoices::crowd`). With it, the seats must be 64 to 128
   and fit her decks (its problems say so otherwise), and `config` makes her match at her own
   most seats, then crowds it, as the menu does. The client sets it where it records a match
   (`match_loop.rs`), so a crowd's replay is saved and watched like any other. Choices are read
   by name, so files without it read as before (`crowd` off).
2. **Replay format 3; its log in runs** (`InputLog::FORMAT` 3). Each seat's frames are kept as
   runs of ticks whose frames came alike, the tick kept as its offset from the tick stepped.
   A run is written as what changed from the run before: a byte of the changed fields, its top
   bit for "the tick after the last run", else the gap as a varint, then each change as a
   zigzag varint. The log keeps these bytes in memory as well, with a mark every 32 runs so a
   frame is read from the mark before it, not from the first run.
3. **Formats 1 and 2 still read**, their rows turned into runs as they are read, and a log read
   from one is written back in its own layout, so its hash's meaning stays with it.

## Consequences

- A bot turns its look nearly every tick, so most ticks start a run; a run is still 3–5 bytes
  where a row was 28. Measured: a 64-seat barque crowd's 20 s log, 1,075,200 bytes as rows,
  is under 154,000 in the file (`tests/replay_matches.rs`); the soak's quick set, whole matches
  of 6 and 8 seats, keeps 90–570 KB a log, 8 to 21 times less than rows (its report's "Replay
  log" column); a 64-seat Titanic to her end (seed 1, 20 min), 64.6 MB as rows, keeps 7.4 MB.
- Reading a frame walks up to 32 runs from its mark: a replay of 128 seats reads 128 frames a
  tick, a few thousand varints, well under the tick's other work.
- A crowd's replay is saved on the match thread like any other (ADR 0019); it is now a few MB.
