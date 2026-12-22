# 0205 — A bug report written from inside the game

Status: accepted (2026-12-18)

Summary: A bug report written from inside the game: F8 anywhere keeps the frame as seen, pauses what it can, takes the keys for its words; Enter saves to `reports/<moment>/` beside the settings the words with where the game stood, the match so far as a replay (`Control::Snapshot`), the log's last lines and the lines that stand there again; a playtest can `type`

## Context

The owner finds bugs while playing and then has to tell a session about them from memory:
when it was, where they stood, what the screen showed. A replay helps only once the match is
over and the right moment found in it, and a screenshot means leaving the game to take one.
What a session needs to fix the bug fastest is the words, the frame, the match up to that
moment, where the seat and the eye stood, and the log, all in one place.

## Decision

1. **F8 opens a bug report anywhere**: the menus, a match played or watched, a replay, the
   results. F8 is not the report's while it is bound to an action, or while a key's row waits
   for one. Its words are English only: it is a tool for whoever makes the game, not a
   screen of the game.
2. **The frame as it was seen is kept first**: the frame F8 was pressed on is read back with
   its HUD and menus, before the report is drawn (`shot.png`).
3. **It stops the match where it can**: a match played here or a replay running is paused while
   the report is open and let go when it closes. A replay paused already, or an online match,
   is left as it is. The pointer is freed for as long, then given back.
4. **The keys are the report's while it is open**: the match, the screens and the dev keys hear
   nothing. Enter saves, Shift+Enter starts a new line, Esc drops the report and its folder.
5. **A folder for each report**, `reports/YYYY-MM-DD_HH-MM-SS/` beside the settings
   (`%APPDATA%/LastOneDry/reports` for the player, a playtest's own settings folder for a
   playtest):
   - `report.md`: the words, then where the game stood: build, screen, settings, window, the
     eye, and for a match its kind, ship, seed, seats, tick and clock, the seat looked through,
     its piece, feet, facing and body. Then the `replay_check` and `--replay --at` lines that
     stand there again.
   - `match.replay`: the match up to the report. The match thread writes it when asked
     (`Control::Snapshot`), the way it records a match at its end, and still records the match
     when it ends. For a replay it is the replay being watched. A match that is not recorded
     (online, or a playtest's `put` or `give`) has none.
   - `log.txt`: the last 300 lines of this run's log.
6. **A playtest can type** (`type WORDS`), so a script can fill in and save a report.

## Consequences

- A session asked to look at a bug reads the newest folder in `%APPDATA%/LastOneDry/reports`
  and starts from its replay at its moment, as for any replay the owner sends.
- The frame read back costs one short hitch as the report opens, as a photo's does.
- A playtest's script waits through the report's pause, because its clock is the match's.
  A script that files a report from a match runs from the menu (`--menu`), by the wall clock.
- No clipboard pasting yet, and no cursor within the text: words are typed at the end and
  taken back from it.
