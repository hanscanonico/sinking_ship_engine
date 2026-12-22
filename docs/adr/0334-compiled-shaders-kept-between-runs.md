# 0334 — Compiled shaders kept between runs

Status: accepted (2026-12-22); revises 0093, extends 0053

Summary: Compiled shaders kept between runs under DX12, in `%APPDATA%\LastOneDry\shaders`, shared by every worktree: the executable stands in for `dxcompiler.dll` (`shoal_render::shaders_kept`) and calls DXC only for a shader not on disk (the tug's shot 3 to 4.5 s against 9 to 22 on a busy machine); pipelines compiled side by side on DX12 too

Changes: revises 0093 (DX12 in turn), extends 0053

## Context

Under DX12 every start compiles its 80 or so shaders again: wgpu keeps them in memory only, and
its DX12 backend has no cache to give (ADR 0093). On the quiet laptop that was 2 to 4 s. Beside
other sessions' builds and soaks it is 7 to 15 s of a start, and starts are many: `tools/looks.py`
makes 19, and the sessions run it 20 to 65 times on most days, beside some 80 to 360 starts of
their own. A Titanic shot taken on 2026-12-22 spent 26 s of its 40 between its config and her
model.

wgpu takes DXC as the path of a DLL to load, and asks it for `DxcCreateInstance`.

## Decision

1. **The executable stands in for `dxcompiler.dll`** (`shoal_render::shaders_kept`). It exports a
   `DxcCreateInstance` of its own, and wgpu is given the executable's path. The compiler made there
   looks for the shader on disk, and only when it is not there calls DXC's (`vendor/dxc`, ADR 0053).
   When the export or the DLL is not found, wgpu is given the DLL as before.
2. **A shader is found by all its compile depends on**: 128 bits of hash over the compiler's version
   and size, the HLSL and every argument. A changed shader is another file, so nothing is ever
   out of date. A file holds its own checksum, and one cut short or altered is compiled again. What
   is compiled with an error, a warning or an include is not kept.
3. **In `%APPDATA%\LastOneDry\shaders`**, so that every worktree and every build shares them:
   1.3 MB for one version of the shaders. Those unused for 30 days go at the next start.
   `last_one_dry::keep_shaders` asks for it, in the game and in the examples that take pictures;
   the tests keep nothing.
4. **Side by side on DX12 too** (revises ADR 0093, decision 2): each compile here has a DXC compiler
   of its own, which is what DXC asks of threads. `SHOAL_COMPILE_BESIDE=0` still puts them in turn.

Not chosen: wgpu-hal copied into the repository and patched (55,000 lines, to be done again at
each new wgpu), or Vulkan, whose driver keeps its pipelines (its looks were never held to the
baseline, ADR 0053).

## Consequences

- The tug's shot, release builds in turn, other sessions building beside it, in seconds:

  | | 1st | 2nd | 3rd |
  |---|---|---|---|
  | before | 9.1 | 12.8 | 21.9 |
  | none kept yet | 11.2 | 6.1 | 10.2 |
  | kept | 4.5 | 3.1 | 4.0 |

- The 19 looks are the same to the pixel. They took 232 s beside other work; another session's had
  taken 502 s an hour before, under another load.
- A player's first start compiles as before, side by side; the later ones do not.
- The log says `shaders: N kept from before, M compiled` once the renderer is made.
- The wrapper is COM by hand over the `windows` crate wgpu already brings. A wgpu that finds its
  DXC another way would leave it unused, and `M compiled` at every start would show it.
