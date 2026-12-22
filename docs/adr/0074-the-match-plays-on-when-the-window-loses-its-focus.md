# 0074 — The match plays on when the window loses its focus

Status: accepted (2026-12-10)

Summary: The match plays on when the window loses its focus: the seat lets go of its keys, the pointer taken again as the focus comes back (`Game::focus`)

Changes: revises 0058 (item 7: focus lost no longer pauses)

## Context

ADR 0058 (item 7) paused a match played when the window lost its focus (Alt-Tab, a click
elsewhere), as by Esc, so no bot shoved a seat nobody held. The owner does not want it: an
Alt-Tab should not stop the match, and coming back should not ask for the pause menu.

Without the pause two things needed seeing to. The seat's wish is written by the frames: hidden
(minimised, covered by a full screen), the window draws none, so the keys held as it lost the
focus stayed in the wish and the seat would walk on. And the pause had been what gave the
pointer back: nothing took it again as the focus came back.

## Decision

1. The match plays on when the window loses its focus; nothing pauses it.
2. `shoal_app::Game` has `focus(ctx, focused)`, a default doing nothing, called as the window
   gains or loses the focus (after the first frame's `init`). Lost, the pointer is already let
   go and the keys cleared, as before.
3. The game (`Play::focus_changed`): the focus lost, the local seat's wish lets go of its move
   and its buttons at once, its look kept (not in a playtest's run, whose script writes the
   wish). The focus back, the pointer is taken again if the flow last asked for it (a match
   played, a replay watched; not a menu or the pause).

## Consequences

- A seat left by Alt-Tab stands still, its look as it was, and can be shoved out by the bots.
- The click that brings the window back may be heard as a shove: the pointer is taken as the
  focus comes, before the click's press.
- ADR 0058 item 7 is superseded.
