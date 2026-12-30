<#
  ./play: build the game and play it, or have it played and checked.

    ./play                    play it yourself, from the menu
    ./play now                straight into a match
    ./play bot [SPEED]        watch a bot play a whole match in your seat (default 3x)
    ./play test NAME|"CMDS"   a playtest: scripts/playtests/NAME.txt, or commands inline
    ./play list               the playtest scripts there are
    ./play soak               bots-only matches checked tick by tick (CPU, ~10 s)
    ./play web                the game in a browser: built, served at localhost:8390, a window opened (docs/tools/web.md)
    ./play looks              the fixed shots compared with looks/baseline, pixel by pixel
    ./play check [--all]      what CI runs: fmt, clippy, tests (ci profile), quick soak, glTF, comments, docs, lint;
                              a line per step, the errors of a failed one, logs in check-out/

  Anything after goes to the game: ./play now --ship NAME --seats 8 --seed 7
#>
# $args, not a param block: flags like --ship go through to the game untouched.
$What = if ($args.Count -gt 0) { [string]$args[0] } else { "" }
$Rest = @($args | Select-Object -Skip 1 | ForEach-Object { [string]$_ })

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$HOME\.cargo\bin;$env:PATH" }
$Log = "playtest-out/log.jsonl"

# The `play` profile, quick to rebuild (ADR 0114).
$Game = Join-Path $PSScriptRoot "target\play\last_one_dry.exe"

function Build-Game {
    cargo build --profile play -p last_one_dry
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

# The lines of a failed step's log worth reading: each error, warning, failed test or rustfmt diff
# with the lines under it (to a blank line), or the log's last lines if none is found.
function Show-Failure([string]$File) {
    $lines = @(Get-Content $File)
    $shown = [System.Collections.Generic.List[string]]::new()
    $open = 0
    foreach ($line in $lines) {
        if ($shown.Count -ge 80) { $shown.Add("  ... (more in $File)"); break }
        if ($line -match '^(error|warning)(\[\w+\])?:|^---- .+ ----$|^Diff in |panicked at|^FAIL|^Traceback') {
            $open = 20
        }
        if ($open -gt 0) {
            if ($line.Trim() -eq "") { $open = 0; $shown.Add(""); continue }
            $shown.Add($line)
            $open--
        }
    }
    if ($shown.Count -eq 0) { $shown.AddRange([string[]]@($lines | Select-Object -Last 25)) }
    $shown | ForEach-Object { Write-Host "    $_" }
}

# Runs the named steps quietly, each to check-out/NAME.log, a line each; ends on "check: OK" or
# "check: FAILED a, b", with the exit code of the first that failed.
function Invoke-Check($Steps, [bool]$KeepGoing) {
    New-Item -ItemType Directory -Force check-out | Out-Null
    $ErrorActionPreference = "Continue"
    $failed = @()
    $code = 0
    $all = [Diagnostics.Stopwatch]::StartNew()
    foreach ($name in $Steps.Keys) {
        $file = "check-out/$name.log"
        Write-Host -NoNewline ("{0,-14}" -f $name)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $global:LASTEXITCODE = 0
        & $Steps[$name] *> $file
        $rc = $LASTEXITCODE
        $took = [string]::Format([cultureinfo]::InvariantCulture, "{0,6:f1} s", $clock.Elapsed.TotalSeconds)
        if ($rc -eq 0) { Write-Host "ok     $took"; continue }
        Write-Host "FAILED $took (exit $rc, $file)"
        Show-Failure $file
        $failed += $name
        if ($code -eq 0) { $code = $rc }
        if (-not $KeepGoing) { break }
    }
    $took = [string]::Format([cultureinfo]::InvariantCulture, "{0:f0} s", $all.Elapsed.TotalSeconds)
    if ($failed) { Write-Host "check: FAILED $($failed -join ', ') ($took; logs in check-out/)" }
    else { Write-Host "check: OK ($($Steps.Count) steps, $took)" }
    exit $code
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
        cargo run --profile play -p bots --example soak -- --quick @Rest
        $code = $LASTEXITCODE
        Write-Host "report: soak-out/report.md"
        exit $code
    }
    "web" {
        python tools/web.py --open @Rest
        exit $LASTEXITCODE
    }
    "looks" {
        python tools/looks.py @Rest
        exit $LASTEXITCODE
    }
    "check" {
        # The steps of .github/workflows/ci.yml, in its order: one line each here, the whole output
        # in check-out/NAME.log. The first to fail stops it (--all goes on) and shows its errors.
        $steps = [ordered]@{
            "fmt"           = { cargo fmt --all --check }
            "clippy"        = { cargo clippy --workspace --all-targets -- -D warnings }
            "clippy-player" = { cargo clippy -p last_one_dry --no-default-features --all-targets -- -D warnings }
            "test"          = { cargo test --workspace --profile ci }
            "soak"          = { cargo run --profile ci -p bots --example soak -- --quick }
            "gltf"          = { python tools/check_gltf.py }
            "comment-tests" = { python tools/test_comment_blocks.py }
            "log-tests"     = { python tools/test_log.py }
            "guard-tests"   = { python tools/test_main_checkout_guard.py; if ($?) { python tools/test_scripted_edit_guard.py }; if ($?) { python tools/test_merge_guard.py }; if ($?) { python tools/test_worktrees.py } }
            "hook-tests"    = { python tools/test_after_edit.py; if ($?) { python tools/test_adr.py }; if ($?) { python tools/test_module_circles.py } }
            "comments"      = { python tools/comment_blocks.py }
            "looks-tests"   = { python tools/test_looks.py; if ($?) { python tools/test_flicker.py }; if ($?) { python tools/test_sheet.py } }
            "doc"           = { $env:RUSTDOCFLAGS = "-D warnings"; cargo doc --workspace --no-deps }
            "web"           = { python tools/test_web.py; if ($?) { python tools/web.py check } }
            "lint"          = { python tools/lint.py }
        }
        Invoke-Check $steps ($Rest -contains "--all")
    }
    { $_ -in "help", "-h", "--help" } { Get-Content $PSCommandPath -TotalCount 14 | Select-Object -Skip 1 }
    default { Start-Game (@($What) + $Rest) }
}
