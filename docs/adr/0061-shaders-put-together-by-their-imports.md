# 0061 — Her shaders put together by their imports

Status: accepted (2026-12-09); revised by 0066; extended by 0444, 0648

Summary: Her shaders put together by their imports

## Context

The renderer's WGSL modules were joined in Rust: `pbr_source()` concatenated 13 files, `shader()`
put `common.wgsl` before any body, and the sea, the fog, the sprites, the screen passes and TAA
each joined their own lists. `tests/shaders.rs` held a third copy of every list. Code was copied
between files instead: the fullscreen triangle's vertex stage (seven times, and once more inline
in Rust), `face_dir`, `struct Instance` with its binding, the sun's shadow-map bindings. Some
files leaned on declarations of the files they were joined to (`lights.wgsl` read pbr.wgsl's
`shadow_sampler`; `shading_models.wgsl` and `lights.wgsl` read each other).

## Decision

1. **A file names what it uses**: a line `#import name` (a file of `src/shaders`, without
   `.wgsl`). `wgsl::compose` puts that file's text where the line stands, its own imports put in
   the same way, the first time only; later imports of it are dropped. A missing file or a circle
   of imports is an error naming the importer or the chain. `crate::shader(device, label, name)`
   makes the module whose root is `name`; Rust joins no shader text any more.
2. **Resolved at load**, from a table of `include_str!`s (`wgsl::FILES`): microseconds, no build
   script, the text handed to wgpu as WGSL as before, so the DX12 path (naga to HLSL to DXC, ADR
   0053) is unchanged.
3. **Shared code lives once**: `fullscreen.wgsl` (`vs_full`, `vs_full_uv`), `cube_face.wgsl`,
   `instances.wgsl`, `shadow_map.wgsl`, `material.wgsl`, `probe.wgsl`, `lit.wgsl` (the GGX
   pieces, the terminator, the blue noise), `plated.wgsl` (what plating, livery and ice share),
   `tile_clear.wgsl` (the Rust inline shader). The circles are gone with them.
4. **Each compiled shader is the one before, byte for byte.** naga orders a module's
   declarations by first use from the top of its text, and DXC's output follows that order (a
   resource declared elsewhere renumbers the resources). So imports stand where the text they
   replace stood: `pbr.wgsl` imports its parts after its own stages, `lights.wgsl` the sun's
   cascades after its own bindings. Checked on the CPU by compiling every entry point of every
   module before and after through naga's HLSL and DXC: 66 of 68 give the same DXIL. FXAA's two
   differ: it now takes the shared stage with `uv`, an interpolant its fragment stage ignores.
5. **Tests** (`wgsl.rs`): every file, as a root, resolves, parses and validates; every file in
   the folder is listed; no import is unused (the importer names something the imported file
   declares itself, or the import brings stages; `PLACED` lists the one kept for order).

## Evaluated, not done

- **naga_oil** composes in naga's IR with `#define_import_path` and per-item imports, mangling
  names. Its 0.23 needs naga 30 and wgpu 30 (we are on 31), it would rewrite every file's
  imports, and its own IR merge orders the module differently, so no shader would compile the
  same. The in-house resolver is about 100 lines and keeps WGSL text.
- **Shader defs leaving livery and ice out of the people's shader.** The skinned pipeline runs
  pbr.wgsl's fragment stage, whose HLSL matches the lit pass's (naga's writer; the registers
  follow groups 0 and 1, which both layouts share), so wgpu's DX12 shader cache, keyed by the
  HLSL, should compile it once. Without livery and ice it would be a shader of
  its own: one more DXC compile of about 1.1 s at start (1.4 s with both, measured on the CPU),
  against naga's 12 ms to parse the module. Not a win; no defs.
- The probe filter's triangle (mirrored, `uv` the other way up) and the tile clear's (at depth
  1) are not the shared stage: folding them would change what they compute.
