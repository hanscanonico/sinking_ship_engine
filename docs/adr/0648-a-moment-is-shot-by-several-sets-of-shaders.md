# 0648 — A moment is shot by several sets of shaders in one run

Status: accepted (2027-01-01)

Summary: `--shaders old=DIR,new=DIR` beside `--drive`: each `shot` of a script is taken by each folder's `.wgsl` files too, of the same moment of the same run (`Renderer::shader_set`, `capture_by`), so a change to a shader is tried and judged with no build and no second film; what a folder changes that a set does not make again (waves, wakes, TAA, the tonemap) is told as `NOT SHOWN`

Changes: extends 0061 (a file read in another's place), 0318 (what a change is judged by), 0444 (each folder's files checked before the wait)

## Context

The water is tried by eye: a shader is changed, built, filmed on two to six ships, looked at, and
changed again; then a blind review holds the new films to main's. One session's transcript, 21
hours to 2027-01-01, holds 5.8 hours of waiting for films, 3.4 of them in commands that built
first. Each run films one build, and plays the match to the moment again to do it.

What the reviewers are shown is single frames (`fore:6`), not clips. And two films are not always
in step: a review was thrown away for pairs that were not of one moment.

## Decision

1. **A set of shaders is a folder of `.wgsl` files**, each read in the place of the built-in file
   of its name; those it lacks are the built-in ones. `--shaders` names as many as are wanted.
2. **A `shot` is taken by each set, then by the build**, with nothing stepped between: a still is
   the same whatever was drawn before it (ADR 0037). Each finds the exposure as the moment had it.
   The pictures lie side by side: `a.old.png`, `a.new.png`, `a.png`.
3. **A set makes again what draws the scene**: lit surfaces, the people, what is seen through, the
   sea, the view in water, the sky, the shadows, the sprites. What steps from frame to frame, and
   what comes after the scene, stays the build's; a folder that changes such a module, comments
   aside, is told of by name on the run's output: a change not shown must not read as no change.
4. Sets hold no overlay: a script says `hud off`.
5. What shaders a pass is made from is given to it (`wgsl::Sources`), not read from a global. The
   modules are made in `shader_module`, apart from the pipelines, which the sea's pass would
   otherwise need in a circle (ADR 0580).

## Consequences

- One constant of `under_sea.wgsl` changed, in a folder and in a build: six views at dusk are
  within 1 of 255 of each other, where the build without it is up to 55 away. A folder of the
  build's own files is within 1 of the build.
- Six views by three sets of shaders, 18 pictures: 27 s from start to end, beside another
  session's run. Six clips of one build took 19 s in the same place, and each build tried needed a
  build and a run of its own.
- A set first made waits for the compiler: 1 s for a file one pass reads, 10 s for one that many
  import (`sea_contact`). It is kept (ADR 0334): 0.25 s from then on.
- A shader that reads what only new Rust gives it must still be built, and so must her livery,
  which is the game's.
- How a change moves, blinks or smears is not in a still: what is chosen is filmed once, as a
  draft, before it is merged.
