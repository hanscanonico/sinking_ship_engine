# 0202 — A replay's seek steps on from where it stood

Status: accepted (2026-12-18); revised by 0641

Summary: A replay's seek steps on from where it stood: a watched replay keeps its state, standings and feed each five seconds (`replay_memory`), shared with the one a seek makes; a seek starts from the latest kept at or before its moment (`ReplayedMatch::resume`), not from the match's start

## Context

A seek made the replay again and stepped it from its match's first tick (ADR 0199 item 3).
That was 0.8 s to the end of a five-minute match of eight seats, and measured since on the
CPU: the replay of a Titanic match of 64 seats and 19 minutes takes 91 s. Each Left or Right
near its end would have cost that.

## Decision

1. **A watched replay keeps where it stood each five seconds** it is stepped through
   (`replay_memory`): the sim's state there and its digest, and what the shell had gathered
   by then, the match's standings and the feed's lines. The first kept at a tick stays:
   every replay of a match stands the same there.
2. **What is kept is shared** by the replay shown and the one a seek makes in its place, for
   as long as the replay is watched.
3. **A seek starts from the latest moment kept at or before the one asked**, and steps on
   from there: at most five seconds of ticks where the replay has been before. Past the
   furthest it has been, it steps from the furthest kept, keeping as it goes.
4. The sim gives a replay one thing for it: `ReplayedMatch::resume`, put where another
   replay of its match stood. A checkpoint stepped past is not held (as after its own seek).

This revises ADR 0199: its "stepped there from its start" and the cost in its consequences;
the rest of it stands.

## Consequences

- In the five-minute replay of eight seats: 0.76 s to its end the first time, then 0.01 to
  0.02 s for each seek back or on, to the same picture as stepping from the start gave.
- The first jump far ahead still steps every tick up to it, once: about 90 s to the end of
  that 64-seat match, the clock saying "…" meanwhile. Watched through instead, nothing is
  owed.
- A long match of 64 seats keeps some 230 states while it is watched; they go with it.
- Held by a test: a replay sought back stands as one stepped straight there (its digest, its
  eyes, its HUD's words, its feed), and the sim's own: a replay resumed where another stood
  plays out to the recorded digest.
