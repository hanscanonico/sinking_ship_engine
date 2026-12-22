# 0137 — A replayed match that opens, steps, seeks and checks itself

Status: accepted (2026-12-13)

Summary: A replayed match that opens, steps, seeks and checks itself (`sim::replayed`): `Replay::open` (or `read`) a playable replay or why not, `play(warm)` / `play_on(setup)` through `MatchSetup::given`, a `ReplayedMatch` held to its checkpoints at every step; `of_log` for a log alone held to where it stood (the soak, the tests); `seek` forward from where it stands, back from a keyframe (the runner's own snapshot and the digest then); `ReplayTimeline` over it; the client, `replay_check`, the soak and the tests moved onto it

Changes: revises 0019 item 1 (the client steps a replay through `sim::replayed`), 0057 item 2 (`ReplayCheck` inside the replayed match), 0127 item 1 (`Order::Replay` carries an opened `Replay`)

## Context

A replay is the match its choices make, every seat fed its log (ADR 0019), held to the digest's
checkpoints as it plays (ADR 0057). The steps to play one back were written out by hand in each
caller: `ReplayFile::from_bytes`, `playable`, `config`, `ReplayCheck::of`, the runner made, the
end found (`log.last_tick() + 1`, or `file.ticks`), `check_runner` after every step, the
verdict. The client's `MatchLoop` (with a `replay_end` and a `check` of its own beside the
runner), `match_start`, the flow, `replay_check`, the soak's replay of each match from its log,
and five tests each held a copy.

- **`ReplayCheck` was shallow**: every caller had to remember `check_runner` on every step.
- **Changes were spread**: the checkpoints (6d2b689b) and the build's name (f37d3aef) each
  touched four of these callers.
- **`ReplayTimeline` and `ReplayClock`**, ported from the reference with a seek, were called by
  tests only. The timeline's seek restored a keyframe and restarted the runner, its digest with
  it: a match sought back no longer had the digest a replay is held to.

## Decision

1. **`sim::replayed`** is a replay played back, in two stages:
   - `Replay::open(file, rules, build)` (or `read(bytes, ..)`) is a replay whose choices make
     the match its log was played under, its config made, nothing stepped, else `Unplayable`
     (`Unreadable`, `Midway`, `Changed`, worded as the Replays list words them). The flow opens
     it on the window, so a file that cannot be played never reaches the match's task; it may
     lend it the sinking of the match just played (`share_sinking`). `ReplayFile::made` is the
     one rule (`playable` asks it, as the list does).
   - `play(warm)` makes its runner through `MatchSetup::given(its sources)` (ADR 0131), with
     the warming the host asks for (`Warm::Ahead`'s rest handed back); `play_on(setup)` takes a
     host's own setup of those sources, as `replay_check`'s shadow bots. Either gives a
     `ReplayedMatch`: `step` (its events, and the tick of a divergence the step it is found),
     `tick`, `end`, `done` (its log used up or the match over), `sim`, `runner`, `digest`,
     `verdict`, `notice`, `builds`, `play_out`, `seek`. Every step is held to the checkpoints:
     no caller can step it unchecked. `ReplayCheck` is private to it.
   - **The log alone**: `ReplayedMatch::of_log(log, config, stood)` plays a log under the
     config it was played by, cold, held to the one checkpoint where its match stood: the soak
     and the tests ask "does it reach digest D at tick T?" as `play_out() == Verified`.
2. **The caller still names the build** (ADR 0057): the client its `{version}+{commit}`,
   `replay_check` and the tests the version alone. The client's notice and its 5 s for an old
   file are as before.
3. **Seeking.** `seek(tick)` steps on from where it stands when the tick is ahead, never from
   the start. A seek back restores a keyframe: the snapshot the runner already made at that
   tick (an `Arc`, no copy) with the digest as it stood there, `MatchRunner::resume` putting
   both back. `MatchSim` has no clone, but its snapshot and `restore` continue a match exactly:
   the reference holds that with its golden `snapshot_continuation_is_exact`, its net client
   predicts on it, and the new tests seek back and step to the end to the same digest. The
   first tick is always kept; more only where the host asks (`keyframes_every`). A checkpoint
   passed is never held again after a seek back, so a seek moves neither the verdict nor the
   digest.
4. **`ReplayTimeline` keeps its interface and its ported tests**, over a `ReplayedMatch` with a
   keyframe every `ReplayRules::keyframe_every`; its seek now keeps the digest (the reference's
   restarted it). `ReplayClock` is left as ported: the client steps a replay on the match
   thread's clock and pace (ADRs 0101, 0132), not a window's frames.
5. **Every caller moved**: the client's replay order is `Order::Replay { replay, at }`, made by
   `replay.play(Warm::Ahead)`; `MatchLoop`'s stepper has a `Replay` arm and its `replay_end`
   and `check` are gone; `replay_check` (`play_on`), the soak's replay (`of_log`), and the
   tests (`determinism`, `replay_matches`, `served_match`, the shell's `replays`).

## Consequences

- Nothing a player sees changes: the same verdicts and notices at the same ticks, the same
  digests; the quick soak's digests are the same.
- The client opens a replay at tick 0, so `--replay --at` is a seek forward as it was: it still
  steps every tick through the match loop, so the feed, her sinking's drawing and the HUD show
  there what watching to it shows. The client keeps no keyframes yet: no seek bar asks for them.
- `replay_check` refuses a file the game cannot play, with its reason, where it played it under
  today's data before.
- A new rule about a replay played back (another check, a seek bar's keyframes) is one module's.

Revises ADR 0019 item 1 (the client steps a replay through `sim::replayed`, `ReplayTimeline`
standing on the same module), ADR 0057 item 2 (`ReplayCheck` is held inside the replayed
match) and ADR 0127 item 1 (`Order::Replay` carries an opened `Replay`).
