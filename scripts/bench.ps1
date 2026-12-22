<#
.SYNOPSIS
  The README's benchmarks: the CPU table (match load, sim + bots ticks) and the game's own
  runs on the GPU (cold load, frame times, ticks), gathered into one markdown file.

.DESCRIPTION
  1. CPU: `cargo run --release -p bots --example benchmarks` (Titanic at 8, 64 and 128 seats
     and the steamer at 8, every seat a bot, on a pool of hardware threads - 2).
  2. GPU: the game itself, `last_one_dry --play --frames N`, on the Titanic at 8 seats and at
     128 (Crowd mode). The asset cache is baked first (`--bake`) so no run pays for a bake.
     Cold load is the "match made ... s since start" line: from the process's start to the
     match ready to play (window, GPU, her drawing, the people, the match and its bots).
     Frames and ticks are the lines the game prints when it quits.

  Opens a window and the GPU for part 2, with `--alone` (ADR 0290): the game ends with exit 3
  while another is played or run, since frames timed beside another are not its own.
  Writes the logs and bench-out/benchmarks.md (bench-out/ is git-ignored).

.EXAMPLE
  pwsh scripts/bench.ps1
  pwsh scripts/bench.ps1 -Frames 5400 -Seconds 120
  pwsh scripts/bench.ps1 -SkipCpu          # the game's runs only
  pwsh scripts/bench.ps1 -SkipGpu          # the CPU table only (no window)
#>
param(
    # Frames each game run draws before it quits (at 60 fps, 3600 is a minute).
    [int]$Frames = 3600,
    # Seconds of match the CPU bench ticks per case.
    [int]$Seconds = 120,
    # Seconds of match left out of the CPU bench's tick figures.
    [int]$Warmup = 5,
    [switch]$SkipCpu,
    [switch]$SkipGpu
)

# Not 'Stop': Windows PowerShell 5.1 turns a native program's stderr (cargo's progress) into
# errors under 2>&1. Every native call checks $LASTEXITCODE instead.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$out = Join-Path $root 'bench-out'
New-Item -ItemType Directory -Force $out | Out-Null
$cargo = Join-Path $HOME '.cargo/bin/cargo.exe'
if (-not (Test-Path $cargo)) { $cargo = 'cargo' }

function Get-Number([string]$text, [string]$pattern) {
    $m = [regex]::Match($text, $pattern)
    if ($m.Success) { return $m.Groups[1].Value } else { return '?' }
}

$lines = @()
$lines += "# Benchmarks ($(Get-Date -Format 'yyyy-MM-dd HH:mm'), commit $(git rev-parse --short HEAD))"
$lines += ''

if (-not $SkipCpu) {
    Write-Host '== CPU: match load and sim + bots ticks'
    $log = Join-Path $out 'cpu.log'
    & $cargo run --release -p bots --example benchmarks -- --seconds $Seconds --warmup $Warmup 2>&1 |
        Tee-Object -FilePath $log | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw 'the CPU bench failed' }
    $lines += '## CPU (sim + bots, no window)'
    $lines += ''
    $cpu = Get-Content $log
    $lines += $cpu | Where-Object { $_ -match '^(Machine|Each case)' }
    $lines += ''
    $lines += $cpu | Where-Object { $_ -match '^\|' }
    $lines += ''
}

if (-not $SkipGpu) {
    Write-Host '== GPU: the game'
    & $cargo build --release -p last_one_dry
    if ($LASTEXITCODE -ne 0) { throw 'the game did not build' }
    $target = (& $cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
    $exe = Join-Path $target 'release/last_one_dry.exe'
    $lock = Join-Path $target 'gpu.lock'
    if (Test-Path $lock) {
        throw "$lock is held: another GPU process is running (ADR 0001). Remove it if it is stale."
    }
    Set-Content -Path $lock -Value "scripts/bench.ps1 $PID"
    try {
        & $exe --bake | ForEach-Object { Write-Host $_ }
        if ($LASTEXITCODE -ne 0) { throw 'the asset cache did not bake' }
        $gpu = (Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) -join ', '
        $lines += "## The game (GPU: $gpu)"
        $lines += ''
        $lines += "Each run: ``last_one_dry --play --frames $Frames [--seats 128]``, Titanic, seed 1701, you at seat 0."
        $lines += ''
        $lines += '| Seats | Cold load | Frame median | Frame p99 | Frame max | Ticks | Tick median | Tick p99 | Tick max |'
        $lines += '|---:|---:|---:|---:|---:|---:|---:|---:|---:|'
        foreach ($seats in 8, 128) {
            Write-Host "-- $seats seats"
            $log = Join-Path $out "game-$seats.log"
            & $exe --alone --play --frames $Frames --seats $seats 2>&1 |
                Tee-Object -FilePath $log | ForEach-Object { Write-Host $_ }
            if ($LASTEXITCODE -ne 0) { Write-Warning "the game exited with $LASTEXITCODE at $seats seats" }
            $text = Get-Content $log -Raw
            $load = Get-Number $text 'match made:.*?([\d.]+) s since start'
            $fMed = Get-Number $text 'frames playing: .*?median ([\d.]+) ms'
            $fP99 = Get-Number $text 'frames playing: .*?p99 ([\d.]+) ms'
            $fMax = Get-Number $text 'frames playing: .*?max ([\d.]+) ms'
            $ticks = Get-Number $text 'ticks: (\d+) stepped'
            $tMed = Get-Number $text 'ticks: .*median ([\d.]+) ms'
            $tP99 = Get-Number $text 'ticks: .*p99 ([\d.]+) ms'
            $tMax = Get-Number $text 'ticks: .*max ([\d.]+) ms'
            $lines += "| $seats | **$load s** | $fMed ms | **$fP99 ms** | $fMax ms | $ticks | $tMed ms | **$tP99 ms** | $tMax ms |"
        }
        $lines += ''
    }
    finally {
        Remove-Item -Force $lock -ErrorAction SilentlyContinue
    }
}

$md = Join-Path $out 'benchmarks.md'
$lines | Set-Content -Path $md -Encoding utf8
Write-Host ''
Write-Host "== $md"
$lines | ForEach-Object { Write-Host $_ }
