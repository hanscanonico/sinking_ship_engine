# 0346 — A run beside another needs memory for it

Status: accepted (2026-12-22); revises 0290, extends 0313; extended by 0393; amended 2026-12-23

Summary: A scripted run beside another starts only with memory left for it, 6.5 GB for the Titanic and 3.5 for any other ship, and 3 GB more kept for all else, 6.5 left aside for each run started under 45 s ago; else exit 3 with the figures, or waited for under `--wait S`; the only run on, a game played by hand, a replay and `--alone` always start

Changes: revises 0290 (three runs whatever they take), extends 0313

## Context

Three scripted runs go side by side, "because each holds 2 to 3 GB of memory" (ADR 0290). A run on
the Titanic now takes 6.2 GB at most and 5 once she is loaded; the steamer, the freighter, the ferry
and the barque 3.1 to 3.3. On 2026-12-22, with five sessions on the laptop (32 GB), 1.2 GB was left
to give out while two films of the Titanic ran. Claude Code stops the sessions' background jobs when
memory is that short: a dozen that day, among them looks and soaks of 3,840 matches, each to be
run again.

## Decision

1. A scripted run beside another, or beside a game played by hand, starts only when the system can
   still give out what it takes at most (`gpu_lock::needs`): 6.5 GB for the Titanic or when no ship
   is named, 3.5 GB for any other. A run started less than 45 s ago may not have taken its own yet,
   so 6.5 GB are left aside for it.
2. The only run on always starts, as does a game played by hand, a replay, and `--alone`, which is
   beside nothing.
3. Short of memory is as short of a place: exit 3 with the figures, or waited for under
   `--wait S`; `tools/looks.py` waits up to 15 minutes, as before.

What is left is what Windows says it can commit (`GlobalMemoryStatusEx`); elsewhere it is not asked.

## Amendment, 2026-12-23: a soak asks too

A soak of eight Titanic matches took 3.7 GB beside two games, within the 8 it allows itself, and the
collisions session's matches were stopped for memory. A soak now starts a match beside its others
only while the machine can give what it needs (`memory_mb`, and that of those started under 30 s
ago) and keep ten times as much, 5 GB at most, for the rest: 6 GB for the Titanic, under 1 for the
other ships. Short of it, a thread looks again every 5 s; one match always plays.
`--memory-gb` still bounds them all. `shoal_jobs::memory_left` is what both ask.

## Amendment, 2026-12-23: 3 GB are kept for all else

What a run takes was all it asked for, so the last one in left nothing: three runs of the Titanic,
the third let in at 13:40, had the laptop at 2.5 GB for five sessions' builds and tests, and two
that morning at 0.3. A run beside another now starts only with 3 GB (`gpu_lock::KEPT`) more than it
takes: 9.5 for the Titanic, 6.5 for another ship. The third run of the Titanic mostly waits; three of
them share one GPU, and each then takes the longer.

## Consequences

- Three runs of the Titanic started within 5 s: the first ran, the second (no `--wait`) ended with
  exit 3 and "11.4 GB of memory left, 6.5 of it for runs just started", the third waited 20 s and
  drew the same picture as the first.
- Two films of the Titanic go one after the other unless some 13 GB are left. The processor being
  full either way, little is lost.
- A build made before this one does not ask.
- The three figures are to be measured again when a ship's drawing grows.
