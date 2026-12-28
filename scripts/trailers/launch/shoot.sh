#!/bin/sh
# Films the launch clip's shots into trailers-out/launch/SHIP/NAME/, all of them or the ships named.
#   sh scripts/trailers/launch/shoot.sh [SHIP...] && python tools/trailer.py scripts/trailers/launch.json
# A change to the sim or the bots moves the fights: look at the cut's `--sheet` and pick the times anew.
set -eu
cd "$(dirname "$0")/../../.."
export SHOAL_AUDIO=silent

film() {
    case "$1" in
    steamer) seats=8 seed=12 time=dusk ;;
    freighter) seats=12 seed=21 time=night ;;
    titanic) seats=4 seed=5 time=dusk ;;
    *) echo "shoot: no shots of a $1" >&2 && return 1 ;;
    esac
    out=trailers-out/launch/$1
    mkdir -p "$out"
    target/play/last_one_dry --autopilot --unseen --wait 120 --size 1920x1080 --fps 30 \
        --record "$out" --settings "$out/settings" --log "$out/log.jsonl" \
        --ship "$1" --seats "$seats" --seed "$seed" --time "$time" \
        --drive "scripts/trailers/launch/$1.txt" >"$out/out.txt" 2>&1
    echo "shoot: $1 filmed"
}

if [ $# -gt 0 ]; then
    for ship; do film "$ship"; done
    exit
fi
film steamer &
steamer=$!
film freighter
wait "$steamer"
film titanic
