# 0464 — A match's ice wears the film's picture of broken ice

Status: accepted (2026-12-24)

Summary: a match's berg and growlers wear `textures/broken_ice` as the film's iceberg does (`sinking/broken_ice.rs`): each facet laid from the side its own normal shows, the picture 2.5 times as large on a berg and its rows bent (`strayed`); a mesh whose corners tell of their whole face is dressed after its levels are made (`MeshLevels::dressed`)

Changes: extends 0031 (the carved berg), revises 0049 (a match's ice was its paint alone), extends 0433 (its picture laid from two sides), extends 0051 (levels of a mesh)

## Context

The film's iceberg (ADR 0407, 0433) wears a picture of broken ice; a match's, carved finer at load
(ADR 0031), had its paint and nothing else, and read as blue plastic from her decks. The film's own
mesh is 150,000 triangles with one level: only its picture is worth bringing over.

Laid on the carved berg as it is on the film's, it failed three ways: its 6 m showed as a grid on
broad flat cliffs; the way a place looks, smoothed over its neighbours, laid facets beside a ridge
from a side they hardly show; and thin dark lines ran over every coarser level, whose faces join
corners laid from different sides, so that tangent w, which tells how the picture lies, swept
through every other way inside one triangle.

## Decision

- **One module for both** (`sinking/broken_ice.rs`, the film's `intro/ice.rs` moved): `creased` for a
  modelled berg, `levelled` for a carved one, which keeps the curves its carving told.
- **A facet is laid by its corners' own normals**, not by smoothed ones: its edges are hard anyway.
- **Which way round a picture lies is told of the whole face**, for the film's berg too.
- **The picture is larger and bent**: 15 m across on a berg, 4 m on a growler, laid from places that
  stray by 1.6 m in waves of some 25 to 45 m.
- **Levels first, corners after.** `MeshLevels::dressed` simplifies the bare mesh, then has the
  corners of every level's faces made again. A mesh whose corners tell something only the whole face
  agrees on goes this way.
- **Off the frame**: carved, simplified, laid and its pictures read on the berg's own task; uploaded
  a picture a frame, then the meshes.

## Consequences

- A match holds three more pictures of 2048 (BC7 and BC5, 17 MB on the GPU), freed with it.
- A lit pixel of a match's ice reads three textures twice, as the film's does: with a berg over some
  two fifths of a frame of 1920x1080 her drawn things take 1.31 ms of an RTX 5070 laptop's GPU where
  they took 1.04 (`ice_shots frames=190 only=berg_fills`, three runs each in turn, 0.99 to 1.08 against 1.30 to 1.32; other
  sessions were open on the machine).
- `examples/ice_shots.rs` draws any of the three bergs (`berg=`), near and far, and `plain` without
  the picture, to hold the two side by side.
- What a match's berg is shaped like is unchanged: the film's split blocks stay the film's.
