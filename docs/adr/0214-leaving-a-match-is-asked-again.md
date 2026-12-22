# 0214 — Leaving a match is asked again

Status: accepted (2026-12-18)

Summary: Leaving a match is asked again: the pause's Menu and Quit ask first ("Leave the match?", "Quit the game?"), Stay with the focus and Back its answer; the flow's presses unchanged, the screen sending `Press::AskLeave` before them; the results', the main menu's and a replay's ask nothing

## Context

The pause's Menu and Quit acted on one press. On a pad they are three and four steps down
from Resume, and A chooses: one slip dropped a match that had lasted ten minutes, with no way
back (offline the match is gone; online the seat goes to a bot). Every game sold asks first.

## Decision

1. **The pause's Menu and Quit ask before they go**: "Leave the match?" or "Quit the game?",
   with Stay and the answer that goes (Leave match, Quit).
2. **Stay has the focus first**, and Back (Esc, B) is Stay: the answer that loses nothing is
   the one a hurried press gives.
3. **The flow's presses are unchanged**: `Press::Pause(Menu)` and `Press::Pause(Quit)` still
   go at once, so what is asked is the pause's screen, not the rule. The screen sends
   `Press::AskLeave` first, and the question's yes sends the old press; `Press::Stay` or any
   answer takes the question down.
4. **Only there.** The results' Menu, the main menu's Quit and a replay's Menu lose nothing,
   and ask nothing.

## Consequences

- A script that leaves by the pause presses twice: `press Menu; press Leave match`
  (`scripts/playtests/leave_asked.txt`).
- Seen on the GPU by that script: the question up, Stay back to the pause with the match
  kept, Leave match to the main menu.
- Its words in German, French, Spanish and Italian have not been read on screen.
