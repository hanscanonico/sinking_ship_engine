# 0608 — What is said once to the mixer is never lost

Status: accepted (2026-12-29)

Summary: a stop, a loop's start, a volume, the room, night mode and mono wait for room in the mixer's full command queue instead of being dropped, so the film's or the menu's music cannot play on into a match after a sound device that took nothing for a while

## Context

The owner heard the intro film's music go on into a game. Skipped or over, the film's act is
stopped once, by the frame that starts the menu's piece, and `Music` then forgets its voice. The
queue between the game and the mixer holds 1,024 commands, and one that found it full was dropped
unsaid: a stop lost there is never said again. The act on the film's card loops, and so does the
menu's piece, so either then plays until the game is closed.

The game sends 1 command a frame in the film, some 10 in the menu and up to 27 at a match's start
(measured, the steamer). At 200 frames a second a device that takes nothing for half a second in
the menu fills the queue. Headphones waking, or a device lost and not yet replaced (it is looked
for each second, ADR 0595), may do that.

In a run with no stall nothing was dropped: the act fades in 1.5 s, and the menu's piece 1.5 s into
the match, as meant. The stall is what a test showed to give what the owner heard; it was not
caught happening on the owner's machine.

## Decision

- `Controller` keeps what is said once and finds the queue full, and sends it in order before
  anything else: `Stop`, `StopBus`, a looping `Play`, `BusVolume`, `Space`, `Squeeze`, `Mono`.
- What is said again each frame (places, the listener, the beds' gains) is dropped as before, and so
  is a sound played once: heard seconds late it would be wrong.
- The first command dropped is a warning in the log.

## Left

The score's layers are told their gain only on the bar they change: one lost leaves a layer at its
old level until its next change.
