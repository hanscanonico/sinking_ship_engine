# 0127 — One match start in the client: an order in, a match ready to run out

Status: accepted (2026-12-13); revised by 0132, 0137, 0144 (item 2: the flow's `online` folded into its match's value)

Summary: One match start in the client (`match_start`): an `Order` (played or watched, a replay at a moment, a server's match) made through `MatchSetup` off the window, polled until it hands back a `Made` finished in one order and started on its thread; a match's `Kind` answers what it may do (pause, pace, skip, record, its speed); `--at` read once (`At::argued`); `MatchLoop`'s six begins and `MatchView`'s stash gone; shots and the tests start matches the same way

Changes: revises 0060 item 1 (the match's start a part of its own), 0019 (a replay ordered, not begun by `MatchLoop`)

## Context

ADR 0131 made every host's match through `MatchSetup`. In the client, what was left of starting
one was spread over five modules and three moments:

- `Play::perform` had three near-copied arms (StartMatch, WatchReplay, PlayOnline), each
  dressing her, starting the match's sounds and asking `MatchLoop` for a task.
- `MatchLoop` had six ways in: `begin`, `begin_in` (test and dev builds only), `begin_played`,
  `begin_replay`, `begin_online`, `replaying`.
- What the match needed once made was parked in `MatchView` (the recording, `--replay --at`'s
  tick and seat, `--speed`) and read back by `Play::take_made`, which finished the match: the
  skip to `--at`, hearing, speaking, the free eye, the online 1x rule, `Ticking::start_at`.
- `--at` was understood in four places: `lib.rs` (seconds to a tick, the seat, standing still),
  `MatchView`, `take_made` and the flow.
- `shot.rs` made its match its own way, and the flow and overlay tests through `begin_in`, so
  the sequence `take_made` ran was never tested.
- What a match may do was asked of scattered facts: `is_online()`, `replay_end.is_some()`,
  `local_seat < 0`, the flow's `online`.

## Decision

1. **`match_start`** turns what to play into a match ready to run. An `Order` says what:
   `Played { config, seat, session, recording }` (a seat of -1 watches; no recording for
   `--play`), `Replay { config, file, at }`, or `Online` (the session's `RemoteMatch`, its
   seat's frames chosen, the room's names). The flow decides it once (`Effect::StartMatch(Order)`);
   online, the window builds it from the session's match, as before.
   `MatchStart::begin(order, pool, by_bot)` makes the match through `MatchSetup` on a task of
   its own, her shapes warmed as ADR 0060 and 0131 have it. The window polls it each frame once
   her drawing is ready: `poll(|| Hookup { sinking, hearing, words, speed, steps })` hands back a
   `Made`, finished in one order (her sinking's half, the skip to `at`, the sounds, the words,
   the online 1x rule), and `Made::start` puts it on its thread (ADR 0007). `wait` does the
   same on the calling thread, for `--shot` and the tests.
2. **A match's kind is one value**, `Kind`: Played, Watched, Replay, Online. It answers what the
   kind may do: pause (not online), pace (not online), skip to result (played or watched),
   record (played or watched), its speed under `--speed` (1x online), and whether an eye with
   no seat flies free. `MatchLoop` and `Ticking` carry it; `Ticking` refuses a pause, a pace or a
   skip its kind may not have, and the playtest's `pace` asks it. The flow's own `online` stays:
   it is the session's screens' state as much as the match's.
3. **`--at` is understood once**, in `At::argued` (seconds to a tick, the seat, standing still
   where a moment was given). The flow carries it in the replay's order.
4. **Gone**: the six begins (`MatchLoop` keeps a constructor for a made runner, a replay and a
   server's match), `MatchView`'s stash, `Effect::WatchReplay`. `take_made` hands a made match to
   its thread. `Play` still dresses her and owns the sounds; `choose_sinking` and `BakeAhead`
   moved beside the start that waits for them.
5. **`--shot`, the flow's, overlay's and online tests start their matches through
   `match_start`**, synchronously (`made_here`, a test adapter over `begin` and `wait`).

## Consequences

- Nothing the player sees changes: the same match made the same way, finished in the same order.
- New CPU tests through the module: a replay ordered at 30 s by `--replay --at 0:30 --seat 2`
  (through the flow's `watch_file`) starts at tick 900 in seat 2's eyes, standing still; a
  played order records and `--play`'s does not; an online order runs at 1x under `--speed 3`,
  with no pause or pace; one table for what each kind may do.
- Left: the online seat's source is still chosen where the session's match is made
  (`Play::play_online`), before the order exists. The match thread's controls (`Ticking`'s
  atomics) and its clock are for a later change; the running match, `Ticking`, now knows its
  kind for them.

Revises ADR 0060 item 1 (the match's start is a part of its own beside `Play`) and ADR 0019 (a
replay is ordered, not begun by `MatchLoop`).
