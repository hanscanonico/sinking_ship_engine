# 0590 — A press shorter than a tick is kept for the next one

Status: accepted (2026-12-28)

Summary: A jump, shove, brace or grab pressed and let go between two ticks, or within one frame, is given to the seat for the tick after (`Wish::tapped`, `Input::touched`): the seat's source read only what was held as it asked

## Context

The window writes the seat's wish each frame, and the match reads it thirty times a second. Only
what was held at that moment was read, so a press over within the 33 ms was lost unless a tick
fell in it, and one let go within the frame it came in was lost always: a touchpad's tap, whose
press and release come together. Of twelve taps a frame long on the
jump, none jumped; all twelve do now.

## Decision

- What goes down is kept in the wish (`tapped`) until the seat's source has read it, once. What
  is held is read as before, and let go no later.
- A key, a mouse's button or a pad's pressed and let go since the last frame counts as held in it.
- The menus hear the mouse's button the same way: a tap on a button of theirs pressed nothing.
- Nothing is kept while the seat is held still (a menu up), nor past the window's focus lost.

## Consequences

This differs from the reference, whose LocalInputSource reads what is held. The sim is as it was: an
input frame says the same things, and a replay plays the same. A step (a way walked) is not kept:
a tap of one moves nobody far.
