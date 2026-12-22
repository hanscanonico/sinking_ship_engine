# 0244 — A replay shares the GPU

Status: accepted (2026-12-19)

Summary: A replay shares the GPU: a dev build opened with `--replay` neither takes ADR 0070's lock nor waits for it, so a bug report's replay opens while the owner or another session plays

Changes: revises 0070 (replays waited their turn)

## Context

ADR 0070 let one Last One Dry hold the GPU at a time. A replay waited like any other run, so
while the owner played, or another session ran a playtest or `looks.py`, nobody could open the
replay of a bug report at its moment: the report's `--replay --at` line ended with exit 3. The
owner asked for a replay to open whenever someone else is playing.

## Decision

1. **A dev build opened with `--replay` neither takes the lock nor waits for it**
   (`gpu_lock::take`): it starts beside whoever holds the GPU and logs that it shares it.
   Holding nothing, it never blocks a game, a playtest or `looks.py` either.
2. **Everything else keeps ADR 0070:** a game, a playtest or a looks shot still takes the lock
   and ends with exit 3 when another holds it.
3. A replay's frame times mean little beside another GPU run; its pictures do not change.
   `tools/flicker.py` films replays by the run's own clock (`--record`, ADR 0121), so its chunks
   now run beside a game too.

## Consequences

- A bug report's replay opens at once, even with the owner's match still open.
- A replay slows down whichever game shares the GPU with it, and a looks shot taken alongside
  can show the noise noted in ADR 0070's context. Close the replay before running looks.
