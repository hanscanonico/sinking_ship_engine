# 0591 — What was set is kept as the game closes

Status: accepted (2026-12-28)

Summary: Settings and keys still open on their screen as the window closes are saved (`Game::closing`, `Flow::closing`); "Reset all settings" keeps the online name and server; a time of day set there is the menu's too; a seat the cold got aboard reads "Frozen" on the line along the bottom, as the feed tells it (`seat_room::out_aboard`)

## Context

Reading the screens beside the Unity and Godot games, and breaking the player's files at
random, found four faults:

- The settings and the keys were saved by Back alone. Closing the window with their screen
  open (Alt+F4, its cross) lost every change made on it.
- "Reset all settings" put back the whole file, so the name and the server typed on the online
  page, which that screen does not show, were lost with it.
- A time of day chosen in the settings left the main menu on the old one, and an online room was
  created with that.
- A seat out aboard her read "Overboard" along the bottom while the feed said "The cold got
  you". The Godot game says "Frozen" there. The Unity game never asked where the seat went out,
  and this one was ported from it, the word and its translations left unused.

## Decision

1. The engine calls `Game::closing` once, however the run ends, and the flow saves the settings
   and the keys there if their screen is open. Anywhere else they are saved already.
2. A reset keeps what its screen does not show: the online name and server, as it already kept
   the GPU's time, and the language.
3. The menu's time of day is set wherever a setting is applied.
4. Whether a seat went out aboard is asked in one place (`shell::seat_room`), by the feed and by
   the HUD. The HUD keeps the answer from the tick the seat went out, as the Godot game does:
   she goes on sinking after it.

## Consequences

- A game that is killed, or that crashes, still loses what is open on the settings' screen.
- The results' title is not changed: since ADR 0056 it tells how long a seat lasted.
- `overlay/files_broken.rs` breaks a replay, the settings, the keys and the logbook at random on
  every change: each screen must open on what is left. It found nothing.
