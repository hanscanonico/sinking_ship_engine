# 0178 — What goes on sounding: her engine, her pours, her alarm, a tired body

Status: accepted (2026-12-17); revised by 0352, 0361

Summary: What goes on sounding: her engine while it is dry and driven, her five loudest pours by their flow, her alarm after the strike, the listener's breath, heart and gasp (`sound::kept`); a voice a seat by its build, a thump under a full shove; files made by `tools/make_sounds.py`

Changes: adds to 0008 and 0176

## Context

A match was heard as events over four beds. Her engine room was silent, a breach poured for four
seconds and then in silence, nobody aboard raised an alarm, every man and woman grunted in the
same four voices, and your own body was never heard.

## Decision

1. **Kept sounds** (`sound::kept`), moved and dulled each frame by ADR 0176's ways:
   - **her engine**, in her engine rooms or her largest machinery space: at its pace while its
     cell has her mains and under a metre of water, run down over six seconds once not,
     and gone once she parts;
   - **the five loudest pours**, each opening that runs (`CuePlanner::running`), louder and
     lower from a trickle (0.02 m³/s) to a torrent (6 m³/s);
   - **her alarm**, the bell struck fast from her wheelhouse for 16 s after the strike;
   - **the listener's body**: breath under 55 % of its stamina, quicker as it goes, a heart
     with it or with the cold, and a gasp on coming up after 1.5 s under water.
2. **A voice a seat** (`player::voice_of`): its grunts are pitched by its figure's build, so
   women's are a third higher, and by its own place among them.
3. **A blow's weight**: a full shove has a low thump under its impact, and the one struck cries
   out, at most once in 1.5 s.
4. **The files are made here** (`tools/make_sounds.py`, numpy, the same bytes each run): the engine,
   the thump, the heart and the breaths synthesised, the pour laid from grains of the kit's own CC0
   flood recordings.

## Consequences

- The kit has 78 sounds. Their numbers are in `soundkit.json`'s `kept`, read at run time.
- In the thickest brawl measured (the trawler, five blows a second) the mix is at the limiter
  9.6 % of the time with them and 9.0 % with them muted.
- Their levels were set by measurement, not by ear.
- Nothing the match plays changes.
- The master volume is now applied to the finished block, the room's answer with it: with her
  engine always sounding, a tail outlasted the volume turned down to nothing.
