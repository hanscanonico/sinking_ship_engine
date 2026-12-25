"""The intro film's cut (assets/film/intro.json), as its effects and its music are written to it."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SHOTS = {
    shot["name"]: shot
    for shot in json.loads((ROOT / "assets/film/intro.json").read_text("utf8"))["shots"]
}
SHUTS = 10.7  # seconds into "gone" at which the sea closes over her
CLIMBS = 1.7  # seconds a rocket takes to burst, as the film draws it


def parts(name):
    """The second of a shot at which her back goes: its halves swing apart from then."""
    return SHOTS[name]["gape"]["by"][0][0]


def dips(name):
    """Her lamps faltering, all of them or some: when, and for how long; out for good has no end."""
    looks, out = SHOTS[name]["looks"], []
    for keys in (looks.get("mains", [[0, 1]]), *(one["share"] for one in looks.get("failing", ()))):
        for before, low, after in zip(keys, keys[1:], keys[2:], strict=False):
            if low[1] < 0.6 * min(before[1], after[1]):
                out.append((before[0], after[0] - before[0]))
        if len(keys) > 1 and keys[-1][1] == 0:
            out.append((keys[-1][0], None))
    return sorted(out, key=lambda dip: dip[0])


def act(name):
    """Each shot's first second in an act of its music, and the act's last."""
    out, at = {}, None
    for shot in SHOTS.values():
        if shot.get("score") == name:
            at = 0.0
        elif shot.get("score") and at is not None:
            break
        if at is not None:
            out[shot["name"]] = at
            at += shot["seconds"]
    out["end"] = at
    return out


def shares(seed, count):
    """`drawing::maths::Draws`: the first shares it draws from a seed."""
    whole = (1 << 64) - 1
    state = (seed + 0x9E3779B97F4A7C15) & whole
    state = ((state ^ (state >> 30)) * 0xBF58476D1CE4E5B9) & whole
    state = ((state ^ (state >> 27)) * 0x94D049BB133111EB) & whole
    state ^= state >> 31
    out = []
    for _ in range(count):
        state ^= state >> 12
        state = (state ^ (state << 25)) & whole
        state ^= state >> 27
        out.append(((state * 0x2545F4914F6CDD1D & whole) >> 40) / (1 << 24))
    return out


def arcs(name):
    """When each arc of a shot strikes and how hard, 0 to 1, as `intro/sparks.rs` draws them."""
    out = []
    for sparks in SHOTS[name].get("sparks", ()):
        for i in range(sparks["arcs"]):
            drawn = shares(0xA2C + i * 5381 + sparks["arcs"], 3)
            late, hard = (drawn[0], drawn[2]) if i else (0.0, drawn[1])
            out.append((sparks["from"] + sparks["seconds"] * late, 0.35 + 0.65 * hard))
    return sorted(out)
