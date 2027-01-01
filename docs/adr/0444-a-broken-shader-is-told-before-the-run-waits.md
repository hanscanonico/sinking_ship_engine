# 0444 — A broken shader is told before the run waits

Status: accepted (2026-12-24); extended by 0648

Summary: A scripted run of the game reads and validates every shader file first (`shoal_render::broken_shaders`, naga, 0.3 s), before it waits for a place on the GPU, and ends with exit 1 telling the file, its own line and what is wrong; the renderer, minutes later, names neither

Changes: extends 0061 (each line of a module knows its file), 0313 (what comes before the wait)

## Context

A slip in a `.wgsl` file is a string to cargo: the build passes, and the game finds it as the renderer
makes that pass. By then the run has waited for a place (ADR 0313, 0346) and loaded the ship, or
filmed to the first shot that draws the pass. wgpu then says "Shader 'lens' parsing error. Concrete
error is available via `get_compilation_info`": no line, no word at fault. The settings' folder
holds 21 such crash reports from eight days, in about ten bouts; the last cost the intro session
seven minutes.

`every_file_resolves_and_validates` finds the same, for whoever runs it before the game.

## Decision

1. A scripted run (a playtest, stills, a film, `--frames`) calls `broken_shaders` before
   `gpu_lock::take`: every file, its imports put in, parsed and validated by naga as wgpu does.
   One at fault ends the run, exit 1.
2. Each line of a module put together keeps the file and line it comes from, so the place told is
   the file's own (`common.wgsl:26`); the text shown under it numbers the module's lines.
   A fault in a file many import is told once.
3. A game played by hand does not check: what is shipped has passed the test, which now calls the
   same function.
4. naga is a dependency of `shoal_render`, not of its tests alone; wgpu holds it already.

## Consequences

- A word broken on purpose in `common.wgsl`: the run ended 0.6 s after it was started, naming the
  line and the word.
- Every scripted run starts 0.3 s later.
- The game's material extension (ADR 0066) is checked in its default form only, and what a pipeline
  asks of a shader (bindings, entry points) not at all: those still come from the renderer.
