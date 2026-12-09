<#
  ./play: build the game and play it, or have it played and checked.

    ./play                    play it yourself, from the menu
    ./play now                straight into a match
    ./play bot [SPEED]        watch a bot play a whole match in your seat (default 3x)
    ./play test NAME|"CMDS"   a playtest: scripts/playtests/NAME.txt, or commands inline
    ./play list               the playtest scripts there are
    ./play soak               bots-only matches checked tick by tick (CPU, ~10 s)
    ./play looks              the fixed shots compared with looks/baseline, pixel by pixel
    ./play check              what CI runs: fmt, clippy, tests (ci profile), quick soak, glTF, comments

  Anything after goes to the game: ./play now --ship NAME --seats 8 --seed 7
#>
# $args, not a param block: flags like --ship go through to the game untouched.
$What = if ($args.Count -gt 0) { [string]$args[0] } else { "" }
$Rest = @($args | Select-Object -Skip 1 | ForEach-Object { [string]$_ })

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$HOME\.cargo\bin;$env:PATH" }
$Game = Join-Path $PSScriptRoot "target\release\last_one_dry.exe"
$Log = "playtest-out/log.jsonl"

function Build-Game {
    cargo build --release -p last_one_dry
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

function Start-Game([string[]]$GameArgs) {
    Build-Game
    & $Game @GameArgs
    $code = $LASTEXITCODE
    if ($GameArgs -contains "--drive" -or $GameArgs -contains "--autopilot") { Show-Playtest }
    exit $code
}

# What a playtest left behind: its log's notable lines and where the shots went.
function Show-Playtest {
    if (-not (Test-Path $Log)) { return }
    $lines = Get-Content $Log
    Write-Host "`n--- playtest: $($lines.Count) log lines in $Log ---"
    $lines | Select-String -Pattern '"event":"(banner|body|chip|over|results|end|slow)"|unpressed|panic' |
        Select-Object -Last 15 | ForEach-Object { Write-Host $_.Line }
    $shots = Get-ChildItem playtest-out -Recurse -Filter *.png -ErrorAction SilentlyContinue |
        Where-Object { $_.LastWriteTime -gt (Get-Date).AddMinutes(-30) }
    if ($shots) { Write-Host "shots: $($shots.Count) under playtest-out/ (newest: $(($shots | Sort-Object LastWriteTime | Select-Object -Last 1).FullName))" }
}

switch ($What) {
    "" { Start-Game $Rest }
    "now" { Start-Game (@("--play") + $Rest) }
    "bot" {
        $speed = "3"
        if ($Rest.Count -gt 0 -and $Rest[0] -match '^[\d.]+$') { $speed, $Rest = $Rest[0], @($Rest | Select-Object -Skip 1) }
        Start-Game (@("--autopilot", "--drive", "scripts/playtests/autopilot.txt", "--speed", $speed) + $Rest)
    }
    "test" {
        if ($Rest.Count -eq 0) { Write-Host "which? ./play test NAME (./play list), or ./play test `"move 0 -1; wait 3; shot a.png; quit`""; exit 2 }
        $script, $Rest = $Rest[0], @($Rest | Select-Object -Skip 1)
        $file = "scripts/playtests/$script.txt"
        if (Test-Path $file) { $script = $file }
        elseif (Test-Path $script) { }
        elseif ($script -notmatch '\s') { Write-Host "no playtest '$script': ./play list"; exit 2 }
        # The menu flows (flow, menu, menus, monkey, settings, rebind, watch) start at the menu.
        $menu = @()
        if ((Test-Path $script) -and (Select-String -Path $script -Pattern '^\s*(press|until|labels|monkey)\b' -Quiet)) { $menu = @("--menu") }
        Start-Game (@("--drive", $script) + $menu + $Rest)
    }
    "list" {
        Get-ChildItem scripts/playtests/*.txt | ForEach-Object {
            $first = (Get-Content $_ | Where-Object { $_ -match '^#' } | Select-Object -First 1) -replace '^#\s*', ''
            "{0,-10} {1}" -f $_.BaseName, $first
        }
    }
    "soak" {
        cargo run --release -p bots --example soak -- --quick @Rest
        $code = $LASTEXITCODE
        Write-Host "report: soak-out/report.md"
        exit $code
    }
    "looks" {
        Build-Game
        python tools/looks.py @Rest
        exit $LASTEXITCODE
    }
    "check" {
        # The steps of .github/workflows/ci.yml, in its order; the first to fail stops it.
        $steps = @(
            @("fmt", "--all", "--check"),
            @("clippy", "--workspace", "--all-targets", "--", "-D", "warnings"),
            @("test", "--workspace", "--profile", "ci"),
            @("run", "--profile", "ci", "-p", "bots", "--example", "soak", "--", "--quick")
        )
        foreach ($step in $steps) {
            Write-Host "== cargo $($step -join ' ')"
            cargo @step
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        }
        python tools/check_gltf.py
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        python tools/test_comment_blocks.py
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        python tools/comment_blocks.py
        exit $LASTEXITCODE
    }
    { $_ -in "help", "-h", "--help" } { Get-Content $PSCommandPath -TotalCount 13 | Select-Object -Skip 1 }
    default { Start-Game (@($What) + $Rest) }
}
