# 0370 — The film is heard by itself: a track a shot, and music written to its cut

Status: accepted (2026-12-23); revised by 0549, 0558

Summary: intro film's sound: one stereo effects track a shot made by tools/make_film_sound.py from public-domain clips, four acts of music written to the cut by make_score.py, two made voices, the match unheard; `listen OUT.wav film` renders its mix with no window

Changes: extends 0344, extends 0351, extends 0352

## Context

The film played whatever its staged matches sounded like: cues at the volume of a brawl, no
perspective, and music that knew neither the shout nor the moment she breaks.

## Decision

1. **While a film is on nothing else is heard.** Each shot starts one track (`film/NAME`, on the
   effects bus, its places in its own two sides), the shout and the order over it, and the acts
   on the music bus. Skipped, all of it fades in 0.6 s, and its clips are let go.
2. **The tracks are made to the reel** (`tools/make_film_sound.py`): the bell's strokes, her
   lamps' failures, each arc's flash, a rocket's burst and the lens going under are read out of
   `intro.json` (`tools/film_reel.py`), so a cut that moves is a run of the tool away. Clips are
   CC0 only, authors in `assets/audio/SOURCES.md`. Loudness is set by the shot, in LUFS.
3. **The acts are written to the same reel** (`film_a` to `film_d` in `tools/make_score.py`): they
   open on the cuts, her theme rises to the shout, the sea drowns them with the lens, and the
   hymn is cut off with her lamps on the note it would have come home on. A fader (`rides`) keeps
   them under what is said.
4. **The mix is measured without a window**: `cargo run --example listen -- OUT.wav film`.

## Consequences

- Judged by meters and by two listening models (what is it, how clean is it), not by ears: the
  owner's are owed.
- Changing a shot's length or an event in it means running both tools for that shot and its act.
