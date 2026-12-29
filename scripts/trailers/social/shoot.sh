#!/bin/sh
# Films the social videos' shots (shots.txt) into trailers-out/social/ and trailers-out/social_wide/, all or those named.
#   sh scripts/trailers/social/shoot.sh [NAME...] && python tools/trailer.py scripts/trailers/social/titanic.json
# Needs the game and film_scout built with `--profile play`. About 45 minutes in all.
set -eu
cd "$(dirname "$0")/../../.."
export SHOAL_AUDIO=silent
here=scripts/trailers/social
matches=trailers-out/matches
wanted=" $* "

film() {
    shape=$1 name=$2 match=$3 at=$4 seat=$5 time=$6 script=$7
    out=trailers-out/social size=1080x1920 draft=
    [ "$shape" = wide ] && out=trailers-out/social_wide size=1920x1080
    [ "$name" = engine_live ] && draft=--draft
    if [ ! -f "$matches/$match.replay" ]; then
        target/play/examples/film_scout "$matches" "$(echo "$match" | tr _ ,)"
    fi
    clock=$(awk -v s="$at" 'BEGIN { printf "%d:%04.1f", s / 60, s % 60 }')
    # shellcheck disable=SC2086
    target/play/last_one_dry --replay "$matches/$match.replay" --at "$clock" --seat "$seat" --time "$time" \
        --unseen --record "$out" --settings "$out/settings" --size "$size" $draft --log "$out/$name.jsonl" \
        --drive "wait 1; key space; hud off; $script; rec off; quit" </dev/null >"$out/$name.txt" 2>&1
    echo "shoot: $shape $name filmed"
}

# The flood is staged: seat 0 put in the Titanic's E deck corridor before the front comes.
corridor() {
    target/play/last_one_dry --unseen --wait 300 --size 1080x1920 --record trailers-out/social \
        --settings trailers-out/social/settings --log "trailers-out/social/$1.jsonl" \
        --ship titanic --seats 4 --seed 1292866393 --time night \
        --drive "hud off; fov 78; pace 25; at $2; pace 1; follow; put 0 $3 -5.9 -4.4; look 180 -8; at $4; rec $1; wait $5; rec off; quit" \
        </dev/null >"trailers-out/social/$1.txt" 2>&1
    echo "shoot: tall $1 filmed"
}

chosen() {
    [ "$wanted" = "  " ] && return 0
    case "$wanted" in *" $1 "*) return 0 ;; esac
    return 1
}

mkdir -p trailers-out/social trailers-out/social_wide "$matches"
layers="wait 2.4"
for view in depth normals roughness occlusion stops motion; do layers="$layers; view $view; wait 1.2"; done
layers="$layers; view off; wait 4"
grep -v '^#' "$here/shots.txt" | while read -r shape name match at seat rest; do
    chosen "$name" || continue
    before=$(echo "${rest#*; }" | sed 's/ *|.*//')
    during=$(echo "${rest#*| }" | sed "s/LAYERS/$layers/")
    film "$shape" "$name" "$match" "$at" "$seat" "${rest%%;*}" "$before; rec $name; $during"
done
if chosen corr_front; then corridor corr_front 440 24 441 6; fi
if chosen corr_flood; then corridor corr_flood 446 32 447 10; fi
