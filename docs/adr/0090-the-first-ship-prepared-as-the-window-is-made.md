# 0090 — The first ship prepared as the window is made

Status: accepted (2026-12-11)

Summary: The first ship prepared as the window is made: the flow made before the window, her drawing's CPU half begun there (`Her::prepare_ahead`, the Titanic shown a second sooner), and one fleet, the menu's ships the flow's kept ones, so a ship's file is read once

Changes: revises 0060 (her drawing's task begun before there is a renderer; the flow made before the window)

## Context

The game's start is a window and its renderer (3.4 to 3.7 s on the laptop: every pipeline
compiled by DXC, one at a time), then `Play::init`: the flow made, the first ship's config,
her drawing prepared on a task (ADR 0060), sewn, shown. The task asks nothing of the
renderer but what it makes of a mesh's indices (`LodMaking`, two switches of its config),
yet it began only once there was one. So did the flow, which reads no more than data and
settings.

Three things were read or done later, or more often, than they had to be:

- **Her drawing's CPU half** began after the renderer: 1.2 s for the Titanic, 0.12 s for the
  steamer, the ship shown that much later.
- **The Titanic's file** (4.6 MB, 150 to 190 ms) was read up to three times: by
  `config_argued` before the window, whatever ship the menu then showed; by the menu, which
  reads every ship of the fleet to list her seats; and by the first match or menu's ship made
  of her, on the window's thread (a frame of 190 ms as she was picked).
- The menu's ships and the flow's (`Flow::fleet`, ADR 0088) were two sets.

## Decision

1. **The flow is made before the window** (`flow_begun` in `game/client/src/lib.rs`), and
   with it what the run starts with (`Start::first`: a replay, the match argued or the menu's
   ship), performed in `Play::init` as before. A shot has no flow, as before.
2. **The first ship's drawing is begun there** (`Her::prepare_ahead`, on the config
   `Effect::shown` names), with `RendererConfig::lod_making()`: what the renderer about to be
   made gives its meshes. `Her::dress` finds her being prepared; a `MeshLevels` made for
   another making than the renderer's is made again as it is uploaded (ADR 0085), so a
   mismatch costs time, not a wrong mesh. Her paints are uploaded before the pending ship is
   looked at (`load_once` first), as one prepared ahead is sewn with them.
3. **One fleet**: the menu reads its ships through the flow's kept ones
   (`MatchChoices::layout`, now public; `MainMenu::new` over the choices it is given, the
   fleet's own files where they name fixtures), and the match argued is made over them
   (`Flow::config_over`). A ship's file is read once in a run.
4. In the menu's start the config is the menu's ship's, not the Titanic's argued by default.

## Consequences

Measured on the laptop, release, three runs each in turn (the same seed):

| | before | after |
|---|---|---|
| Titanic argued: her drawing shown | 6.17–6.29 s | 5.17–5.40 s |
| Titanic argued: match made | 6.40–6.60 s | 6.36–6.57 s |
| Steamer, the menu's first ship: shown | 4.61 s | 4.52 s |
| Config before the window (Titanic) | 0.19 s | 0.16 s (the flow with it) |
| Titanic picked on the menu: the frame that makes her config | 190 ms more | none |

- A player whose menu opens on the Titanic sees her about a second sooner; on a small ship
  a tenth.
- The renderer is made 0.1 to 0.3 s later while the Titanic is prepared beside it (4.55–4.79
  against 4.33–4.48 s): her task's threads take the cores the driver compiles on. The match
  argued is no sooner: it is made after the renderer, 1.8 s on the Titanic, and bounds that
  start. Beginning it before the window too is not done (a developer's start only).
- A replay argued that does not read, or data that does not, ends the run before a window
  is shown.
- Not done: the fleet's files read side by side (the menu's 160 ms, most of it the
  Titanic's), a faster read of her file, the renderer's own 3.5 s.
