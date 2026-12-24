# 0351 — The score is an orchestra's, and marks the match's turns

Status: accepted (2026-12-22); revises 0180; revised by 0370

Summary: The score is an orchestra's, and marks the match's turns: one theme written for the game and rendered from VSCO 2 CE's recorded instruments (`tools/make_score.py`), five layers over spans of tension, pieces for the ice, the last two, your own going out, the match won and lost (`score::Moment`), timed by the sound made (`Controller::clock`, `VoiceParams::begins`), dulled under water; a film's own acts (`Audio::film_score`); clips held as 16-bit

Changes: revises 0180

## Context

The match had an ambient loop another author had published, under three synthesised layers; the
menu had a second author's tune. Nothing in one answered the other, and the match's greatest
moments, the ice, the last two, the win, had a bell or nothing. A layer's bars were counted by the
frames drawn, so they drifted from what was heard.

## Decision

1. **One score, written for the game and rendered here** (`tools/make_score.py`, on
   `tools/orchestra.py`): a theme in D minor over 32 bars at 100 beats a minute, played by the recorded
   instruments of VSCO 2 Community Edition (CC0), each player's notes laid down apart, in seats of
   one hall. The menu has the theme whole, then "Nearer, My God, to Thee" (*Bethany*, 1856).
2. **Five layers, each over a span of tension** (`music.layers` in `soundkit.json`): `voyage` before
   the ice, going as `dread` comes; then `pulse`, `drive` and `last`. Only the last three `tires`: the
   part of ADR 0180 that lets a lasting tension go no longer empties the music.
3. **Moments** (`score::Moment`): a piece written for each turn, over which the layers give way.
   `struck`'s blow falls with the ice, begun ahead by her schedule; `two_left`'s falls on the bar, and
   the layers begin again with it; `out` is for the player's own seat, or in a replay the seat watched;
   `won` and `lost` end the score, and with the music off ring as effects instead. A later one cuts short
   an earlier, which sounds until the later begins. Each is told once, never on a seek past it, and as
   long ahead in a replay run fast.
4. **Music is timed by the sound made** (`Controller::clock`), not by frames, and voices may be asked
   to begin at a time on it (`VoiceParams::begins`), all in the same block.
5. The menu's piece plays on until the match first steps. Under water, or beside a burst, the score is
   dulled as all else is.
6. **A film may have acts of its own** (`Audio::film_score`, `music.film`), with none of the match's
   layers. Five are written to the shots of the intro's next cut, which will call them.
7. **Clips are held as 16-bit**, as their files are: the score would have held 275 MB as floats, and
   the kit now holds about 190.

## Consequences

- No one has heard it: it was written by ear of numbers. Every bar's pitches were held to its
  chord (1 to 5 % of the energy off it); a model of listeners' judgements (Audiobox Aesthetics, 1 to 10)
  gives the layers 7.6 to 7.9 for quality and 6.9 to 7.4 for enjoyment, where the two old tunes had 7.0
  and 5.3 in the match, 7.9 and 6.5 on the menu. The owner's ears are owed.
- `make_score.py` needs the orchestra (2.3 GB, its repository named in the file) and `soundfile`; the game needs
  neither.
- The music and the effects are decoded on up to six threads as the game starts.
- Nothing the match plays changes.
