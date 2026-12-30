# 0031 — The berg carved at load, and its ice drawn in the fragment stage

Status: accepted (2026-12-06); superseded in part by 0049; revised by 0611

Summary: The berg carved at load, and its ice drawn in the fragment stage

## Context

The iceberg she strikes and its growlers (`iceberg`, `iceberg_planner`) are drawn from the
models of tools/models/icebergs.py: some 2,900 faces a berg and 450–500 a growler, smooth
normals over rounded shapes, in one plain pale blue-white (0.78, 0.86, 0.92, roughness 0.45).
They read as a white plastic lump and soap bars. A North Atlantic berg is faceted and fractured
with sharp edges; rough granular snow on what faces up, glassy blue-white on its weathered
faces, deep blue in its cracks; wet, darker and smooth at the waterline, with a notch the waves
wear into it; and light coming through its thin edges blue-green.

## Decision

1. **Carved once, on the CPU, on a thread of its own** (`drawing::ice_carving`, started by
   `Iceberg::make`, which the client runs on the match thread in `SinkingPlan::of`; some 150–250 ms
   for a berg, 5 ms a growler). `make` only plans it (some 8 ms) and hands the carving to a
   thread ("berg ice"); the window uploads the meshes once `carved()` holds and draws nothing of
   the berg till then, and a shot waits for them (`SinkingView::settling`). Deterministic: the
   match's seed, streams "berg ice" and "growler ice N"; when it is done changes only when it
   is first drawn.
   - **Cut finer where seen**: every edge longer than 2.2 % of the berg's height (5 % on a
     growler; half that within 6 % of its height of the sea) is split at its middle, for both its
     faces, so nothing cracks open; faces deeper than a quarter of its height under the sea are
     left as modelled. Longest edges first, up to 88 % of 54,000 faces a berg and 2,400 a
     growler (`CUT_ROOM` is kept for the fracture planes' own splits).
   - **Sliced by fracture planes**, up to 56 (7 on a growler), each struck at a face seen
     (picked by area), leaning off it, 1.25–5 % of the height under it. A plane is a real slice:
     what lies beyond it and is joined to where it was struck (a flood over the welded mesh) is
     laid flat on it; each edge crossing the plane is split where it crosses, or, crossing
     within 20 % of its corner short of the plane, that corner is laid on the plane too, so no
     sliver is left along the ridge. Each facet is flat, its normal the plane's, and meets the
     surface round it along a straight ridge. A plane is put aside (and tried at half the depth,
     up to 4 times; up to 10 strikes a cut) if what it lays flat would reach the spur's blade,
     come nearer her, overhang it (a normal under 0.6 along it), lie deeper than 2.5 cuts or
     further than 35 % of the height round its point, be a ring round a hollow (its points less
     its edges plus its faces not 1: a ring laid flat would leave the hollow a dish in it), or
     cut past the budget.
   - **Then carved inward only**, along its normals spread over their neighbours (`SOFTEN`):
     down 5 crevasses from its top; into a notch at the waterline on its upright faces (no
     steeper than `NOTCH_STEEP`); and roughened by value noise, faded out round the facets so
     they stay flat. No point goes in further than a quarter of the radius its normals turn round
     there (`BEND`), past which an offset surface folds over itself. Inward only, the drawn berg
     never reaches further toward her than its shape, and the spur's blade, and what stands
     within 12 % of its height of it, are left as the planner has them (tested).
   - **No stepped rims, folds or slivers** (tested over every ship's berg and growlers): faces
     above the sea whose neighbour turns more than 100° from them stay under 0.5 % (a growler
     1 %), and faces thinner than 0.05 (twice their area over their longest edge squared) under
     0.75 % (a growler 4 %). The first carving cut each plane's reach off at a radius, with a cap
     on depth: its rim stood as a cliff stepped at the mesh's resolution, a bowl ringed with
     terraces that read as a doughnut from afar (about 2,600 folds and 1,100 slivers a berg;
     now about 50–80 and 110–140, against 17 and 15 on the model's 2,900 faces).
   - **Each corner's curve** (−1 deep in a crease, a crevasse or a vein of clear ice; 1 a thin
     sharp edge) from how its neighbours stand off its plane, spread over them, rides in its
     tangent's w as 2 + curve. Faces are drawn flat across a facet and smooth where they meet at
     under 25°. `uv` is the corner's place in metres on the axis plane its face lies nearest.
2. **Its ice is worked out per fragment** beside ADR 0026's plating: `MaterialDesc::ice:
   Option<Ice>` (shoal_render) rides in plating's three `vec4`s, its grain negated so a negative
   first number means ice (no plate's strake is). `ice.wgsl` (appended after plating.wgsl,
   `pbr_source`) gives the same `Plated` as plating does — a slope for the normal, a tone, a mix
   toward a second colour (`deep`), roughness and occlusion — and one more term, `glow`, added
   to the light leaving it. pbr.wgsl calls `detail_at` instead of `plating_at` and adds the glow:
   two lines. The bitangent pbr.wgsl builds is n × t times the tangent's w, so `ice_at` divides
   the slope along v by it (a mesh in ice has no normal map).
   - **Snow** on faces looking up: three octaves of grain bumps (`grain` metres and finer, each
     faded as a pixel outgrows it, rougher instead), speckled, roughness about 0.85.
   - **Bare ice** on steep and overhanging faces: smoother (about 0.4), blue-white, streaked.
   - **Creases** toward `deep` by `blue`, shaded.
   - **Wet** up to `band` metres over the sea (world y = 0), its top ragged: darker, bluer,
     smooth (about 0.1), its grain gone.
   - **Light through it**: wrapped past its terminator, and the sun seen through it toward the
     eye, blue-green, most through thin edges and down crevasses, less through snow; dimmed
     under clouds, not by the shadow map (its own body would shadow every face it shines out of).
3. **Physical albedo**: fresh snow 0.84–0.9 linear (`ICE_WHITE`), going to `ICE_DEEP` (0.03,
   0.22, 0.45) in creases.

Tuning, all named: the shape in `drawing::ice_carving` (`BERG_EDGE`, `BERG_TRIANGLES`,
`BERG_CUTS`, `CUT_DEPTH`, `CUT_LEAN`, `CUT_MOST`, `CUT_REACH`, `CUT_STEEPEST`, `CUT_TRIES`,
`CROSS_SNAP`, `CUT_ROOM`, `CRACKS`, `CRACK_DEPTH`, `NOTCH`, `NOTCH_HALF`, `NOTCH_STEEP`, `SOFTEN`,
`BEND`, `ROUGH`, `VEINS`, `CURVE_FULL`, `CRACK_BLUE`, `CREASE_DEG` …), the paint's
strengths there too (`ICE_GRAIN`, `ICE_RELIEF`, `ICE_BLUE`, `ICE_GLAZE`, `ICE_BAND`, `ICE_WET`,
`ICE_THROUGH`, `ICE_SNOW`, `ICE_DEEP`, `ICE_WHITE`, `ICE_ROUGHNESS`), made into the material by
the client (`sinking::gpu::ice_look`); the colour light comes through in and how it gathers in
ice.wgsl (`ICE_THROUGH`, `ICE_WRAP`, `ICE_GATHER`).

## Consequences

- Cost on the GPU: one more uniform branch on every PBR fragment (`detail_at`); on the berg's
  and growlers' few draws three value noises with gradients, two plain ones and a `pow`. The
  material uniform is unchanged in size.
- Memory: a berg of 54,000 faces drawn flat, three corners a face, some 8 MB of vertices; each
  growler under 0.3 MB. Its shadow is drawn from the same faces.
- The berg is carved on a thread of its own, started at the match's first step (with the rest of
  `SinkingPlan`): no step waits for it (carved there, it made the first step 288 ms, against
  37 ms without it). It is not drawn for the first fifth of a second or so of a match (longer
  on a busy machine). Its meshes are uploaded in one frame on the window thread once carved.
- The kit's `Finish::Ice` (kit.rs's plain look, for a part painted ice) is not this paint.
- The looks' baseline (`tools/looks.py`) changes wherever the berg is seen (`titanic-crowd`).
