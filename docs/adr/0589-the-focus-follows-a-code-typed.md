# 0589 — The focus follows a room's code as it is typed, and is never lost

Status: accepted (2026-12-28)

Summary: On the Online screen the focus goes on with each letter of a room's code, past the last to Join; a slot pressed is taken up, and only then do up and down turn its letter; and a control that goes from a screen leaves the focus to the one in its place

## Context

The Online screen kept which slot takes the next letter, and the UI kept which slot has the focus.
The two parted after the first letter: the next was put back into the focused slot, so KXRT typed
left T, and no room could be joined by typing its code. Up and down moved the focus and turned a
letter at once: going down past the slots wrote letters in them, and a pad reached the first alone.
Walked by keys alone, the screens showed one more: a replay deleted left nothing focused, so
Enter and a pad's A did nothing.

## Decision

- The focus follows the code's edits (`menus/online.rs`, `follow`), as the reference's CodePicker:
  on to the next slot, past the last to Join; Backspace on Join takes back the last letter.
- A slot pressed is taken up: up and down turn its letter, left and right take up the one beside.
  Pressed again, left by Back or typed in, it is put down. Not taken up, up and down pass by.
- A focused control that is no longer drawn gives the focus to the one standing where it stood in
  the order (`shoal_ui`), on every screen.
- What is typed on the Online screen makes no click, as a seed typed makes none.

## Consequences

`overlay/code_typed.rs` types and turns a code as a player does; `overlay/walked_by_keys.rs` walks
every screen by keys pressed at random, and holds that something has the focus wherever something
can be pressed. The reference's paste and wheel over a slot are still not here.
