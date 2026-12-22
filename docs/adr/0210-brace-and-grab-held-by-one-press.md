# 0210 — Brace and grab held by one press

Status: accepted (2026-12-18)

Summary: Brace and grab held by one press: a Controls setting latches the two between the hands and the seat's wish (`bindings::Latch`), the sim given what a held key would give; let go at a match's start and when the eye leaves the seat; a settings title said on one line, smaller where too long; a playtest's state says the seat's `buttons`

## Context

A seat braces for as long as its key is down, and hangs from a steep deck for as long as grab
is: as she lists that is a key or a trigger held for most of a minute. A player who cannot
keep a finger down that long could not play the part of the match that matters most, and the
platforms' accessibility guidelines ask every game to offer the other way.

A playtest of it in Spanish showed a fault already there: a settings row's title too long for
its column wrapped onto the row below ("Consejos para nuevos jugadores").

## Decision

1. **Settings → Controls has "Toggle brace and grab"**, off by default (`pressToHold`). On, a
   press of brace or grab holds it and the next press lets it go.
2. **The sim is given what a held key would give it** (`bindings::Latch`, between the hands and
   the seat's wish): no rule changes, a replay or a room cannot tell which way a seat is
   played, and a bot's seat is not concerned.
3. **Jump and shove stay as held**: a shove is charged by its length.
4. **Keys, mouse and pad alike**, since the latch reads what they give together.
5. **Let go by itself** at a match's start and when the eye leaves the seat (flying free, the
   ghost), and when the setting is turned off. Not by the pause: the seat keeps its hold as a
   finger left down would.
6. **A settings title is said on one line**, smaller where its column is too narrow, never
   under 15 pt; a test holds every title to it in each language.
7. **A playtest's state record says the buttons the seat is given** (`buttons`, the
   `InputFrame` bits), which is how this was seen.

## Consequences

- A seat that lost its hold to the sim (its stamina gone) is still asked to hold: it takes
  hold again when it can, as with a key kept down, and one press lets go.
- Seen on the GPU: a tap of brace held through a second and a jump, a second tap let it go.
  The first run showed the latch emptied each frame, where the view takes its game; no unit
  test stands over that place.
- No player who needs it has tried it, and no real pad.
