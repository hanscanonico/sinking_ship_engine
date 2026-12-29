# 0594 — The screen stays on while a match goes on

Status: accepted (2026-12-28); extended by 0606

Summary: While a match, a replay, the intro film or an online room is on in front, the system is asked to keep the screen on and the machine awake (`Ctx::keep_screen_on`), since Windows counts no pad's press as someone being there; menus, pauses and a window behind let it sleep

## Context

Windows turns the screen off after some minutes with no key and no mouse. A pad's presses do not
count, nor does watching. On the PC this was written on it is three minutes on battery, so a match
played with a pad, one watched or a long replay would go dark. This was found by reading the
code; no screen was seen to go off. The Godot game keeps the screen on, as
its engine does unless told not to; nothing here did.

## Decision

1. A frame asks for it (`Ctx::keep_screen_on`), as it asks for a pad's rumble, and it holds until
   the next. The engine tells the system only as the answer changes (`screen_on::ScreenOn`).
2. The game asks while something goes on without the player's hand on a key (`Flow::goes_on`): a
   match made, played or watched, a replay that is not paused, the film, an online room.
3. Menus, a pause, the photo mode and the results do not ask: a game left there lets the screen
   go off as any other program does.
4. A window behind another, minimised or unseen never asks.

## Consequences

- Only Windows is asked. On Linux the desktop's own rule stands.
- An online match goes on behind the pause menu, and the screen may go off there.
