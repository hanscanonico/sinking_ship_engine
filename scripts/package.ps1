<#
.SYNOPSIS
  Builds the game (the `dist` profile: release without line tables; without the `dev`
  feature: no console, no playtests or shots, ADR 0058) and packs a Windows zip: the
  executable, the files it reads at run time, its baked asset cache, the licences (its own,
  the Rust crates' and DXC's), the README and a note on running it.

.DESCRIPTION
  The game finds its files beside its executable when an `assets` folder is there
  (`shoal_paths`), else in the source tree it was built from. The zip holds:

    LastOneDry/
      last_one_dry.exe
      assets/        models, textures, figures, audio, fonts, ui, CREDITS.md, SOURCES.md
      data/          ships, rules, bots, locale...
      asset-cache/   the baked cache (ADR 0003), made here with `last_one_dry --bake`
      licenses/dxc/  the DXC shader compiler's licences
      LICENSE, THIRD-PARTY-NOTICES.txt, README.md, RUN.txt

  THIRD-PARTY-NOTICES.txt is the licence and copyright notice of every Rust crate in the
  build, written by cargo-about (about.toml, about.hbs): it needs `cargo about` installed
  (`cargo install --locked cargo-about`, or the binary from its GitHub releases).

  The cache names its sources by their path from the cache, so it holds wherever the zip is
  unpacked and the game starts without baking. Without it (deleted, or -NoCache) the game
  bakes it beside itself on its first start.

  Writes dist/LastOneDry-<version>-<commit>-windows-x64.zip (dist/ is git-ignored).

.EXAMPLE
  pwsh scripts/package.ps1
  pwsh scripts/package.ps1 -NoCache
#>
param(
    # Leave the asset cache out: smaller zip, a bake on the game's first start.
    [switch]$NoCache
)

# Not 'Stop': Windows PowerShell 5.1 turns a native program's stderr (cargo's progress) into
# errors. Every native call checks $LASTEXITCODE instead.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$cargo = Join-Path $HOME '.cargo/bin/cargo.exe'
if (-not (Test-Path $cargo)) { $cargo = 'cargo' }

function Get-Size([string]$path) {
    $bytes = (Get-ChildItem -Recurse -File $path | Measure-Object -Property Length -Sum).Sum
    return '{0:N0} MiB' -f ($bytes / 1MB)
}

& $cargo about --version *> $null
if ($LASTEXITCODE -ne 0) { throw 'cargo-about is missing: cargo install --locked cargo-about (the crates'' notices ship in the zip)' }

