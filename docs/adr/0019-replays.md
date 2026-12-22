# 0019 — Replays recorded, listed and watched

Status: accepted (2026-12-06); revised by 0062, 0101, 0127, 0137

Summary: Replays recorded, listed and watched

## Context

Playtesting found the menu's Replays doing nothing and the results never offering Watch
replay. The parts were all here already: the sim's `ReplayFile`, `InputLog`,
`ReplayInputSource` and `SpectateOrder::every`; the shell's `ReplayStore` and `ReplaysMenu`
(record, save, prune, list, delete, the rows' words); the HUD's `over_replay`. What was
missing was the client: recording the matches, a Replays screen, and a match played from a
log. The Unity game (`MatchLoop.RecordReplay`, `Watch`, `ReplaysMenu`, `ReplayPlate`,
`ReplayEyes`) is the reference.

## Decision

As the reference:

- Every match the flow asks for, played or watched, is recorded: the choices that made it
  and every frame each seat fed the runner (`MatchRunner::input_log`), through
  `ReplayStore::record`. It is recorded once, as it ends (on the match thread, its replay
  handed out with the ending that says it is over) or as it is left early (the match loop
  dropped: Menu, a rematch from the out plate, quitting), its log ending where play ended.
- It is saved only where it is playable (its choices make the match its log was played
  under), into `replays/` beside the settings, under its local date, ship and seed; the
  newest `ReplayRules::keep_newest` (20) are kept. A crowd's match (ADR 0006) is not one its
  choices rebuild, so it is recorded and not saved (until ADR 0062 made `crowd` a choice).
- The Replays screen stands in the menu plate's place: the rows newest first in the shell's
  words (ship, seats, length, who won; when, seed, why it cannot be played), Watch (greyed
  where it cannot be played) and Delete on each, Back; Escape is Back.
- A replay is the match its choices make, every seat fed from the log (D4); nobody plays.
  Its HUD stays up to its last tick (`HudView::replay`, `over_replay`), it has no out plate,
  no results and no session. Watch replay on the results plays the match just ended.

Where this differs from the reference:

1. **Stepped on the match thread at 1×, by the ordinary `MatchLoop`** (a `MatchRunner` over
   the log's sources, stopped one past the log's last tick), not by a `ReplayTimeline` and a
   `ReplayClock` on the window's frames. So the plate has play/pause (Space, or its button)
   and Back, but no seek bar, no speed ladder, no tick stepping and no Home/End: those are
   left for later, on `ReplayTimeline::seek`.
2. **Q / E step round every seat, out or not** (`SpectateOrder::every`, the Godot game's
   R5), and the view stays in the seat chosen, starting at seat 0's. The Unity game's
   `ReplayEyes` steps round the seats still in and moves to the best-placed once the chosen
   one is out. A seat out is where the snapshot left it, so any pair of eyes can be looked
   through. Q / E are heard while the replay stands still too (paused, or at its end).
3. **Escape goes back to where the replay was chosen**: the Replays list from the list, the
   menu from the results. The reference always goes to the menu.
4. **The plate is a small one** along the bottom: play/pause, the clock over the length,
   whose eyes, who won once at the end of a match that ended, the keys, Back.
5. **`--play` (and so the playtests' `--drive`) is not recorded**: it has no choices to
   rebuild it from, and a scripted run would push the player's own matches out of the
   newest kept (the reference leaves out its captures and benches for the same reason).
6. **The local time** a replay is named and listed by is the system's time zone on Windows
   (`GetTimeZoneInformation`), UTC elsewhere: no date crate is taken on for it.

## Consequences

- `cargo test -p last_one_dry` holds a match recorded through the flow, then watched from
  the results and from the list, to the same tick and digest as it was played; a match left
  early replayed to where it stood; the newest so many kept; the screens drawn and heard.
- A replay's save runs on the match thread; where the match is left early that is while
  the window waits for the thread to stop (a few milliseconds; a long Titanic match's log is
  a few MB).
- The settings' key rows do not yet refuse the replay's keys (Space) for the switches of
  view, as the Unity game's `KeyBindings.InReplays` does.
