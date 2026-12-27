# 0583 — The free camera follows the seat watched

Status: accepted (2026-12-27)

Summary: "Follow" (V, a pad's right stick) had its row in the settings and its hint on the HUD, and nothing read it; the free eye now keeps the place it stood in from the seat watched (`trail::Trail`), let go by the key again or by flying; while it follows, Q and E switch the seat and do not fly; a view key put on a mouse button is heard while the pointer is held

## Context

The suite was run with coverage: 934 of the 10,431 functions compiled into it never ran, among them all of `match_view.rs`'s
views. Reading them turned up two faults a player could meet.

- The Unity game's `FreeCamera.ToggleFollow` was never ported, but its key, its settings row and its HUD line were: "V follow" was
  shown to every seat flying free, and did nothing.
- `MatchView::spectate` took a mouse button for never pressed. The settings let one be chosen, and hand one over by exchange: a
  shove put on E gave "next view" the left button.

## Decision

- The rules are the reference's: it closes on its place at 6 a second, turning is free, flying lets go, and a seat switched to is
  followed on.
- The reference flies up and down by the jump and the brace; here E and Q do, which also switch the seat. While the eye follows,
  the keys that switch only switch, as its hint says; let go, they do as before.
- The mouse's buttons are the views' only while the pointer is held, as they are the hands'.

## Consequences

The HUD's "following Bot 3" and "V let go" are reached. `match_view.rs` has tests of its views, on a match watched with no window.
