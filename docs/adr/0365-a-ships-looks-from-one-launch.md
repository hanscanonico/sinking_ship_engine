# 0365 — A ship's looks from one launch

Status: accepted (2026-12-23); amended 2026-12-25

Summary: `--shots FILE` takes several shots of one ship from one launch, so she is loaded once; `looks.py` uses it, and takes again alone each shot that differs from the baseline; the renderer, her dressing and her people forget what they kept between two shots

## Context

`looks.py` launched the game once a shot. Eleven of the 19 shots are the Titanic's, and each spent
15 to 20 s loading her: together 344 s of a run's 414 s (2026-12-22, beside other sessions' work). Six of the eleven show the same tick of the same match,
and two another.

A shot is held to its baseline pixel by pixel, so one taken after others has to be the one taken
alone. Taken one after the other as things stood, five of the Titanic's eleven were not: people
went on from their last pose, the exposure from the last picture's, the sea's foam had gathered,
the lamps' kept shadows and the mirrors' pictures were the last shot's, and glass seen in glass
kept showing the sky of the picture before.

## Decision

1. `--shots FILE` (dev only): a line a shot, its `--shot` flags parted by tabs, all of the
   `--ship` the launch is given (its memory is asked for by it, ADR 0346). Shots of one moment
   side by side share the match; for another moment the match and her sinking are made anew.
2. Before each, everything that eases or gathers from frame to frame is as before the first:
   `Renderer::forget_frames`, `Dressing::forget`, `People::forget`. What is new and kept from
   frame to frame is to be forgotten there too.
3. `looks.py` takes the shots of one ship and seat count from one launch. One that differs from
   the baseline is taken again by a launch of its own: that picture is compared, and accepted. So
   a state forgotten by nobody costs a launch, and is said, but never a false change; and the
   baseline stays a set of shots each taken alone. A shot a launch did not give (a game from
   before `--shots`, a crash) is taken alone as well.

## Amendment, 2026-12-25: a run cut off is gone on with

Over three days about nine runs of some 250 were cut off by their shell command's time limit, most
of them after waiting for a place on the GPU. Each began again from nothing, and once the game it
had started was still on, so that the next run could not copy its own over it.

- `looks.py --go-on` keeps the shots the last run took, if the game, `data/` and `assets/` are the
  same to the byte or the time of writing, and takes the others. One half written is taken again.
- On Windows a game ends with the tool that started it, `flicker.py`'s too
  (`built_game.ends_its_games`), and each line is printed as it is found.

## Consequences

- The 19 shots took 163 s, against 414 s for the run above, on the same machine beside other
  sessions' work; the Titanic's eleven 122 s against 344 s. A change that moves every shot costs
  both: some 40 % more than before.
- Most shots are the ones taken alone to the last bit. In one, the sinking Titanic's, ten pixels
  are not: one by 22 in a channel, under the tolerance of 24, the rest by 4 at most. Nothing kept
  was found to explain it; it is likely two faces in one place, drawn in another order.
- `--shot` is as it was.
