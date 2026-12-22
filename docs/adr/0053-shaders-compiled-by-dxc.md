# 0053 — Her shaders compiled by DXC, shipped beside the game

Status: accepted (2026-12-07), amended 2026-12-09

Summary: Her shaders compiled by DXC, shipped beside the game

## Context

`./play` took about 50 s from the window opening to the first frame on the RTX 5070 laptop.
The build was not the cause (0.2 s when fresh). The cause was `Renderer::new`, at 48.6 s,
and 40 s of that was a single pipeline: the PBR one, whose fragment stage `fs` is about
3,500 lines of WGSL once its parts are joined. The depth and transparent pipelines share
that source and took another ~6 s.

On DX12, wgpu turns WGSL into HLSL and hands it to a shader compiler. Its default (`Auto`)
is statically linked DXC when built with the `static-dxc` feature, else `dxcompiler.dll` on
the DLL search path, else FXC. Static DXC links only on MSVC targets
(`wgpu-hal/build.rs`: `target_env = "msvc"`). This checkout builds with llvm-mingw (ADR 0001,
decision 10), so the feature does nothing here and every start fell back to FXC.

Measured in isolation, with a harness that builds only the PBR pipeline:

| compiler | PBR pipeline |
|---|---|
| FXC | 39.7 s |
| DXC v1.10.2611 (`dxcompiler.dll`) | 1.0–2.1 s |
| Vulkan backend, for comparison | whole start ~6 s |

No single part of `fs` is at fault. Stubbing one helper at a time (plating, livery, ice,
indirect light, the lamps, shadows, rooms) removes between 0 and 32 s each, and stubbing
plating and indirect light together leaves 5.7 s. FXC's time grows faster than the
shader's size. Restructuring the shader to suit FXC was not pursued.

## Decision

1. **`vendor/dxc/dxcompiler.dll`** is Microsoft's x64 release v1.10.2611, unchanged, with
   the zip's licences and its hashes (`vendor/dxc/README.md`). Git LFS holds it
   (`*.dll` in `.gitattributes`). `dxil.dll` is not shipped: the pipelines build without it.
2. **`shoal_render::gpu` names the DLL to wgpu** (`Dx12Compiler::DynamicDxc`), found through
   `shoal_paths`: beside the executable in a shipped game, else in the checkout's
   `vendor/dxc/`. Every binary of the checkout (the game, examples, tests, benches) uses it
   without a copy step. When the file is missing, wgpu's `Auto` search runs as before.
   `WGPU_DX12_COMPILER=fxc` still forces FXC.
3. **The GPU line names the compiler**: `shoal: GPU … (Dx12, DXC)`.
4. **`scripts/package.ps1` ships the DLL beside `last_one_dry.exe`**, with its licences
   under `licenses/dxc/`.
5. DX12 stays the Windows backend (ADR 0001). Vulkan starts as fast, but it was not
   checked against the looks baseline.

## Consequences

- Start to first frame on the steamer: 51 s before, 9.7 s after on the first run, and
  5.1 s once the driver has cached its own compile.
- DXC's float rounding is not FXC's. On the same build the steamer's two looks shots differ
  by 0.01% and 0.00% of pixels, as single edge pixels (`looks: SAME`). The baseline was
  re-accepted from HEAD with this change alone.
- `tools/looks.py` gets faster too: each shot starts the game, so a steamer shot took 39–63 s
  on FXC and takes 5 s on DXC.
- The zip grows by 22 MB (9.3 MB compressed).
- The Microsoft licence in the DXC release governs distribution of the release's
  "distributables". `dxcompiler.dll` itself is built from the LLVM/MIT-licensed open source.
  Re-read those terms before a public release.
- CI (MSVC or Linux) is unaffected: it does not run a DX12 GPU.

## Amendment (2026-12-09): a power's base is never below 0

The owner saw her rooms under the sea, once her lamps had drowned, covered in rings of white
specks round the eye, the walls smeared. The eye fill (ADR 0052) is a point light at the eye, so
`l` is `v` but for rounding, and `vh` in `f_schlick` came out a hair over 1. HLSL's `pow` is
`exp2(y * log2(x))`, NaN for a base below 0. FXC turns `pow(x, 5.0)` into products, which do not
mind the sign; DXC keeps the `pow`. The NaNs fell where rounding put them, in rings by distance
from the eye, and TAA and bloom spread them. The 12-07 replay at 10:30 shows it on DXC and not
on FXC or Vulkan.

Every Schlick base that is only kept from below (`lit.wgsl`'s `f_schlick`, `clear_fresnel`, the
sea's sun glint and its night glow) is now `saturate(1.0 - x)`. A power of a base that rounding
can take below 0 is clamped first.
