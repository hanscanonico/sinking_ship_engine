# 0401 — Spray is lit at its corners, and great water smears along its own run

Status: accepted (2026-12-23); revised by 0430

Summary: intro film smooth in real time: sprites in one draw (eight pictures bound together, an order buffer), mist lit at its card's corners and middle in the vertex stage, a drop's glints from its two strongest lamps, only the nearest faces of simulated water shaded (`fs_front`, a depth of their own), its frames unpacked ahead on a task; simulated water writes its own motion, for TAA (`runs_by_itself`) and the shutter

Changes: revises 0011 (a draw for all pictures, lamps a corner), revises 0028 (simulated water writes a depth), revises 0037 (the reactive mask holds two shares, the see-through pass writes motion), extends 0316 (the veil's slopes are baked), extends 0398

## Context

The film of ADR 0398 looked right as filmed frame by frame and stuttered as a player sees it: on
an RTX 5070 laptop at 1920x1080 its great splash took 40 to 100 ms a frame and its flooded rooms
30 to 44 ms of the GPU, 133 frames of it over 50 ms. Played so, the spray had also stopped being
the costly part one would guess: it was how often the same light was worked out.

And its water read as crumpled foil at some stills. The shutter smeared the picture by the motion
of what stood behind the water, for only the prepass wrote any: a bore at 15 m/s was cut sharp.

## Decision

1. **Every sprite of a frame is one draw.** Eight pictures are bound together and a card names its
   own (`kind.w`); the order farthest first is a list of numbers beside the cards, so sorting moves
   4 bytes a card. A ninth picture starts another draw. Sorted back to front the splash changed
   picture at almost every card, a draw each: recording them took 31 to 67 ms a frame.
2. **A card's lamps are told at its corners and its middle**, shadows and all, in the vertex stage,
   and blended over it by how near its middle a pixel is. Mist has no finer light than that. A drop
   keeps the two lamps that tell most on it, for its glints, and the sum of the rest. The lamps'
   lists, grid and atlas are therefore bound to the vertex stage too.
3. **Only the nearest of simulated water is shaded.** Its faces lie up to twenty deep, one behind
   another and nearly whole: `fs_front` lays the depth of those that are surely whole (not a face
   that may fray, nor one thinning out into the sea) into a copy of the depth, made when such water
   is first drawn, and the pass is tested against that. The sprites are tested against the scene's
   own depth as before: mist hangs over water and through it.
4. **Simulated water writes its own motion**, from the speed at its corners: over what lay behind
   it, by how much it covers. The reactive mask holds a second share, what moves by itself: there
   TAA follows the water back to where it was (`FOLLOWED`) rather than drop its history, and the
   shutter smears a pixel of water only by other water, so an edge of it does not drag her hull.
5. **Its frames are unpacked before they are due**, the next on a task while this one is shown, and
   its drops are found by when they are thrown: in time order, the span that can still be in the
   air is searched, not all of them.
6. **The foam's veil brings its slopes** (`foam_veil.rs`: two more bytes a texel), where the shader
   took four more samples of it.

## Consequences

- At 1920x1080 on that laptop, played alone, the flooded rooms take 15 to 28 ms of the GPU a frame
  where they took 26 to 44, and the crash 9 to 15; no frame of the rooms or of the climax takes
  over 31 ms but the first of a shot (up to 56). Mist's own cost fell from 11.7 ms to 1.6 in the
  stokehold, the corridor's water from 22 ms to 7 with its mist.
- A shot of thrown water in a match gains the same: it is the same pass and the same sprites.
- A card several metres wide right under a lamp shows a broader glow than it would by the pixel.
- What lies between two faces of simulated water, glass say, is not seen: nothing does today.
- Simulated water costs a depth copy a frame and, once drawn, a depth target more.
