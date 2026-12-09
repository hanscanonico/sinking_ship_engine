# DXC: the DX12 shader compiler

`dxcompiler.dll` (x64) from Microsoft's DirectX Shader Compiler, release
[v1.10.2611](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.10.2611)
(`dxc_2026_11_26.zip`, `bin/x64/dxcompiler.dll`), unchanged. The licences are those shipped in
that zip.

- `dxc_2026_11_26.zip` SHA-256 `c3a3a2ae487b80907671eb2b141749a875fe316f50de228d1bf20eb96374f113`
- `dxcompiler.dll` SHA-256 `518cca724267f5d89e1ab5610b70cdcb29311ed65bb9f20ce956f451e7245238`

The renderer hands its path to wgpu (`shoal_render::gpu`), and `scripts/package.ps1` ships it
beside the executable. `dxil.dll` is not needed: with this release the pipelines build without it (measured).
Why: ADR 0053.

To update it, take `bin/x64/dxcompiler.dll` from a newer release (wgpu 31 needs at least
v1.8.2502), replace the licences, and update the hashes above.
