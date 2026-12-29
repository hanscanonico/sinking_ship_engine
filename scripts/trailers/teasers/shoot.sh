#!/bin/sh
# Films the jokes' own shots (shots.txt, reel.json) into trailers-out/teasers/, all or those named.
#   sh scripts/trailers/teasers/shoot.sh [NAME...] && python tools/trailer.py scripts/trailers/teasers/friends.json
# Needs the game built with `--profile play`, and social/shoot.sh's matches and shots. `ice` is the film's iceberg,
# `film` the intro film's own shots.
set -eu
cd "$(dirname "$0")/../../.."
export SHOAL_AUDIO=silent
here=scripts/trailers/teasers
out=trailers-out/teasers
wanted=" $* "

chosen() {
    [ "$wanted" = "  " ] && return 0
    case "$wanted" in *" $1 "*) return 0 ;; esac
    return 1
}

mkdir -p "$out"
grep -v '^#' "$here/shots.txt" | while read -r name match at seat time fps rest; do
    chosen "$name" || continue
    clock=$(awk -v s="$at" 'BEGIN { printf "%d:%04.1f", s / 60, s % 60 }')
    before=$(echo "$rest" | sed 's/ *|.*//')
    during=$(echo "$rest" | sed 's/.*| *//')
    size=1080x1920
    case "$name" in tilt*) size=1920x1920 ;; esac
    target/play/last_one_dry --replay "trailers-out/matches/$match.replay" --at "$clock" --seat "$seat" \
        --time "$time" --unseen --wait 900 --record "$out" --fps "${fps%;}" --settings "$out/settings_$name" \
        --size "$size" --log "$out/$name.jsonl" \
        --drive "wait 1; key space; hud off; $before; rec $name; $during; rec off; quit" </dev/null >"$out/$name.txt" 2>&1
    echo "shoot: $name filmed"
done

studio() {
    run=$1
    shift
    printf '%s\n' "$@" | sed 's/.*/& &/' >"$out/asked_$run.txt"
    for last in "$@"; do :; done
    target/play/last_one_dry --unseen --intro --wait 900 --studio "$out/asked_$run.txt" --record "$out" \
        --settings "$out/settings_$run" --size 1080x1920 --log "$out/$run.jsonl" >"$out/$run.txt" 2>&1 &
    game=$!
    until grep -q "studio: $last filmed" "$out/$run.txt" || ! kill -0 "$game" 2>/dev/null; do sleep 2; done
    echo quit >"$out/asked_$run.txt"
    wait "$game"
    echo "shoot: $run filmed"
}

if chosen film; then
    studio film bow shape helm salon boilers staircase rocket
fi

if chosen ice; then
    reel=assets/film/intro.json
    trap 'git checkout -q -- "$reel"' EXIT
    python - "$reel" "$here/reel.json" <<'PY'
import json, sys
reel = json.load(open(sys.argv[1], encoding="utf-8"))
reel["shots"] += json.load(open(sys.argv[2], encoding="utf-8"))
json.dump(reel, open(sys.argv[1], "w", encoding="utf-8"), ensure_ascii=False)
PY
    studio ice omw lurks grinds
fi
