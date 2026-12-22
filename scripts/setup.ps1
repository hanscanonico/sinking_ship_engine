<#
.SYNOPSIS
  Readies a fresh clone on Windows: the art from Git LFS, the pre-commit hook, the Rust
  toolchain rust-toolchain.toml pins, the Python tools' packages, and the asset cache baked.

.DESCRIPTION
  Each step can be run again: what is already there is left. The bake (~45 s on 20 threads)
  builds the game in release first; -NoBake leaves it to the game's first start.
  scripts/setup.sh does the same on Linux.

.EXAMPLE
  pwsh scripts/setup.ps1
  pwsh scripts/setup.ps1 -NoBake
#>
param(
    [switch]$NoBake
)

# Not 'Stop': native programs' stderr (git's, cargo's progress) is not an error here.
$ErrorActionPreference = 'Continue'
Set-Location (Split-Path -Parent $PSScriptRoot)
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$HOME\.cargo\bin;$env:PATH" }

function Step([string]$what) { Write-Host "== $what" }
function Check([string]$what) { if ($LASTEXITCODE -ne 0) { throw "setup: $what failed" } }

Step 'the art (Git LFS, ~220 MB)'
git lfs install --local; Check 'git lfs install'
git lfs pull; Check 'git lfs pull'

Step 'the pre-commit hook (rustfmt on staged Rust files)'
$sh = Get-Command sh -ErrorAction SilentlyContinue
if (-not $sh) { $sh = Join-Path (Split-Path (Split-Path (Get-Command git).Source)) 'bin/sh.exe' }
& $sh tools/hooks/install.sh; Check 'the hook'

Step 'the Rust toolchain (rust-toolchain.toml)'
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) { throw 'setup: install rustup first: https://rustup.rs' }
rustup toolchain install; Check 'rustup'

Step "Claude Code's Rust code intelligence (rust-analyzer and its plugin)"
rustup component add rust-analyzer; Check 'rust-analyzer'
if (Get-Command claude -ErrorAction SilentlyContinue) {
    claude plugin install rust-analyzer-lsp@claude-plugins-official --scope project
    if ($LASTEXITCODE -ne 0) { Write-Warning 'setup: the rust-analyzer-lsp plugin did not install: /plugin in Claude Code' }
}

Step "the Python tools' packages (tools/requirements.txt)"
# Into Python's own folder where it may be written: `python -I` (on downloaded files) skips the user's (-s).
python -s -m pip install --quiet -r tools/requirements.txt
if ($LASTEXITCODE -ne 0) { python -m pip install --user --quiet -r tools/requirements.txt; Check 'pip' }

Step "the linters (tools/lint.py: ruff, typos, actionlint, shellcheck, PSScriptAnalyzer, lychee, cargo-machete)"
python -m pip install --user --quiet -r tools/requirements-lint.txt; Check 'pip'
if (-not (Get-Module -ListAvailable PSScriptAnalyzer)) { Install-Module PSScriptAnalyzer -Scope CurrentUser -Force }
cargo install --locked --quiet lychee cargo-machete
if ($LASTEXITCODE -ne 0) { Write-Warning 'setup: lychee or cargo-machete did not install: tools/lint.py skips them' }

if (-not $NoBake) {
    Step 'the asset cache (cargo run --release -p last_one_dry -- --bake)'
    cargo run --release -p last_one_dry -- --bake; Check 'the bake'
}
Write-Host 'setup: done. ./play to play, ./play check for what CI runs.'
