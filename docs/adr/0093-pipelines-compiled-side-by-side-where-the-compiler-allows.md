# 0093 — Pipelines compiled side by side, where the compiler allows it

Status: accepted (2026-12-11); revised by 0334

Summary: Pipelines compiled side by side where the compiler allows it: the scene's made aside while the rest of the renderer is, each beside the others (`pipelines::Beside`); in turn on DX12, whose one DXC compiler is not to be called by two threads, unless `SHOAL_COMPILE_BESIDE=1` asks (the renderer ready at 2.4–2.8 s against 4.1–4.5 s)

## Context

A renderer is 3.2 s to make on the laptop under DX12, and it is the shader compiler's time:
the scene's seven pipelines 2 s (the lit pass's alone 1.2 s, the transparent pass's 0.7 s),
then the air's 0.26 s, the screen passes' 0.2 s, the sea's 0.28 s, the sprites' 0.19 s, each
made after the one before. Nothing in a pipeline waits on another: only the order they were
written in.

Two facts bound what may be done about it:

- wgpu's DX12 backend compiles a pipeline's shaders as the pipeline is made, with one DXC
  compiler object held for the device, and takes no lock round the call
  (`wgpu-hal/src/dx12/device.rs`, `load_shader`; its cache of compiled shaders is in memory
  only).
- DXC's objects are not thread-safe: its wiki says so ("objects created by DxcCreateInstance
  aren't thread-safe"), and its maintainers that they may move between threads but not be
  called by two at once (DirectXShaderCompiler issue 79). ADR 0092's thread is within that:
  one thread at a time.

## Decision

1. **The scene's pipelines are made aside** (`Pipelines::aside`): on a thread of their own
   from the moment their layouts are, while the rest of the renderer is made, and taken at
   the end of `Renderer::with_config`. Among themselves, each beside the others
   (`Pipelines::new`: the lit pass and its depth prepass, the transparent pass, the sky, the
   two shadow passes), by `Beside::both`.
2. **Only where the compiler allows it** (`pipelines::Beside`): side by side on every backend
   but DX12 (naga writes SPIR-V, MSL or GLSL in a call's own state, and the drivers take
   pipelines from several threads); in turn on DX12, as before. In turn, `both` runs one then
   the other on the caller's thread and `aside` makes at once: the same code, the old order.
3. **`SHOAL_COMPILE_BESIDE=1`** asks for it on DX12 all the same (`0` for in turn anywhere):
   for whoever weighs the seconds below against the rule above. The default on DX12 is one
   line (`Beside::chosen`).

## Consequences

- Measured on the laptop, the steamer's menu, the renderer ready / the ship dressed, seconds
  from the start:

  | | in turn | side by side |
  |---|---|---|
  | DX12 (side by side only when asked) | 4.09–4.47 / 4.39–4.77 | 2.38–2.80 / 2.66–3.07 |
  | Vulkan (`WGPU_BACKEND=vulkan`) | 1.34 / 1.63 | 1.01–1.13 / 1.31–1.43 |

  An argued Titanic match under DX12, asked for: made at 4.54–4.86 s (twelve starts) against
  6.4–6.6 s.
- So by default nothing changes on Windows: the 1.7 s are there for the asking, and were
  taken in 21 starts of 21 without a fault, which shows no race and proves none absent. The
  lit pass's own 1.2 s is the floor either way.
- Vulkan's driver keeps its pipelines from run to run: the first start was 6.8 s, the ones
  after 1.0 to 1.3 s. DX12 (ADR 0001) keeps nothing, and wgpu's DX12 backend has no cache to
  give it.
- Not done: the air's, the screen's, the sea's and the sprites' pipelines beside each other
  (they borrow what is made between them; with the scene's aside they are the other half of
  the same 1.2 s); a DXC compiler to each thread, which would make it safe on DX12 and is
  wgpu's to do; shaders compiled ahead to DXIL and kept on disk.
- Tested on the CPU: `both` and `aside` give the same side by side and in turn, on another
  thread or the caller's as said, a panic carried to the caller; the choice by backend and
  by what is asked.
