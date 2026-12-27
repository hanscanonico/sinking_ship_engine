# 0571 — A playtest is a script, a device, hands and a log

Status: accepted (2026-12-27)

Summary: The playtest's file is a folder by what each part knows (`playtest/`: `script` reads the commands, `run` obeys them a frame at a time, `device` holds the keys, the pad and the pointer, `hands` are the monkey, the chaos and the fight, `told` the log and what the match last told, `labels` and `places`); a run's 44 fields are 27, its 489-line `frame` the order of a frame; the monkey's dice no longer repeat a roll, so a seed's presses differ from before

## Context

`Playtest` had 44 fields side by side, and `Playtest::frame` 489 lines that read and wrote any of
them: the clock, a match on 41 commands, three hands that play by themselves, the log. A new
command had to find which of them it touched, and which had to be cleared the frame after.

The monkey kept its dice from before the roll for its wait, so the next roll was that number
again: a wait over 0.72 s was always followed by a key, never by a press.

## Decision

- **`device::Device`** is what the script holds and presses. What lasts a frame alone is let go in
  one place (`next_frame`), and `input` puts the rest into the window's.
- **`hands`**: `Monkey`, `Chaos` and `Fight` each hold their own state and `play` a frame, on one
  `Dice`. They give back what they did, for the log.
- **`told`**: `Log` writes, `Told` holds what the match last told, so only what is new is an event.
- **`run::Playtest::obey`** is a line or a call a command, and breaks where a frame's commands end.
- The points about a seat, for `near` and `track`, are worked out once (`places::by_seat`).

## Consequences

- A script gives the same log as before, to the line: checked on one with chaos, the fight, gifts,
  puts and the free eye.
- A monkey's seed noted before this presses other things now.
- A test holds that a script waits for its words, presses them for one frame, and is put back by
  as long as they came late.
