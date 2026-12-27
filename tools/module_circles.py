#!/usr/bin/env python3
"""No modules of a crate that need each other in a circle: `python tools/module_circles.py`.

The files and folders of a crate's `src` are held to it, and so are those of each folder in it: one needs
another it names by `crate::` or `super::`. Tests are left out, and so is what a folder and its own
files need of each other. In a circle none can be read, tested or moved without all the others (ADR
0580). A line a circle, with links that would open it and what each is for, and exit 1. The sim
keeps the reference's own: it is held to no more.
"""

import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Modules in circles, as the C# the sim translates file for file has them (docs/porting.md).
KEPT = {"game/sim/src": 56, "game/sim/src/ai": 6, "game/sim/src/sinking": 13}
TESTS = re.compile(r"^#\[cfg\(test\)\]\n(?:pub(?:\([^)]*\))? )?mod \w+ \{.*?^\}", re.M | re.S)
ROOTS = {"lib", "main", "bin", "mod"}
COMMENT = re.compile(r"^\s*//.*$", re.M)
USED = re.compile(r"\buse ((?:crate|super)::[^;]+);")
INLINE = re.compile(r"\b(?:crate|super)(?:::\w+)+")


def split(listed):
    """The parts of `a, b::{c, d}` between its outer commas."""
    parts, depth, part = [], 0, ""
    for letter in listed:
        depth += (letter == "{") - (letter == "}")
        if letter == "," and depth == 0:
            parts.append(part)
            part = ""
        else:
            part += letter
    return [p.strip() for p in [*parts, part] if p.strip()]


def leaves(tree, path=()):
    """Every path a `use` names, each a tuple of its names; one renamed as (…, `name as other`)."""
    head, brace, rest = tree.strip().partition("{")
    path += tuple(name.strip() for name in head.split("::") if name.strip())
    if not brace:
        yield path
        return
    for part in split(rest.rstrip()[:-1]):
        yield from leaves(part, path)


def whole(path, own):
    """A path from its crate's root, as the module `own` names it."""
    if path[0] == "crate":
        return path[1:]
    ups = next((i for i, name in enumerate(path) if name != "super"), len(path))
    return own[: len(own) - ups] + path[ups:]


def named(text, own):
    """Each path from the crate's root that a file names, once each, and the names met of it."""
    text = COMMENT.sub("", TESTS.sub("", text))
    found, called = defaultdict(set), {}
    for tree in USED.findall(text):
        for path in leaves(tree):
            what, _, other = path[-1].partition(" as ")
            path = whole((*path[:-1], what), own)
            if what == "self":
                path = path[:-1]
            found[path].update()
            if path:
                called[other or path[-1]] = path
    text = USED.sub("", text)
    for path in INLINE.findall(text):
        found[whole(tuple(path.split("::")), own)].update()
    for name, path in called.items():
        found[path].update(re.findall(rf"(?<![\w:.]){name}::(\w+)", text))
    return found


def links(folder, source=None):
    """By module of a folder, what it needs: others of the folder, and the names it takes."""
    source = source or folder
    inside = folder.relative_to(source).parts
    within = {}
    for file in sorted(folder.rglob("*.rs")):
        parts = file.relative_to(folder).parts
        if "tests" not in parts and file.name != "tests.rs":
            within[file] = parts[0].removesuffix(".rs")
    found = {module: defaultdict(set) for module in sorted({*within.values()} - ROOTS)}
    for file, module in within.items():
        if module not in found:
            continue
        own = file.relative_to(source).with_suffix("").parts
        own = own[:-1] if own[-1] == "mod" else own
        for path, names in named(file.read_text(encoding="utf-8"), own).items():
            there = path[len(inside) :]
            if path[: len(inside)] != inside or not there or there[0] not in found:
                continue
            if there[0] != module:
                names = names if len(there) == 1 else {there[-1]}
                found[module][there[0]] |= names
    return found


def reached(found, start):
    seen, ahead = set(), [start]
    while ahead:
        for other in found[ahead.pop()]:
            if other not in seen:
                seen.add(other)
                ahead.append(other)
    return seen


def circles(found):
    """The sets of modules that each reach all the others."""
    reach = {module: reached(found, module) for module in found}
    done, sets = set(), []
    for module in found:
        if module in done or module not in reach[module]:
            continue
        circle = {other for other in reach[module] if module in reach[other]}
        done |= circle
        sets.append(sorted(circle))
    return sets


def openers(found, circle):
    """Links that open it, those that take the fewest names first: a set, not the smallest."""
    left = {a: {b: names for b, names in found[a].items() if b in circle} for a in circle}
    cut = []
    while rest := [c for c in circles(left) if len(c) > 1]:
        inside = [(len(left[a][b]), a, b) for c in rest for a in c for b in left[a] if b in c]
        _, a, b = min(inside)
        cut.append((a, b, sorted(left[a].pop(b))))
    return cut


def main():
    wrong, held = [], 0
    for source in sorted(root.parent for root in ROOT.glob("*/*/src/lib.rs")):
        for folder in [source, *sorted(f for f in source.rglob("*") if f.is_dir())]:
            name = folder.relative_to(ROOT).as_posix()
            found = links(folder, source)
            sets = circles(found)
            count, kept = sum(map(len, sets)), KEPT.get(name, 0)
            held += 1
            if count <= kept:
                continue
            wrong.append(f"{name}: {count} modules in circles, {kept} allowed (ADR 0580)")
            for circle in sets:
                wrong.append("  " + ", ".join(circle))
                for a, b, names in openers(found, circle):
                    wrong.append(f"    {a} needs {b} for {', '.join(names) or 'its name alone'}")
    print("\n".join(wrong) or f"module_circles: {held} folders, no circle but the sim's own")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
