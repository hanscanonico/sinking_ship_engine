# 0609 — The grab is on E, which it shares with the next view

Status: accepted (2026-12-30)

Summary: the grab's own key is E, not G; E is still the next view once out, as a dry seat never switches its view and one that is out never grabs, so those two alone may hold one key (`bindings::share_a_key`); the next view falls to G where E is given to another key of play

Changes: extends 0588

## Context

The grab was on G, as in the Godot game. Most games take things with E, and the owner asked for it. E was already the next view, and an
action given a key that another shows hands it its old one: choosing E for the grab put the next view on G, away from Q, its pair.

## Decision

- The grab is on E. Q and E still switch the view of a seat that is out, and fly a free eye.
- The grab and a switch of view may hold the same key: `MatchView::spectate` hears a switch only once the seat is out, and the sim
  gives an out seat no hands. Giving one of them the other's key exchanges nothing.
- Given to an action that cannot share it, a shared key is taken from both, and both get the old one.
- The next view has G after E, for when the grab's E is handed to another key of play (the grab put on Space gives the jump E).
- An exchange that would leave an action with no key is refused ("Key in use"), as in ADR 0588: the next view put on Shift would give
  the brace E, and the grab nothing.
- A pad's buttons stay one to an action.

## Consequences

- A player who chose their own keys keeps them, unless they had given E to a key of play and chosen none for the grab: that choice is let
  go, and the grab has E.
- E pressed for a hold just as the seat goes out moves the view on by one seat.