$version = (Select-String -Path game/client/Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$commit = (& git rev-parse --short HEAD 2>$null)
if ($LASTEXITCODE -ne 0 -or -not $commit) { $commit = 'unknown' }
$name = "LastOneDry-$version-$commit-windows-x64"
Write-Host "== $name"

# The executable names no folder of whoever builds it (ADR 0605).
$env:SHOAL_SHIPPED = '1'
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=home", "--remap-path-prefix=$root=shoal" -join [char]0x1f
& $cargo build --profile dist -p last_one_dry --no-default-features
$built = $LASTEXITCODE
Remove-Item Env:SHOAL_SHIPPED, Env:CARGO_ENCODED_RUSTFLAGS
if ($built -ne 0) { throw 'the game did not build' }
$target = (& $cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
$exe = Join-Path $target 'dist/last_one_dry.exe'
$held = [IO.File]::ReadAllText($exe, [Text.Encoding]::GetEncoding(28591)).Replace('\', '/')
foreach ($folder in $HOME, $root) {
    $told = (Split-Path -NoQualifier $folder).Replace('\', '/')
    if ($held.IndexOf($told, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "the executable names $folder" }
}

$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $name
$game = Join-Path $stage 'LastOneDry'
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $game | Out-Null

Copy-Item $exe $game
Copy-Item -Recurse assets (Join-Path $game 'assets')
Copy-Item -Recurse data (Join-Path $game 'data')
Copy-Item LICENSE, README.md $game
Write-Host '== the crates'' licences (cargo-about)'
& $cargo about generate --workspace --fail -o (Join-Path $game 'THIRD-PARTY-NOTICES.txt') about.hbs
if ($LASTEXITCODE -ne 0) { throw 'cargo-about could not write the notices' }
# The DX12 shader compiler (ADR 0053): without it the game falls back to FXC, ~50 s at start.
Copy-Item vendor/dxc/dxcompiler.dll $game
$dxcLicenses = New-Item -ItemType Directory -Force (Join-Path $game 'licenses/dxc')
Copy-Item vendor/dxc/*.txt, vendor/dxc/README.md $dxcLicenses
@"
Last One Dry $version ($commit, Shoal), Windows x64
======================================================

Run last_one_dry.exe. It needs a DirectX 12 GPU; it opens a window and the default audio
device.

Click to take the mouse, Esc to free it. WASD to walk, Space to jump, left click or F to
shove, right click or Shift to brace, G to grab. Once you are out, or watching a replay,
Tab flies a free camera.

The first start times your graphics card and picks the graphics quality for it: Low, Medium or
High. Change it at any time in Settings, Graphics.

From a terminal (--help lists every flag, in a box):
  last_one_dry.exe --play                  straight into a match (Titanic, 8 seats)
  last_one_dry.exe --play --seats 128      Crowd mode: 128 seats on the Titanic
  last_one_dry.exe --play --ship steamer   another ship (data/ships)
  last_one_dry.exe --bake                  rebuild asset-cache/ (no window)

Keep the folders beside the executable: it reads assets/ and data/ from there, and its baked
textures and models from asset-cache/ (rebuilt there on start if it is missing or stale).
Settings and replays are kept in %APPDATA%\LastOneDry, the last runs' logs in its logs\
folder. If the game crashes it writes a crash-<date>.txt report there and says where:
please send it with what you were doing.

All rights reserved: LICENSE says what you may do with it. What others made keeps its own
licence: the Rust crates (THIRD-PARTY-NOTICES.txt), the DXC shader compiler (licenses/dxc), the
fonts (assets/fonts/OFL*.txt), the art and sounds (assets/SOURCES.md, assets/audio/SOURCES.md).
"@ | Set-Content -Path (Join-Path $game 'RUN.txt') -Encoding utf8

if (-not $NoCache) {
    Write-Host '== baking the asset cache beside the executable'
    $t = [Diagnostics.Stopwatch]::StartNew()
    # A windowed (GUI) executable: PowerShell does not wait for it unless told to.
    $baking = Start-Process -FilePath (Join-Path $game 'last_one_dry.exe') -ArgumentList '--bake' -Wait -PassThru -NoNewWindow
    if ($baking.ExitCode -ne 0) { throw 'the asset cache did not bake' }
    Write-Host ("   baked in {0:N1} s" -f $t.Elapsed.TotalSeconds)
}

$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Write-Host '== zipping'
$tar = Join-Path $env:SystemRoot 'System32/tar.exe'
if (Test-Path $tar) {
    # Windows' bsdtar writes zip far faster than Compress-Archive.
    & $tar -a -c -f $zip -C $stage LastOneDry
    if ($LASTEXITCODE -ne 0) { throw 'tar could not zip' }
}
else {
    Compress-Archive -Path $game -DestinationPath $zip
}

Write-Host ''
Write-Host "exe          $(Get-Size $exe)"
Write-Host "assets/      $(Get-Size (Join-Path $game 'assets'))"
Write-Host "data/        $(Get-Size (Join-Path $game 'data'))"
if (-not $NoCache) { Write-Host "asset-cache/ $(Get-Size (Join-Path $game 'asset-cache'))" }
Write-Host "unpacked     $(Get-Size $game)"
Write-Host ("zip          {0:N0} MiB  {1}" -f ((Get-Item $zip).Length / 1MB), $zip)
