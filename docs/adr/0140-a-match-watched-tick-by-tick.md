# 0140 — A match watched tick by tick: one watcher for the soak and the replay checker

Status: accepted (2026-12-13)

Summary: A match watched tick by tick (`bots::watch::Watcher`): fed the match after each step, it keeps what runs across ticks (out seats, outside-hull and off-floor runs, the eye's places, seats left, the win as told) and the countdown gate, and returns typed findings (`What`, `Kind`, `Severity`, the soak's words); the soak keeps stuck bots, unended, panics, leaks, tick times and memory; `replay_check` prints the same findings, knockouts and the epilogue now too

Changes: revises 0020 item 2 (the per-tick checks are the watcher's), 0054 item 4 (the eye checked and tallied through the watcher)

## Context

What must hold of a match each tick (ADR 0020 item 2) was written twice. `bots::checks` held
the questions asked of one seat at one tick (`outside`, `off_floor`, `EyeCheck`), but what
carries across ticks was each tool's own: the soak's `Checker` kept the off-floor runs and
their first reason, the eye's places, the knockouts and the epilogue; `replay_check` kept its
own off-floor and outside-hull runs, the seat's eye place the tick before, its tally by place
and its own countdown gate. The eye check (92337d6c, ADR 0054) had to touch the lib and both
tools, and the two drifted: the replay checker never checked knockouts, the epilogue, a
position not finite or a seat gone from the world.

## Decision

1. **`bots::watch::Watcher`** is fed the match after each step (`watch(&MatchSim)`, of the tick
   just stepped) and keeps everything that runs across ticks: each seat's out tick, its
   outside-hull and off-floor runs (`OFF_FLOOR_TICKS`, the run's first reason), its eye place
   the tick before, the eye's places over the match (`eye_places`: seat-ticks, first tick and
   seat, deepest, the first's words), the seats left and the win as told (ADR 0107). The
   countdown gate is its own: no seat is looked at before the match is live. `in_play` says
   whether a seat's own checks ran this tick, for a tool's checks of its own.
2. **It returns typed findings**: `Finding { tick, seat, what }`, `what` a `What` carrying each
   kind's data (`NonFinite`, `LeftWorld`, `OutsideHull { metres, run, place }`,
   `OffFloor { why, place }`, `EyeInSolid { hit, place, first_here, entered }`, `Knockouts`,
   `Epilogue`); `kind()` a `Kind` with the soak's name, `severity()` `Hard` or `Soft` (only the
   eye in her solids is soft), `detail()` the soak report's words. An outside-hull finding comes
   every tick it holds, its `run` counted; an eye finding when its place is new to the match or
   to the seat.
3. **The tools only word and count.** The soak's `Checker` keeps what is the soak's alone:
   stuck bots (they need the bots' intents), unended matches, panics, leaks, the replay from
   the log, tick times and memory; it adds every watcher finding but an eye's place already
   told this match. `replay_check` prints an outside-hull run's first tick, an off-floor run,
   a seat's eye going in, and every other kind by its name and words.
4. **`bots::checks` keeps the one-seat, one-tick questions** the watcher asks (`hull_of`,
   `outside`, `off_floor`, `EyeCheck`) and the tools' words (`place`, `room`, `clock`).

## Consequences

- The quick soak's findings, counts, report and digests are as before. Within one tick, a
  stuck bot is now listed after the watcher's findings in `report.json`'s kept list.
- `replay_check` prints the same lines on the same replays; an off-floor line now gives the
  run's first reason and `checks::place` (with the surface), as the soak does, and it now also
  tells knockouts, the epilogue, a position not finite and a seat gone from the world.
- A new per-tick invariant is one module's, reaching both tools, and is unit-tested through the
  watcher on matches set wrong on purpose (`game/bots/tests/watch.rs`).

Revises ADR 0020 item 2 (the per-tick checks are `bots::watch`'s, the soak keeps stuck, tick
times and memory) and ADR 0054 item 4 (the eye is checked through the watcher, its places
tallied there).
