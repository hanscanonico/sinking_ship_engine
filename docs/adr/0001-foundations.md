# ADR 0001 — Foundations

Status: accepted (2026-12-05; agreed with the owner before work began); revised by 0036, 0056, 0068, 0069, 0118, 0602

Summary: Foundations

## Context

*Last One Dry* (working title *Sinking Ship*) exists twice already:

- `hanscanonico/sinking_ship` — Godot 4.7, the reference for behaviour (deterministic 30 Hz sim in `core/`, bots in `ai/`).
- `hanscanonico/sinking_ship_unity` — Unity 6 HDRP, a file-for-file C# port held to the Godot game's answers by golden tests, with the realistic look.

Both struggle on the Titanic: 95–170 s cold load, ~36 fps in Unity (47k draw calls), and sim + bots p99 21 ms in Godot against an 8 ms target.

## Decisions

1. **Our own engine, "Shoal".** No Unity, Godot, Bevy or Fyrox. Low-level crates are allowed for plumbing only: `winit` (windows/input), `wgpu` (GPU, DX12 on Windows), `glam` (maths), `gltf` (file parsing), an audio backend. Renderer, ECS, job scheduler, scene, asset pipeline, game loop and agent AI are written here.
   *Note (2026-12-09): the ECS (`shoal_ecs`) was deleted unused: no crate ever depended on it.*
2. **Rust + wgpu**, native Windows desktop first. Rust because data races are compile errors, which matters most for the engine's specialty.
3. **Specialty: parallel agents.**
   - *Runtime:* bots think in parallel every tick on a work-stealing job system, while the sim stays deterministic — the same inputs give the same digest whatever the thread count.
   - *Development:* the repo is cut into crates with narrow contracts and golden tests so many agents can work in separate worktrees.
4. **Faithful port of the sim and bots** (`game/sim`, `game/bots`), checked against the golden files of the Unity port (which match Godot). Order: steamer first, Titanic as the stress test, the rest as data.
5. **Crowd mode**: the Titanic with 64–128 seats, the showcase neither earlier version could run. The default game stays 8 seats.
6. **Rendering target:** PBR metallic/roughness, HDR + tonemapping, cascaded shadow maps, image-based lighting, SSAO, bloom, fog, GPU instancing. Out of scope for now: GI, ray tracing, volumetric clouds.
7. **Art:** reuse the Unity version's CC0 art (models, MakeHuman figures, Quaternius animations, Poly Haven scans) re-exported to glTF by headless Blender; Blender MCP for gaps and upgrades. `generate_3d` (spends the owner's credits) only with the owner's go-ahead.
8. **No online play in the first release** — solo vs bots, with replays. Keep the `InputFrame` boundary clean for later.
9. **Resource discipline:** at most one GPU process at a time (lock file `target/gpu.lock`); sub-agents do CPU work in worktrees; benchmarks run only when nothing else builds.
10. **Toolchain:** rustup, host `x86_64-pc-windows-gnullvm`, linking with the existing llvm-mingw. No MSVC unless a crate forces it. No Vulkan SDK. The linker's path is the machine's own, so it lives in the user's `~/.cargo/config.toml` (`[target.x86_64-pc-windows-gnullvm] linker = ".../llvm-mingw/bin/x86_64-w64-mingw32-clang.exe"`), not in the repo.
11. **Repo:** public `hanscanonico/sinking_ship_engine`, MIT.

## Definition of done (first release)

On the Titanic, 8 seats, RTX 5070 Laptop GPU:

| Metric | Target | Godot | Unity |
|---|---|---|---|
| Cold load | < 10 s | 95–153 s | ~170 s |
| Frame time p99 | ≤ 16.7 ms (60 fps) | — | 86 ms |
| Sim + bots p99 | < 8 ms | 21 ms | — |

Plus Crowd mode, a GitHub Release with a Windows build, and a README benchmark table comparing all three versions.
