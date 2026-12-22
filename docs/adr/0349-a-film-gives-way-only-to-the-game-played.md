# 0349 — A film gives way only to the game played

Status: accepted (2026-12-22); revises 0290, 0321

Summary: A scripted run beside another is at normal priority while no game is played by hand and below it while one is, looked at every 2 s (`gpu_lock::give_way_to_the_seat`): below everything, a film was starved by one busy script while it held its memory and its place; soaks and probes stay below

Changes: revises 0290 (gives way to all), 0321

## Context

A scripted run beside another went below normal priority (ADR 0290), so as to leave the processor to
a game the owner plays. It went behind everything else too: every build, script and test of the
other sessions. On 2026-12-22 a film of the tug beside a session's Python at normal priority, which
took 9 to 10 of the 20 threads, had 19 s of processor in its first 3 minutes, some 16 of its threads
ready and not run. All that while it held 3.3 GB and one of the three places, and another session's
run waited for its turn. Films of a minute took 5, one 11.

## Decision

1. A run beside another is at normal priority, as any other program, while no game is played by
   hand, and below normal while one is (`gpu_lock::give_way_to_the_seat`). It looks every 2 s
   whether the seat is held, so a game started in the middle of a film goes before it.
2. Soaks and probes stay below normal throughout (ADR 0330): they hold no place and little memory,
   and a film done sooner gives both back.
3. To look whether the seat is held, a run takes its lock for an instant. A game that finds it held
   looks once more 20 ms later before it says that another is being played.

## Consequences

- A run is as slow as its share of the processor, no longer stopped by one busy script.
- A build beside a film is slowed by it, as by any other build.
- The first run, beside nothing when it starts, stays at its priority as before.
- A game played from the shipped build takes no lock (ADR 0070): runs do not give way to it.

## Tried

A film of 30 frames of the tug, a minute into her match, on a full processor with ten more processes
at normal priority: below them it had no frame yet when stopped at 75 s, twice; at normal priority
it took 57 and 49 s, its frames the same both times. With the seat held in the middle of a run, the
run went below normal 0.9 s later, and back 2.0 s after the seat was let go.
