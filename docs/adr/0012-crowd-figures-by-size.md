# 0012 — A crowd's figures drawn by how large they stand

Status: accepted (2026-12-06)

Summary: A crowd's figures drawn by how large they stand

## Context

A 128-seat crowd (ADR 0006) drew every figure whole and posed every one each frame: 1.7 ms of
CPU posing a frame and 4.4–5.4 M triangles. Unity drew each figure in a `LODGroup`: whole while it
stood taller than 0.22 of the window's height (`SeatFigure.FarAt`, about 6 m at 60°), in its
thinned meshes (`PART_LOD1`) under that, and never culled one.

## Decision

- `drawing::figure_detail` picks each figure's detail from the eye: whole over `FAR_AT`, thinned
  under it (each worn part's `_LOD1`, or the part itself where it has none: a cap, a hat). Each
  line holds 10% either side, so a figure on it does not flicker.
- A figure whose 1.3 m ball is outside a cone round the view is not drawn or posed, unless within
  6 m, when it is drawn thinned for its shadow. One under 0.005 of the window's height (a few
  pixels) is not drawn either.
- A thinned figure is posed anew every 2nd frame (every 4th under 0.06 of the window's height,
  or out of view), the seats taking turns; between, its last palette is drawn at its new place.
  `SeatFigures::show` still runs for every seat every frame, so clips and turns go on.
- The posing (`people::Crowd`) holds no GPU handle, so it is measured in a CPU bench
  (`people::tests::crowd_posing_bench`).

## Consequences

- 128 seats: posing 1.69 ms → 0.72 ms (eye at the crowd's end, 125 drawn, 1.73 M triangles) or
  0.56 ms (eye amid it, 61 drawn, 0.86 M triangles).
- A figure behind the eye beyond 6 m casts no shadow into the view.
- `People::draw_seen` takes the camera; `People::draw` without one draws every figure whole.
