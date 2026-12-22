# 0207 — A pad's buttons chosen by the player

Status: accepted (2026-12-18)

Summary: A pad's buttons chosen by the player: a Gamepad page in the settings binds nine actions to any button but Start, exchanging as the keys do, saved under `"pad"` in `key_bindings.json` by the button's place; B binds while a row waits; the hints follow; a key's field as wide as its page's words

Changes: revises 0164 (buttons the same for everyone)

## Context

The keys could be rebound from the start; a pad's buttons were "the Godot game's, the same for
everyone" (ADR 0164 item 4), and that ADR listed "its buttons cannot be rebound" among what it
left. A player who jumps on a trigger, who is left-handed, or who cannot hold a bumper had no
way to play as they need to. It is also what every game sold for a pad lets its player do.

Writing it showed a fault that was already there: a key's field in the settings was 150 px
wide whatever its words, and the French for "Press a key…" ran 47 px past it.

## Decision

1. **Settings has a Gamepad page**, after Keys: a row for each of nine actions (`PAD_ACTIONS`:
   jump, shove, brace, grab, and once out the previous and next seat, the free eye, following
   and the ghost) and "Reset to defaults". A row chosen says "Press a button…" and takes the
   next button pressed.
2. **Any button but Start can be given**: the four faces, both bumpers, both triggers, Back,
   the two sticks' clicks and the d-pad's four ways. Start always pauses, so a player can never
   bind their way out of the menu. The sticks still move and look.
3. **A button given to an action takes the place of its first; the action it was shown with
   takes the old one**, as the keys exchange. An action's second button (X shoves, RB braces)
   stays its own until another action is given it.
4. **While a row waits, B binds rather than goes back**: only Start or Escape leaves without a
   choice. The pad's row is heard on its page alone, a key's on the Keys page alone.
5. **Saved with the keys**, in `key_bindings.json` under `"pad"`, the chosen alone, by the
   button's place (`South`, `RightTrigger`): one choice serves an Xbox pad and Sony's. An entry
   that names no action of the page or no button that can be given is left out when read.
6. **Everything that names a button follows**: the match's hints, the pause's, the lessons',
   and the page itself, in the names of the pad in hand (A or Cross).
7. **The free eye's flight stays the game's** (LB fast, RT up, LT down), as its keys do.
8. **A key's field is as wide as its page's longest word**, within what the longest title
   leaves it, and a word still too long is said smaller, never under 13 pt. A test holds every
   key, button and prompt to its field in each language.

## Consequences

- ADR 0164 item 4 now gives the buttons a pad starts with, not the only ones.
- The d-pad can be given to an action in the match and still steps the menus: the two never
  hear the pad together (ADR 0164 item 5).
- A playtest binds as a player does (`scripts/playtests/pad_rebind.txt`). No real pad has been
  held to it yet: the buttons were pressed by scripts, Sony's names read by a test alone.
- The German and Italian words for the page have not been read by a speaker.
