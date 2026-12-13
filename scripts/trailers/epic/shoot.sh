#!/bin/sh
# Films the epic trailer's shots into trailers-out/epic/NAME/ (see shots.txt and stairs.txt).
#   sh scripts/trailers/epic/shoot.sh [NAME...]    every shot, or those named
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
game="$root/target/play/last_one_dry"
out=trailers-out/epic
cd "$root"
mkdir -p "$out"

# One run of the game; waits while another holds the GPU (ADR 0070).
run() {
    tries=0
    while :; do
        if log=$("$game" "$@" </dev/null 2>&1); then :; fi
        case "$log" in
        *"holds the GPU"*)
            tries=$((tries + 1))
            [ "$tries" -lt 120 ] || { echo "shoot: the GPU stayed held"; exit 1; }
            sleep 15
            ;;
        *)
            printf '%s\n' "$log" | grep -E "record:|ERROR|panic" || true
            return
            ;;
        esac
    done
}

ALL="$*"
wanted() {
    [ -z "$ALL" ] && return 0
    for w in $ALL; do [ "$w" = "$1" ] && return 0; done
    return 1
}

grep -v '^#' "$here/shots.txt" | while read -r name at fps script; do
    [ -n "$name" ] || continue
    wanted "$name" || continue
    echo "shoot: $name from $at at $fps fps"
    run --replay "$here/titanic_16.replay" --at "$at" --settings "$out/settings" --time dusk \
        --record "$out" --fps "$fps" --size 1920x1080 --log "$out/$name.jsonl" \
        --drive "wait 1; key space; hud off; $script"
done

if wanted stairs; then
    echo "shoot: stairs (staged, live)"
    run --autopilot --ship titanic --seats 16 --seed 1292866393 --time dusk --record "$out" \
        --size 1920x1080 --log "$out/stairs.jsonl" --drive "$here/stairs.txt"
fi
