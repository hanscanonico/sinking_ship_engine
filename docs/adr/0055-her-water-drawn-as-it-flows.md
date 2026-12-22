# 0055 — Her water drawn as it flows: a flow map, the sim's currents and pours that land

Status: accepted (2026-12-09); revised by 0077, 0159, 0169, 0172

Summary: Her water drawn as it flows: a flow map, the sim's currents and pours that land

Changes: replaces 0028's (and 0016's) opaque pours; revises 0028 item 2's order

## Context

The owner saw the water inside her as "Minecraft water". The flat sheet of each flooded cell
rippled in place, the same way in every room, whatever came in. A pour through a hatch or a
stairwell was an opaque pale slab, and where it landed lay a flat white plate. The sim already
knows how her water moves: `Currents::at` gives the water drawn in toward an opening and the
jet thrown out of one (Q / (π r h); u0·min(1, √(5b/d))), and the pours give the water falling
through a floor and how fast. None of it reached the drawing.

## Decision

1. **A flow map on the water's face** (`clear.wgsl`). The vertex tangent carries the flow: its
   xyz is the direction across her (never zero: the vertex shader normalises it), its `w` the
   speed in m/s. The ripples are sampled twice, each copy carried downstream for
   `FLOW_PERIOD` (1.6 s) and blended with triangle weights so neither copy is seen to reset.
   Faster water has shorter, steeper ripples. Still water (w = 0) keeps the old ripples to the
   pixel.
2. **What the water is, in its material** (`Flow` in `Water`, `shoal_render`): `Still`, a
   `Body` (whitewater half covers it at `foam` m/s), a `Sheet` (a falling sheet `thick` metres
   through, its ripples streaked down its tangent, its edges ragged) and `Froth` (whitewater
   only; `round` fades it out at its uv's round). It travels as a fourth see-through vec4,
   `see_flow`. Whitewater is lacy patches, broken into finer lace by a second noise. Finer than
   a few pixels it is seen as how much it covers in all.
3. **Her flow, from the sim, in the drawing** (`drawing::water_flow`, presentation only). A
   piece's `WaterFlow` asks its own `Currents`, built like the sim's from her damage and
   failing openings. To that it adds what the sim leaves out: the water a pour lands spreading
   out from where it lands, Q / (2π r h), never faster than it falls in, nothing past 6 m. A
   cell's flow is asked on a 0.5 m grid, each point averaged 1 2 1 with its neighbours (the
   sim's jet stops dead at its half-width; water does not), and read between the points.
   Asking is dear, so a cell's grid is made afresh one build in 8 (`FLOW_EVERY`). A flowing
   cell's sheet is cut into 0.5 m pieces so the flow varies across it.
4. **Pours as water** (`inner_pours`, `water_look`). A fall is a `Sheet`, carried down at
   √(2 g h), bent out by its throw. Where it lands lies a 5×5 patch of `Froth` that spreads out,
   still at its middle, fastest a third of the way out, slowing to nothing at its round.
5. **Froth over the water.** The see-through pass sorts what lies over other water (froth)
   after the rest, then far to near as before (ADR 0028). Otherwise the water's sheet,
   larger and so further by its middle, could be drawn over it.
6. **`Currents::ready_for` returns at once for the pose it readied last**, before comparing its
   passages' names. The answers are the same; the drawing asks at many points per pose.

## Consequences

- A build of her water (on its own thread) takes about 11 ms at the median on a sinking
  Titanic, against about 5 ms still: the water is drawn a build or two behind the frame, as
  before.
- The flow drawn lags the sim's by up to 8 builds in a cell.
- The 17 fixed looks are unchanged: none shows water inside her. `game/client/examples/water_shots.rs`
  draws a test room (a jet through a door, two falls through a hatch, one thrown through the
  door), old or new: `cargo run --release -p last_one_dry --example water_shots -- OUT [old]`.
- A sheet before the open sky shows what is drawn behind it unbent, as glass does: the sky is
  not in the scene's copy.
