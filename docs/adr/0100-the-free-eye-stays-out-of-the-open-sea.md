# 0100 — The free eye stays out of the open sea

Status: accepted (2026-12-11); revised by 0612

Summary: The free eye stays out of the open sea: flown by the keys, it is lifted back over the waves where her hull does not hold the sea off, and left alone inside her hull however deep; an eye a script placed stays where it was put

## Context

A seat that is out, a watcher and a replay's viewer may fly a free eye (Tab or C; WASD, E up,
Q down). Nothing kept it over the sea. Under it there is no water to see through: the sea's
surface from below is the mirror its top is, and under the horizon lies a pale, empty half
of the frame. Nothing of a match happens there (swimmers are at the surface), so a player
who flew down only found the unfinished side of the picture.

Her rooms under her waterline are another matter: her boiler rooms, her holds, a deck gone
under with air still in it. The fight goes down there, and a free eye must follow it.

## Decision

1. **The eye the keys fly is kept over the open sea**: under `OVER_SEA` (0.4 m) over the
   sea's height where it is (`OceanSettings::height_at`, the swell the sea is drawn with), it
   is lifted there at `LIFT` (30 m a second): no cut, a quick rise.
2. **Not within her hull.** Inside one of her dry boxes (`DryHull`, the stretches of her
   shell the sea is held off in, each moving with its piece of her) the eye is left alone,
   however deep. Where the renderer draws no sea, the eye may go.
3. **An eye a script placed stays where it was put** (`camera`, `outside`, a shot's
   arguments) until the keys move it (`MatchView::flown`): a playtest may still look at her
   from under the sea, and the fixed shots are untouched.

## Consequences

- A deckhouse gone under is out of her hull's boxes: the sea is drawn in it, and the flown
  eye is lifted out of it as out of the sea beside her.
- An eye flown out through her side under her waterline rises to the surface beside her.
- A still eye just over the sea is lifted with each crest that would pass over it.
- Checked on the steamer (flown down four seconds: held over the waves; placed under by a
  script: left; then nudged: lifted) and in the Titanic's boiler room, 4 m under the sea
  (flown about: left alone). `match_view::over_sea` is tested on the CPU.
