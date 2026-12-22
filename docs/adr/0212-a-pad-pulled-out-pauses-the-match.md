# 0212 — A pad pulled out pauses the match

Status: accepted (2026-12-18)

Summary: A pad pulled out pauses the match: the engine says the frame the pad in hand goes (`Pad::lost`), the keys the device in hand from then; a match being played is paused as its key would and its plate says "Gamepad disconnected" until resumed (`Flow::pad_lost`); a playtest's `unplug`

## Context

A pad that goes (its cable pulled, its battery flat) was let go and forgotten (ADR 0164): the
seat stood where it was while the match went on, and the hints still named the pad's buttons.
The player lost the match finding a keyboard. Console platforms refuse a game that does this,
and every game sold for a pad pauses.

## Decision

1. **The engine says the frame it happens**: `Pad::lost()` is true for the one frame in which
   the pad in hand was pulled out, and the keys and mouse are the device in hand from then
   (`Input::lose_pad`). A pad that was not the device last touched goes unremarked.
2. **A match being played is paused as its key would pause it** (`Flow::pad_lost`): the match
   held and the pointer freed offline; online, where nothing pauses, the same overlay over a
   seat that stands. Not at the results, in a menu, a replay or the photo mode: nothing there
   is lost by waiting.
3. **The pause says why**: its title is "Gamepad disconnected" until the match is resumed. Its
   hints name the keys, since the pad is gone.
4. **Nothing is asked of the pad again**: plugged back and touched, it is the device in hand
   as any pad is, and Resume is its A.
5. **A playtest pulls it out** with `unplug` (`scripts/playtests/pad_lost.txt`).
6. A pause's title is said on one line, smaller if its plate is too narrow for a language.

## Consequences

- Seen on the GPU by the script: a seat walked by the stick, the pad pulled out, the plate up
  with its title and the keys' hints, the clock standing at 00:07.0, the match on again after
  Resume.
- No real pad has been pulled out of this game: that `gilrs` reports it on Windows and Linux
  as its documentation says is taken on trust.
- A pad that sleeps to save its battery pauses the match too, which is what its player wants.
