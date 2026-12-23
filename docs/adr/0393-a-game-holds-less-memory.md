# 0393 — The GPU's memory in small blocks, and what goes up to it in portions

Status: accepted (2026-12-23)

Summary: A Titanic takes 4.7 GB at most, not 5.9, and 4.5 while playing, not 5.2: wgpu's blocks are 4 to 64 MB (`MemoryHints::MemoryUsage`) in place of 64 to 256, and meshes and textures added are sent to the GPU each 64 MB (`Renderer::staged`), not a whole ship at once; frames as fast

Changes: extends 0346 (its figures measured again; the room asked for stays)

## Context

Two or three games run beside each other on the laptop, with the sessions' builds, tests and
rust-analyzers; Claude Code stops their jobs when memory is short (ADR 0346), twice this morning.
What Windows counts for a game holds its GPU memory too, and two thirds of a Titanic's was that:

- wgpu takes GPU memory by blocks, of 128 to 256 MB by default (64 to 128 for what the processor
  writes), and gives one back only when nothing is left in it. After her loading, 3.6 GB were
  held in 19 blocks and 2.55 used.
- The queue keeps a copy of all it is given until the next submission is done. A ship's meshes and
  textures go up in one frame: 1.4 GB of copies, on top of the ship's own.

## Decision

1. The device is asked for with `MemoryHints::MemoryUsage`: blocks of 8 to 64 MB, 4 to 32 for what
   the processor writes. 3.0 GB held, for the same 2.55 used.
2. The renderer counts the bytes of the meshes and textures it adds. Each 64 MB it submits, which
   sends the copies made so far, after waiting for the portion before; so two portions at most are
   held. A frame in play adds far less, and never comes to it.
3. ADR 0346's room for a run stays 6.5 GB for the Titanic and 3.5 for another ship: what is saved
   is left to the sessions' other work, not given to one more game.

## Consequences

Measured on the RTX laptop, the Titanic at 1600 x 900, 12 s into a match of one seed:

| | at most | playing |
|---|---|---|
| before | 5.7 to 5.95 GB | 5.2 GB |
| small blocks alone | 5.6 to 5.7 GB | 4.7 GB |
| portions alone | 4.9 GB | 4.8 GB |
| both | 4.6 to 4.7 GB | 4.5 GB |

- The steamer takes 2.75 GB at most, where ADR 0346 had 3.1 to 3.3.
- Alone on the GPU, a frame's median was 14.3, 14.3, 15.3 and 13.9 ms with the small blocks, 14.3
  and 15.3 with the large.
- What is left is mostly the ship: 1.0 GB of vertices at 52 bytes each, 0.3 of indices, 0.45 of
  textures, and 1.2 GB on the processor's side.
