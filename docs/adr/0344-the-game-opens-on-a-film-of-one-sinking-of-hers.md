# 0344 — The game opens on a film of one sinking of hers

Status: accepted (2026-12-22); revises 0121; revised by 0368, 0369, 0370, 0449, 0558, 0607

Summary: The game opens on a film the engine plays, not a video: a reel of shots (`assets/film/intro.json`) over one sinking of the Titanic, each a staged match (`Order::Staged`) put at its moment with a cast that walks by input frames, made ahead of its cut; any key leaves it for the menu; its loading is its opening card; a recorded run keeps its sound (`sound.wav`)

Changes: revises 0121 (recorded runs heard; a free eye draws people indoors)

## Context

The owner asked for a cinematic as the game starts, one that can be skipped: the Titanic's
lookout sees the iceberg and shouts, water inside her, then the ship from far away going slowly
under. A film cut to a video file would weigh tens of megabytes, look like none of the player's
settings and go stale with every change to her drawing. The game already draws all of it: a
sinking is a pure function of the tick, she sails up to a berg before she is holed, and a replay
seeks by one match put in another's place under the same drawing.

## Decision

1. **The intro is played by the engine, not decoded.** `assets/film/intro.json`, the *reel*,
   lists its shots over one config: her ship, a seed, and her own `sure_hit` moved to a second
   of the match (`Flow::struck_config`), so no sinking data is added and one bake serves all.
2. **A shot is a staged match** (`Order::Staged`, `Kind::Staged`, `intro/take.rs`): a `MatchSim`
   whose clock is put at the shot's moment, its cast on their marks, every other seat out, then
   stepped through a second or two for what stands on her to settle. An `Actor` walks each seat
   by input frames, as a player's keys would. After each step the match is put back to undecided:
   a shot has no winner and no end. It is paced, never recorded nor skipped to its result.
3. **Cuts are made ahead.** Two matches wait made while a shot plays (0.1 to 0.4 s each); a cut
   puts one in the other's place, starts the picture's history afresh and has the eye expose for
   it at once (`Renderer::cut`), under one black frame. A match late leaves black, never a frozen
   picture. A shot's seconds are read off the tick on screen, so a shake falls on the blow
   however slowly the frames come.
4. **Its loading is its opening.** The card (where and when, on black) stands while she is
   dressed; the first shot with water in her runs once under it, unheard, so that her berg, her
   torn body and her water are made before the film begins. 25 s of that at most.
5. **Any key, button or click but the F-keys leaves it**, for the menu, from the card on. The
   black then lifts off the menu once its ship is dressed, and the menu hears nothing until it is
   half gone, so the key that skipped presses no button.
6. **It plays at every start by hand**, not with `--play`, `--replay`, `--online` or a scripted
   run; `--intro` (dev build) has a scripted run open on it. Bad film data is a warning in the
   log and the menu, never a game that will not start.
7. It is always night, whatever the settings say; the view kick's setting scales its shakes, none
   at 0. Its words are translated as the menu's are.
8. **The shout is a made voice** (`voice/iceberg`, assets/audio/SOURCES.md): no recording of the
   line was found under a licence we take. The kit's `film` lists the intro's own sounds; the
   rest is the match's, heard from the shot's eye, with the score's tension as the reel says.
9. **A recorded run keeps its sound** (`--record`: `sound.wav` beside the frames), pulled from
   the mixer a frame at a time, so that a film is judged with what is heard. ADR 0121 had none.

## Consequences

- To change a shot is to edit the reel: no build. A point is found by filming probes, half a
  second each, in one run.
- A free eye does draw people indoors now; ADR 0121 says it does not.
- A match joined late no longer hisses with every fire the water put out before it (a replay
  sought to a late moment too).
- She is dressed twice where the menu offers another ship: the black stays up for it.
- The takes of one config must not bake it at once (`Shared` panics): the first is made alone.
