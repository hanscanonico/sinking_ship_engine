# 0136 — A debug view of the frame's buffers

Status: accepted (2026-12-13)

Summary: A debug view of the frame's buffers: `DebugView` (`scene`, `stops`, `depth`, `normals`, `roughness`, `occlusion`, `bent`, `reflections`, `bounce`, `contact`, `motion`, `reactive`, `sea_mask`, `local`, `bloom`, `grid` of them all) drawn in the tonemap's place by `debug_view.wgsl`, made on first use; `--view NAME`, a playtest's `view NAME` and F3 in a dev build, each named by the overlay with the HUD left off

## Context

Finding a graphics glitch meant guessing which pass made it, then editing a shader to output
one buffer, rebuilding, and shooting again. The black patches on mirrors (PR #143) were found
that way, by turning specular occlusion off by hand. The renderer had no way to show what its
passes wrote.

## Decision

1. `shoal_render::DebugView` names what the window shows in place of the tonemapped frame:
   `scene` (the HDR target through a plain curve), `stops` (its light in stops from middle
   grey, false-coloured from -8 to +8), `depth`, `normals`, `roughness`, `occlusion`, `bent`,
   `reflections`, `bounce`, `contact`, `motion`, `reactive`, `sea_mask`, `local`, `bloom`, and
   `grid`, which tiles all of them at once. `Renderer::debug_view` is read every frame, like
   `antialias`.
2. A view takes the tonemap's place at the end of the tail (`debug_view.wgsl`): TAA, the
   exposure meter and bloom still run, so the buffers are those of the frame as drawn, and
   FXAA does not run. Its pipeline is made the first time a view is asked for, and its bind
   group each frame (the sources are rebuilt on resize), so a frame with the view off pays
   nothing for it.
3. The game takes a view from `--view NAME` (the window and `--shot`), from a playtest's
   `view NAME`, and from F3, which cycles through the views in a dev build unless the player
   has bound F3. The overlay names each view (each tile in the grid) and leaves off the
   match's HUD and the fps counter while a view is up. A build without `dev` has none of
   this.

## Consequences

- A suspected glitch is a single shot: `last_one_dry --shot a.png --view grid` or a playtest
  `view grid; shot a.png`. The night's darkness, for instance, reads directly as the deck
  about five stops under middle grey.
- The depth, normals and motion views show the prepass: the sea, drawn later, is not in
  them (it reads as sky, or as magenta for no motion).
- The shader numbers the views by `DebugView::ALL`'s order; a test holds the two together,
  and another validates the shader with naga.
