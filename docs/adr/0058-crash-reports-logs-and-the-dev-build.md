# 0058 — Crash reports, logs and the dev build

Status: accepted (2026-12-09), revised by 0074 (item 7)

Summary: Crash reports, logs and the dev build

## Context

A review of the client found it ready for its developers and not for its players:

- It said everything with `println!` on a console that opens with the game and closes with
  it. A panic vanished with the window; the shipped build strips its symbols. Nothing was kept.
- A player could hit panics: an unknown `--ship`, a missing data folder or asset file.
- The match thread (ADR 0007) died silently on a panic in a tick: the last tick stayed on
  screen, frozen, and dropping the match joined the thread on the window's thread, waiting
  for its tick and for its replay to be written.
- The developer's tools shipped in the exe: playtests (which delete `playtest-out/settings`),
  `--shot`, `[`/`]` moving the sun in a match, a debug readout as the window's title, F12
  quitting at once.
- ~25 flags were found by `args.position`: a misspelt flag or a bad number was passed over in
  silence, `--time=night` worked and `--seed=7` did not.
- The window losing its focus freed the pointer and cleared the keys, but the match played on:
  the bots shoved a seat nobody held.
- The settings, the key bindings and the replays were written in place: a crash midway left
  half a file.

## Decision

1. **Logs** (`game/client/src/logs.rs`): the `log` facade, into a file per run in the settings
   folder's `logs/` (`last_one_dry-<date-time>-<pid>.log`; the newest five runs kept), and on
   stderr in a dev build. The game's crates speak from `info`, the engine's dependencies only
   from `warn`. What a command is run for stays on stdout: the frame and tick times at exit
   (`scripts/bench.ps1` reads them), `--bake`'s result, `--help`, a shot's path, the playtest's
   own lines and its JSON-lines log.
2. **Crash reports** (`crash.rs`): a panic hook writes `crash-<date-time>.txt` in the settings
   folder (the build's version and commit, the OS, the thread, the message, where, the
   backtrace) and logs it. On the window's thread it ends the game; a build without `dev` shows
   a message box naming the file (a dev build has its console, and a message box would hang
   `tools/looks.py` and the playtests). `build.rs` embeds the short commit (`git rev-parse`,
   else `LAST_ONE_DRY_COMMIT`, else "unknown"); the menu's corner shows `v0.1.0 · 2b00f14`.
3. **Problems that are no bug** (`crash::fatal`): data, assets, the UI's fonts, a replay file
   or a playtest script that cannot be read are logged, told (the box) and end the run with 1.
4. **The match thread** catches a panic in its loop (`crash::catching`): the report is written,
   the failure kept (`Ticking::failed`), the match not recorded. The window sees it, drops the
   match and the flow goes back to the menu, whose problem line names the report
   (`Flow::failed`). Dropping `Ticking` no longer joins: the thread is told to stop and left to
   finish its tick and record the match on its own; `match_loop::finish_leaving` joins those
   left as the game ends, so a match left by quitting is still kept.
5. **The `dev` feature** of `last_one_dry`, on by default, so `cargo run`, the playtests,
   `tools/looks.py` and every command of CLAUDE.md work as before. `scripts/package.ps1` builds
   with `--no-default-features`: no playtest module, no `--shot`, `--ticks`, `--outside`,
   `--room`, `--near`, `--spray`, `--grab`, `--drive`, `--autopilot`, `--menu`, `--log`,
   `--quit-after`, `--speed`; no sun keys, no F12, a plain title, and no console
   (`windows_subsystem = "windows"`). In a dev build the sun keys move the sun only when the
   player has not bound them. CI runs clippy on both builds.
6. **One strict command line** (`args.rs`): every flag known by name, its value after it or
   after `=`, typed; an unknown flag, a missing value or one that does not read is an error
   naming it, with the usage (`--help`), exit 2. The match it asks for is made by
   `flow::config_of`, as the menu's are; `bots::config` made it before, and a test holds the
   two to the same data hash. `shell::MatchArguments` (the Unity game's lenient command line)
   does not fit: it passes unknown flags over by design. It stays, listed as unreached.
7. **Focus lost pauses** (superseded by ADR 0074: the match plays on): when the pointer is freed without the flow asking (the window lost
   its focus), a match played is paused as by Esc. Not a replay, not a playtest's run, not
   while the out plate is up.
8. **Files written whole** (`shell::files::write_whole`): a temporary file beside the target,
   flushed, renamed over it. The settings, the key bindings and the replays. The settings file
   now says `"version": 1`; one without a version reads as it always did.
9. **The language**: an unset language is the system's (`shell::language::chosen`, the user's
   locale on Windows, `LC_ALL`/`LC_MESSAGES`/`LANG` elsewhere), one on offer, else English,
   as `game_settings` always said. The flow is handed it in its `Setup`, so its tests stay
   English on any machine. The breath bar's name and the replays' months are asked of the
   catalogues (`msgctxt "month"`).
10. **What nothing reaches**: the reachability test of `drawing`'s `pub fn`s now holds `shell`
    and `sound` too, each with its list beside the test (`shell_reached.txt`,
    `sound_reached.txt`): listed with a reason, not deleted.

## Consequences

- A player who meets a crash has a file to send and a message saying where it is; the last
  five runs' logs are beside it.
- A shipped build cannot be started from a terminal to see its output: it has none, and
  PowerShell does not wait for it (`package.ps1` bakes with `Start-Process -Wait`). `--help`
  and argument errors show in a message box.
- The `dist` profile still strips symbols: a shipped crash report has its message and place,
  but a backtrace of addresses. Keeping a PDB beside the zip is left to the workspace's owner.
- Code only the shots or the tests use is `#[cfg(feature = "dev")]` or `#[cfg(test)]`, not
  `allow(dead_code)`. `prop_models` keeps a module-wide allow: ported and tested, not drawn yet.
