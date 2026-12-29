# 0607 — The film begins sooner, and nothing stands still before it

Status: accepted (2026-12-29)

Summary: the intro film begins 8 to 9 s after a start on the owner's laptop, where it took 18 to 20: its card waits only for what its first shots show (her torn body and her water are made behind them, and a shot of her struck waits for them if it must: `Held`), the film's people, things and seas are made off the window's thread from the card's first frame (`Intro::make_ahead`), her drawing's half made there is worked out side by side, and what the first frames ask for is made while the window is (`Ahead`); a loader sweeps under a card that has been read, and on the black over a menu not made yet

Changes: revises 0344 (item 4: what the card waits for), extends 0085 (levels made ahead for the pieces drawn apart from her fittings), 0147 (the splash's loader, on the card too)

## Context

The owner: "The cinematic can be really slow to play at the beginning. It can feel stuck." Timed on their laptop (RTX 5070,
16 threads) with nothing else running, by the log of a start with `PROFILE=1`:

- The card stood for 15 s, though it is read in 4.2. It stopped twice for about 2 s (her drawing sewn and the seats made; the
  film's people dressed), and 5 s of frames of 100 to 490 ms followed (its things, one a frame).
- Nothing on it told that anything was being done. Skipped, it left a menu black until its ship was made.
- Before it, the splash's loader stopped for 1.1 s, from the moment the renderer was made to the first frame.

On four of those threads, or beside another build, all of it took about twice as long.

## Decision

1. **The card waits for what its first shots show.** Her plan, the film's people, its things and its sounds. Her torn body
   (3 s) and the water of her decks (3 s a piece) are made behind the first shots, which show neither. The first shot of
   her struck waits for them on black, at most 25 s, once (`Reel::has_struck`). A film recorded frame by frame and a studio
   wait for everything, as before. A piece's water is waited for by the shots that piece is drawn in, not by all.
2. **What only the film has is begun with the card**, off the window's thread: its people's clothes and faces
   (`extras::Fitted`), the levels of its things (`Props::begin`), its simulated seas. The window's thread uploads them,
   things for at most 8 ms a frame.
3. **Her drawing is worked out side by side.** Her body, her fittings, her lamps and the day let into her rooms were made one
   after another. A room's daylight looked through the whole ship's decks and walls for every point it asked about, and
   now through those that can reach the room, gathered once: 2.8 s of it became 0.25. In all 9.2 s became 4.8.
4. **What the first frames ask for is made while the window is** (`ahead.rs`): the spray's pictures, the veils', the
   interface's and the people's.
5. **What stops the screen is done where a stop is not seen.** Whoever sits in her seats is made once the card's words have
   all come up, not before the first frame.
6. **Work done anew at each match is kept**: the levels of the pieces drawn apart from her fittings (what a sinking throws
   about, bonuses, lifts, gulls: `ModelKit::upload`), the icebergs, how many metres a cloth's picture covers. A match's
   sinking takes 20 ms to begin where it took 330 to 400, at every start of one.
7. **A loader where something is waited for**: the splash's bar, at its pace, under the card once that has been read, on a cut
   that waits, and with its word on the black over a menu not made yet.

## Measured

Seconds from the start of the game, less those it waited for the GPU; 1920x1080, `--alone`; on four threads by the
processor's affinity, unseen:

| | before | after |
| --- | --- | --- |
| 16 threads: the card is up | 3.3 | 3.2 |
| 16 threads: the film begins | 18.2, 19.7 | 8.4, 9.0 |
| 4 threads: the card is up | 11.7 | 10.7 |
| 4 threads: the film begins | 34.4 | 21.0, 21.5 |
| her drawing's half off the window's thread, alone | 9.2 | 4.8 |
| the longest the card stops | 2.4 | 0.75 |

The first shot keeps its pace with her torn body being made behind it: median 7.6 ms, its worst twentieth 9.4, one frame
of 39 ms as that is uploaded.

## Consequences

- To time a start: `docs/tools/film.md`. The log says what the card waits for (`intro: waits for …`).
- What a new part of a sinking draws from the kit goes by `ModelKit::upload`, and its name into `kit_parts`: left out, its
  levels are made on the window's thread the first time.
- Not done: her fittings' upload and what is sewn after it still stop the window for 0.7 s, just before the film begins.
  Levels of detail kept in the asset cache would take most of what is left off a slow processor.
