# 0593 — The free eye flies by the keys walked with

Status: accepted (2026-12-28)

Summary: The free eye flies by the keys the player walks with, the arrows among them, not by W, A, S and D whatever was bound; Q and E stay its own for down and up, unless the player walks with one of them

## Context

A seat that is out, a watcher and the photo mode fly a free eye. It read W, A, S and D by their
places, whatever the player had bound: who walks with other keys, or with the arrows, which walk
from the start, pressed them and the eye stood still. The ghost, which walks, went by the bound
keys. The Godot and the Unity games fly by the walking keys too.

They rise by the jump and sink by the brace. Here Q and E do it (ADR 0100, 0584), and the left
Shift, the brace's, flies faster.

## Decision

1. `match_view::fly` goes ahead, back and aside by `KeyBindings::wish`, as a seat walks.
2. Q and E take it down and up, unless the player walks with that key: it then only goes that
   way (`KeyBindings::rises`).
3. The photo mode's line names the walking keys as bound.

## Consequences

- Over a replay, a plate and the results the arrows stay theirs (`hears::Hears`).
- Who walks with Q or E has no key for down or up, which the photo mode's line shows as "—"; a
  pad's triggers still do it, and looking up or down while flying ahead.
