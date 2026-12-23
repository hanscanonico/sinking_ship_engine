#!/usr/bin/env python3
"""Every library with the same features whichever crates are built: `python tools/feature_sets.py`.

Cargo gives a library the features asked of it by the crates chosen with `-p`, and builds it, and
all that stands on it, again for another set of features (ADR 0380). Here each crate chosen alone,
to build and to test, is held to the features the whole workspace gives its libraries. A line a
library that differs, and exit 1: ask for the missing features in Cargo.toml's
[workspace.dependencies], or in the crate itself.
"""

import json
import os
import subprocess
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
# What the sessions build for; the features differ by platform, and one is enough to hold.
TARGET = "x86_64-pc-windows-gnullvm"
# Seldom built alone, and little stands on them: what they would ask for costs more than it saves.
LOOSE = {"shell", "shoal_asset", "shoal_audio", "shoal_ui", "sound"}
BUILD = "normal,build"
TEST = "normal,build,dev"


def cargo(*arguments):
    done = subprocess.run(
        ["cargo", *arguments],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if done.returncode != 0:
        sys.exit(done.stderr)
    return done.stdout


def features(choice, edges):
    """Each package in the choice's tree, and the features it is built with."""
    form = ["--prefix", "none", "--format", "{p}|{f}", "--target", TARGET]
    found = defaultdict(set)
    for line in cargo("tree", "--locked", *choice, "--edges", edges, *form).splitlines():
        package, bar, said = line.replace(" (*)", "").partition("|")
        if bar:
            found[package.split(" (")[0]].update(filter(None, said.split(",")))
    return found


def main():
    packages = json.loads(cargo("metadata", "--no-deps", "--format-version", "1"))["packages"]
    held = sorted(p["name"] for p in packages if p["name"] not in LOOSE)
    asked = [(["--workspace"], TEST)]
    asked += [(["-p", name], edges) for name in held for edges in (BUILD, TEST)]
    with ThreadPoolExecutor(8) as pool:
        whole, *trees = pool.map(lambda a: features(*a), asked)
    wrong = []
    for name, alone, tested in zip(held, trees[::2], trees[1::2], strict=True):
        for package in alone:
            for how, tree in (("built", alone), ("tested", tested)):
                lacks = sorted(whole[package] - tree[package])
                if lacks:
                    wrong.append(
                        f"{name} {how} alone has {package} without {', '.join(lacks)},"
                        " which the whole game has"
                    )
    print("\n".join(wrong) or f"feature_sets: {len(held)} crates share their libraries")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
