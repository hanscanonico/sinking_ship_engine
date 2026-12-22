# 0164 — A gamepad plays the whole game

Status: accepted (2026-12-17); revised by 0181, 0207, 0215

Summary: A gamepad plays the whole game: `gilrs` in `shoal_app`, a pad's state on `Input`, the Godot game's buttons, sticks dead in a circle and the look squared (180° a second, a setting), the pad the match's only while the pointer is taken, the hints named for the device last touched; the sim, replays and protocol unchanged

## Context

The Godot and Unity games were played on a pad; this one heard only a keyboard and a mouse. The
hints (`KeyWords::pad`), the menus' focus and the catalogues' names for a pad's buttons had been
ported, with nothing behind them.

## Decision

1. **`gilrs` reads the pads**, in `shoal_app`: Windows.Gaming.Input on Windows, evdev and udev on
   Linux. A system that gives no pad only says so; the game plays on without. Opened after the
   window, since winit sets up its thread's COM its own way.
2. **A pad is state on `Input`** (`Input::pad`), as the keys are: buttons by their place, two
   sticks. One pad is the player's, the one touched last. The window unfocused, it is let go and
   what it does meanwhile is dropped.
3. **The sticks**: dead under 0.2 of their reach, in a circle, and from nothing beyond it. The
   left gives the sim its true angle and length, which `InputFrame` already carried; so neither
   the sim, the replays nor the protocol change. The right turns the look at up to 180° a second
   (Settings → Controls → Stick sensitivity, 60 to 360), squared so that it is fine near rest.
4. **The buttons are the Godot game's, the same for everyone**: A jumps, RT or X shoves, LT or RB
   braces, LB grabs, Start pauses; once out the d-pad changes seats, Y flies free, L3 walks as a
   ghost. The triggers are named first: both thumbs stay on the sticks.
5. **The pad is the match's only while the pointer is taken, and the menus' otherwise.** What is
   held as the match takes it counts for nothing until pressed anew, so the A that chose Resume
   does not also jump.
6. **Menus**: the d-pad or the left stick steps the focus, again every 0.1 s after 0.4 s held; A
   chooses, B goes back; Start leaves the pause and the settings, and plays again at the results.
7. **The hints name the device last touched**, by the pad's own names (A and LB, or Cross and L1
   for Sony's). The Keys page always shows the keyboard's, which is what it binds.
8. **Playtests hold a pad too**: `pad`, `hold_pad`, `release_pad` and `stick`.

## Consequences

- Linux builds need `libudev-dev`.
- A pad cannot type: a seed, a player's name, a server or a room's code still need a keyboard.
- Its buttons cannot be rebound, and it does not rumble.
- Steam Input and other mappers show the game an Xbox pad, whose names it then says.
