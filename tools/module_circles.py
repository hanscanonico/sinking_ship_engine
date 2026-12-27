#!/usr/bin/env python3
"""No modules of a crate that need each other in a circle: `python tools/module_circles.py`.

A crate's module is a file or a folder of its `src`, and it needs another it names by
`crate::other` or, from its first file, `super::other`; tests are left out. In a circle none can be read,
tested or moved without all the others (ADR 0580). A line a circle, with links that would open it
and what each is for, and exit 1. The sim keeps the reference's own: it is held to no more.
"""

import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Modules in circles, as the C# the sim translates file for file has them (docs/porting.md).
KEPT = {"game/sim": 56}
TESTS = re.compile(r"^#\[cfg\(test\)\]\n(?:pub(?:\([^)]*\))? )?mod \w+ \{.*?^\}", re.M | re.S)
COMMENT = re.compile(r"^\s*//.*$", re.M)
USED = re.compile(r"\buse (crate|super)::([^;]+);")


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


def named(text, modules, first):
    """Each module a file names, and what of it."""
    text = COMMENT.sub("", TESTS.sub("", text))
    found, called = defaultdict(set), {}
    for root, tree in USED.findall(text):
        if root == "super" and not first:
            continue
        for path in leaves(tree):
            module, last = path[0].split(" as ")[0], path[-1]
            if module not in modules:
                continue
            what, _, other = last.partition(" as ")
            if len(path) == 1 or what == "self":
                called[other or module] = module
                found[module].update()
            else:
                found[module].add(what)
    text = USED.sub("", text)
    roots = r"(?:crate|super)" if first else "crate"
    for module, what in re.findall(rf"\b{roots}::(\w+)::(\w+)", text):
        if module in modules:
            found[module].add(what)
    for name, module in called.items():
        found[module].update(re.findall(rf"(?<![\w:.]){name}::(\w+)", text))
    return found


def links(crate):
    """By module, what it needs: other modules, and the names it takes from each."""
    source = crate / "src"
    module_of = {
        f: f.relative_to(source).parts[0].removesuffix(".rs") for f in source.rglob("*.rs")
    }
    modules = set(module_of.values()) - {"lib", "main", "bin"}
    found = {module: defaultdict(set) for module in sorted(modules)}
    for file, module in sorted(module_of.items()):
        inside = file.relative_to(source).parts
        if module not in modules or file.name == "tests.rs" or "tests" in inside:
            continue
        first = len(inside) == 1 or inside[1:] == ("mod.rs",)
        for other, names in named(file.read_text(encoding="utf-8"), modules, first).items():
            if other != module:
                found[module][other] |= names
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
    crates = sorted(c.parent.parent for c in ROOT.glob("*/*/src/lib.rs"))
    wrong = []
    for crate in crates:
        name = crate.relative_to(ROOT).as_posix()
        found = links(crate)
        sets = circles(found)
        count = sum(map(len, sets))
        if count <= KEPT.get(name, 0):
            continue
        wrong.append(f"{name}: {count} modules in circles, {KEPT.get(name, 0)} allowed (ADR 0580)")
        for circle in sets:
            wrong.append("  " + ", ".join(circle))
            for a, b, names in openers(found, circle):
                wrong.append(f"    {a} needs {b} for {', '.join(names) or 'its name alone'}")
    print("\n".join(wrong) or f"module_circles: {len(crates)} crates, none but the sim's own")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
