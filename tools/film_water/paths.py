"""How her pieces and funnels lie through the shots a sea is simulated about: paths.json (ADR 0398).

    python tools/film_water/paths.py LOG THING[,THING] SHOT...

LOG is what the studio told (`--studio`, docs/tools/film.md) while each SHOT was filmed whole:
at each frame kept, a `studio: lies` line. A THING is a piece of her (`fore`, `after`) or a funnel
(`funnel_1`, the foremost). A SHOT cut on another without a break (its `at` null) is
told after it, and its seconds run on from the first's. Kept for each: its seconds, and by thing
each second's place and turn (x y z, x y z w) in the sea's metres.
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PATHS = os.path.join(HERE, "paths.json")
REEL = os.path.join(HERE, "../../assets/film/intro.json")
# Seconds between those kept, at the least: they are gone between evenly.
APART = 1.0 / 16.0


def told(log):
    """By shot, what the log has of it, each second once."""
    shots, now = {}, []
    with open(log, encoding="utf8", errors="replace") as file:
        for line in file:
            lies = re.search(r"studio: lies (\{.*\})", line)
            if lies:
                now.append(json.loads(lies[1]))
            filmed = re.search(r"studio: (\S+) filmed", line)
            if filmed:
                shots.setdefault(filmed[1], []).extend(now)
                now = []
    return shots


def main():
    log, kept, *names = sys.argv[1:]
    shots = told(log)
    with open(REEL, encoding="utf8") as file:
        reel = {shot["name"]: shot for shot in json.load(file)["shots"]}
    ways, runs = {}, 0.0
    for name in names:
        # The studio plays what a shot is cut on first: the last run through it is its own.
        lines = shots[name]
        starts = max(k for k, line in enumerate(lines) if k == 0 or line["at"] < lines[k - 1]["at"])
        last = -1.0
        for line in lines[starts:]:
            if line["at"] - last < APART:
                continue
            last = line["at"]
            things = {"fore": line["pieces"][2], "after": line["pieces"][1]}
            things |= {f"funnel_{k + 1}": lies for k, lies in enumerate(line["funnels"])}
            for thing in kept.split(","):
                lies = things[thing]
                row = [round(runs + last, 3), *(round(v, 5) for v in lies)]
                ways.setdefault(thing, []).append(row)
        runs += reel[name]["seconds"]
    paths = {}
    if os.path.exists(PATHS):
        with open(PATHS, encoding="utf8") as file:
            paths = json.load(file)
    paths[names[0]] = ways
    with open(PATHS, "w", encoding="utf8", newline="\n") as file:
        rows = []
        for shot, things in sorted(paths.items()):
            each = [f'  "{thing}": {json.dumps(way)}' for thing, way in sorted(things.items())]
            rows.append(f' "{shot}": {{\n' + ",\n".join(each) + "\n }")
        file.write("{\n" + ",\n".join(rows) + "\n}\n")
    print(f"{names[0]}: {', '.join(f'{thing} {len(way)}' for thing, way in ways.items())}")


if __name__ == "__main__":
    main()
