# 0562 — The HUD and menus after a QA pass

Status: accepted (2026-12-27)

Summary: tips stop once the player's seat is out, whoever's eyes are looked through; the frost over a swimmer's screen grows from the edges as plates of needles, its front uneven, and is not drawn behind the results or the out plate; HUD words get an edge and a stronger dark over the frost; the credits screen reads `assets/CREDITS.md`, written for players, held by a test to name everyone `SOURCES.md` does; the settings' resets are "Reset keys", "Reset buttons" and "Reset all settings"; the Keys page says both ways in; the frame counter is off until asked for

Changes: revises 0165 (when a tip goes), extends 0174 (the HUD's look)

## Context

A QA pass of 2026-12-26 listed 34 bugs; nine are the HUD's and the menus' (26 to 34). Two had causes worth keeping:

- **The tip to swim stayed after the player was out.** `Flow::teach` showed the lessons only the snapshots seen through
  the player's own eyes. The moment a seat is out the eyes are another's, so the lessons never saw it out.
- **The credits were the register.** `assets/SOURCES.md` records where each file came from, for us: paths, scripts, ADRs.

## Decision

- **The lessons see every snapshot of a seat that is played**, whatever the eyes. They already drop the tip of a seat that
  is out.
- **The frost is a pane, made once.** Each pixel of the pane holds its distance from the edges (a corner counts both), how
  far ahead of the rest it grows, and its crystals: plates, each with its needles one way. A step of cold only moves the
  front over it. 640 by 360 a step, since needles are fine; the dark stays at a quarter of that.
- **No frost behind a plate** about the player's own match (out, won, results): it was another seat's cold.
- **Words over the frost** have an outline and nearly a full dark behind them. The dials' words and the feed's lines have the
  outline always, and a feed line's dark fades later than its words.
- **`assets/CREDITS.md` is the credits**, in the register's own Markdown. `SOURCES.md` stays the record. A test reads the
  authors out of both registers and fails if one is not credited, and fails on a path or an ADR.
- **Three resets, three names**, each its own text in the catalogues instead of one text in three contexts.
- **The Keys page says "F / left click"**, as the pause menu does. Choosing a key replaces the key, a button the button.
- **A noun inside a line keeps its capital in German** (`Language::small_noun`).
- **The online panel stands under the title as the main menu's does**: the title shrinks on a short window.
- **`showFps` is off by default.** A player who has it on in their settings keeps it.
