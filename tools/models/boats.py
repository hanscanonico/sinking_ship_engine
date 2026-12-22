"""Her boats at their stations, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/boats/boats.blend, which tools/export_assets.py
exports as assets/models/boats.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/boats.py

stowed_boat: a double-ended wooden lifeboat of 1912 stowed on two chocks under its canvas cover: a white
hull clinker built, each strake lapped on the next, a varnished gunwale, rubbing strake, keel and stems,
its grab line looped along it, the cover laced down over the gunwale and drawn up over a ridge pole, two
gripes over it all to the chocks. It is made to the box a boat station's blocker has: LENGTH over its
stems, its stem heads TOP over the deck, BEAM across. Its pivot is on the deck under the middle of its
keel; it lies along X. The game draws a smaller boat, a cutter, scaled to its own box.

boat_davit: a round-bar davit painted white, as her boats hang from: a socket bolted to the deck at her
side, the bar up and curved in over the boat to its head HEAD_IN in and HEAD_UP up, a two-sheaved block
there and its fall down to the boat's hook at FALL_DOWN, a cleat on its bar. Its pivot is on the deck at
the deck's edge; it reaches in toward -Y, the way a part stands out of a wall.
"""

import math
import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    clear,
    cylinder,
    faced,
    join,
    lathe,
    loft,
    mesh,
    move,
    nut_on,
    part,
    prism,
    save,
    side_prism,
    slab,
    spline,
    stage,
    strand,
    triangles,
    tube,
)

# The boat's box: length over its stems, height over the deck of its stem heads, its beam.
LENGTH = 9.0
TOP = 1.5
BEAM = 2.7

# Its keel's height over the deck, on its chocks, and its gunwale's amidships.
KEEL = 0.30
GUNWALE = 1.24

HEAD_IN = 1.8
HEAD_UP = 3.4
FALL_DOWN = 1.5

STRAKES = 10
LAP = 0.012


def half_breadth(u):
    """How far out of her middle line the gunwale is, u from -1 at one stem to 1 at the other."""
    return BEAM * 0.5 * max(0.0, 1.0 - abs(u) ** 2.4) ** 0.55


def sheer(u):
    """The gunwale's height over the deck: rising to the stem heads."""
    return GUNWALE + (TOP - GUNWALE) * abs(u) ** 2.6


def keel(u):
    """The keel's height over the deck: level, and coming up round the forefoot to the stem."""
    rise = max(0.0, (abs(u) - 0.72) / 0.28)
    return KEEL + (TOP - 0.05 - KEEL) * rise**2.2


def hull_point(u, v, side, proud=0.0):
    """A point of the hull's skin: u along it, v from the keel (0) to the gunwale (1), on a side,
    standing proud of it."""
    low, high = keel(u), sheer(u)
    y = half_breadth(u) * (1.0 - (1.0 - v) ** 2.2) ** 0.5
    z = low + (high - low) * v**1.25
    rise = z - (KEEL + 0.55)
    far = math.hypot(y, rise) or 1.0
    y += proud * y / far
    return Vector((u * LENGTH * 0.5, side * y, z + proud * min(0.0, rise) / far))


def stations(count, reach=1.0):
    """Places along the boat, closer toward its stems, where it curves."""
    return [
        reach * math.sin(math.pi * (0.5 * (2.0 * step / count - 1.0))) for step in range(count + 1)
    ]


def planked(side):
    """One side's strakes from keel to gunwale, each lapped over the edge of the one under it."""
    rows = []
    for u in stations(56):
        fade = min(1.0, (1.0 - abs(u)) * 14.0)
        row = [hull_point(u, 0.0, side)]
        for strake in range(STRAKES):
            low, high = strake / STRAKES, (strake + 1) / STRAKES
            if strake:
                row.append(hull_point(u, low - 0.004, side, LAP * fade))
            row.append(hull_point(u, (low + high) / 2, side, LAP * 0.62 * fade))
            row.append(hull_point(u, high, side, LAP * 0.12 * fade))
        rows.append(row)
    skin = loft(rows, first=False, last=False, closed=False)
    return faced(skin, lambda face: (0.0, side, -0.2))


def covering():
    """The canvas over the gunwales up to the ridge pole: hung between its spreaders, its hem scalloped
    by the lacing that draws it down."""
    rows = []
    for index, u in enumerate(stations(84, 0.998)):
        x = u * LENGTH * 0.5
        width = half_breadth(u) + 0.03
        sag = 0.5 - 0.5 * math.cos(2.0 * math.pi * x / 1.45)
        ridge = max(sheer(u) + 0.004, TOP - 0.004 - 0.045 * sag * (1.0 - abs(u) ** 3))
        pull = 0.018 * (0.5 + 0.5 * math.cos(2.0 * math.pi * x / 0.36))
        hem = sheer(u) - 0.085 - pull
        row = []
        for side in (-1.0, 1.0):
            line = []
            for share in (0.0, 0.05, 0.12, 0.2, 0.32, 0.46, 0.6, 0.74, 0.88, 1.0):
                if share <= 0.12:
                    # Down over the gunwale: its hem outside the rail.
                    z = hem + (sheer(u) + 0.014 - hem) * (share / 0.12)
                    y = width + 0.012 * math.sin(math.pi * share / 0.12)
                else:
                    t = (share - 0.12) / 0.88
                    y = width * (1.0 - t) ** 0.94
                    z = sheer(u) + 0.014 + (ridge - sheer(u) - 0.014) * t**0.82
                    z -= 0.03 * sag * math.sin(math.pi * t) * min(1.0, width / 0.6)
                    z += 0.004 * math.sin(x * 13.0 + t * 7.0 + side) * math.sin(math.pi * t)
                line.append(Vector((x, side * y, min(z, TOP))))
            row += line if side < 0 else list(reversed(line))[1:]
        rows.append(row)
        del index
    return faced(loft(rows, first=False, last=False, closed=False), lambda face: (0.0, 0.0, 1.0))


def stowed_boat(at):
    owner = part("stowed_boat", at)
    mesh(owner, "White", join(planked(-1.0), planked(1.0)), 40.0)
    canvas, wood, iron = [covering()], [], []
    for side in (-1.0, 1.0):
        # The gunwale, the rubbing strake under it, both bent round the hull.
        for v, wide, deep, out in ((1.0, 0.03, 0.042, 0.016), (0.862, 0.016, 0.02, 0.012)):
            rows = []
            for u in stations(60, 0.988):
                p = hull_point(u, v, side, out)
                y, z = p.y, p.z - (0.03 if v == 1.0 else 0.0)
                rows.append(
                    [
                        (p.x, y + side * wide * a, z + deep * b)
                        for a, b in (
                            (-1.0, -0.8),
                            (0.5, -1.0),
                            (1.0, -0.4),
                            (1.0, 0.4),
                            (0.5, 1.0),
                            (-1.0, 0.8),
                        )
                    ]
                )
            wood.append(loft(rows))
        # The grab line, looped from becket to becket along her side.
        line, count = [], 9
        for k in range(count * 8 + 1):
            u = -0.78 + 1.56 * k / (count * 8)
            hang = math.sin(math.pi * (k % 8) / 8)
            line.append(hull_point(u, 0.835 - 0.17 * hang, side, 0.028 + 0.012 * hang))
        canvas.append(strand(line, 0.0105, 14.0))
        for k in range(count + 1):
            p = hull_point(-0.78 + 1.56 * k / count, 0.838, side, 0.02)
            iron.append(
                slab(
                    p.x - 0.016,
                    p.x + 0.016,
                    p.y - 0.014,
                    p.y + 0.014,
                    p.z - 0.012,
                    p.z + 0.03,
                    0.004,
                )
            )
    # The keel, up into her stem and her sternpost.
    spine = []
    for u in stations(72, 0.9995):
        p = hull_point(u, 0.0, 1.0)
        ahead = hull_point(min(1.0, u + 0.01), 0.0, 1.0) - hull_point(max(-1.0, u - 0.01), 0.0, 1.0)
        down = Vector((ahead.z, 0.0, -ahead.x)).normalized()
        if down.z > 0.0 or (abs(u) > 0.97 and down.x * u < 0.0):
            down = -down
        outer = p + down * 0.062
        reach = LENGTH * 0.5
        outer.x = max(-reach, min(reach, outer.x))
        inner = p - down * 0.02
        spine.append(
            [
                (inner.x, -0.034, inner.z),
                (outer.x, -0.026, outer.z),
                (outer.x, 0.026, outer.z),
                (inner.x, 0.034, inner.z),
            ]
        )
    wood.append(loft(spine))
    for side in (-1.0, 1.0):
        # Its lifting hooks' eyes, standing through the cover.
        x = side * LENGTH * 0.5 * 0.8
        ring = [
            (
                x + 0.03 * math.cos(2 * math.pi * k / 12),
                0.0,
                TOP - 0.036 + 0.03 * math.sin(2 * math.pi * k / 12),
            )
            for k in range(12)
        ]
        iron.append(tube(ring, 0.0095, 6, closed=True))
    # The chocks it sits on, hollowed to the hull, on a sole; the gripes drawn over it down to them.
    for x in (-2.6, 2.6):
        u = x / (LENGTH * 0.5)
        outline = [(-0.66, 0.05), (0.66, 0.05), (0.64, 0.16), (0.6, 0.3)]
        half = [hull_point(u, 0.36 * (1.0 - k / 9) ** 1.4, 1.0) for k in range(10)]
        outline += [(p.y, p.z - 0.008) for p in half] + [
            (-p.y, p.z - 0.008) for p in reversed(half)
        ]
        outline += [(-0.6, 0.3), (-0.64, 0.16)]
        for shift in (-0.08, 0.08):
            wood.append(side_prism(outline, 0.07, x + shift, 0.006))
        wood.append(slab(x - 0.15, x + 0.15, -0.72, 0.72, 0.0, 0.05, 0.006))
        for y in (-0.42, 0.42):
            wood.append(slab(x - 0.045, x + 0.045, y - 0.03, y + 0.03, 0.05, 0.2, 0.004))
        for y in (-0.69, 0.69):
            iron.append(nut_on((x + 0.11, y, 0.05), 0.026, 0.008))
            iron.append(nut_on((x - 0.11, y, 0.05), 0.026, 0.008))
        ridge = max(
            sheer(u) + 0.004, TOP - 0.004 - 0.045 * (0.5 - 0.5 * math.cos(2.0 * math.pi * x / 1.45))
        )
        rows = []
        path = [
            (0.7, 0.05),
            (0.708, 0.24),
            *((p.y + 0.02, p.z) for p in (hull_point(u, v, 1.0, 0.02) for v in (0.28, 0.42, 0.6))),
            (hull_point(u, 0.86, 1.0, 0.03).y + 0.022, hull_point(u, 0.86, 1.0).z),
            (half_breadth(u) + 0.052, sheer(u) - 0.02),
            (half_breadth(u) + 0.03, sheer(u) + 0.022),
            (half_breadth(u) * 0.52, sheer(u) + 0.02 + (ridge - sheer(u)) * 0.62),
        ]
        path = path + [(0.0, min(TOP, ridge + 0.004))] + [(-y, z) for y, z in reversed(path)]
        for y, z in path:
            rows.append(
                [
                    (x - 0.032, y, z),
                    (x + 0.032, y, z),
                    (x + 0.032, y * 0.997, z - 0.004),
                    (x - 0.032, y * 0.997, z - 0.004),
                ]
            )
        canvas.append(loft(rows))
        for y in (-0.7, 0.7):
            iron.append(tube([(x, y, 0.05), (x, y, 0.22)], 0.012, 8))
            iron.append(slab(x - 0.038, x + 0.038, y - 0.012, y + 0.012, 0.17, 0.25, 0.005))
    mesh(owner, "Canvas", join(*canvas), 55.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    return owner


def block(at, tall, sheaves):
    """A tackle's wooden-shelled block hung by its strop, its sheaves on a pin across it."""
    x, y, z = at
    shell = []
    for k in range(sheaves + 1):
        off = (k - sheaves / 2) * 0.03
        cheek = [
            (tall * 0.42 * math.cos(a), tall * 0.5 * math.sin(a))
            for a in (2 * math.pi * s / 16 for s in range(16))
        ]
        shell.append(move(prism(cheek, 0.011, "X", 0.003, 1), (x + off, y, z)))
    wheels = [
        move(
            cylinder(tall * 0.34, 0.016, 18, "X", 0.0, -0.008),
            (x + (k - (sheaves - 1) / 2) * 0.03, y, z),
        )
        for k in range(sheaves)
    ]
    pin = move(
        cylinder(0.011, 0.03 * (sheaves + 1.1), 10, "X", 0.002, -0.015 * (sheaves + 1.1)), (x, y, z)
    )
    strop = [
        (x, y + tall * 0.45 * math.cos(a), z + tall * 0.54 * math.sin(a))
        for a in (2 * math.pi * s / 20 for s in range(20))
    ]
    return [*shell, *wheels, pin, tube(strop, 0.0085, 6, closed=True)]


def boat_davit(at):
    owner = part("boat_davit", at)
    white, iron, rope = [], [], []
    # The bar, drawn down toward its head: straight up from its socket, then over in a quarter ellipse.
    bend = 2.3
    path, girth = (
        [Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.0, 1.1)), Vector((0.0, 0.0, bend))],
        [0.078, 0.078, 0.077],
    )
    for step in range(1, 25):
        share = step / 24
        angle = share * math.pi * 0.5
        path.append(
            Vector(
                (
                    0.0,
                    -HEAD_IN * (1.0 - math.cos(angle)),
                    bend + (HEAD_UP + 0.2 - bend) * math.sin(angle),
                )
            )
        )
        girth.append(0.077 - 0.022 * share)
    path.append(path[-1] + Vector((0.0, -0.07, -0.022)))
    girth.append(0.05)
    path.append(path[-1] + Vector((0.0, -0.05, -0.036)))
    girth.append(0.034)
    rows = []
    for index, point in enumerate(path):
        ahead = (path[min(index + 1, len(path) - 1)] - path[max(index - 1, 0)]).normalized()
        across = Vector((1.0, 0.0, 0.0))
        other = ahead.cross(across)
        rows.append(
            [
                point + girth[index] * (math.cos(a) * across + math.sin(a) * other)
                for a in (2 * math.pi * k / 20 for k in range(20))
            ]
        )
    white.append(loft(rows))
    socket = [
        (0.17, 0.0),
        (0.17, 0.02),
        (0.165, 0.028),
        (0.128, 0.034),
        (0.118, 0.05),
        (0.112, 0.27),
        (0.122, 0.28),
        (0.122, 0.312),
        (0.112, 0.32),
        (0.078, 0.322),
    ]
    white.append(lathe(socket, 32))
    for k in range(6):
        angle = 2 * math.pi * k / 6
        iron.append(nut_on((0.146 * math.cos(angle), 0.146 * math.sin(angle), 0.03), 0.03, 0.01))
    white.append(
        lathe(
            [
                (0.077, bend - 0.12),
                (0.092, bend - 0.115),
                (0.092, bend - 0.055),
                (0.077, bend - 0.05),
            ],
            24,
        )
    )
    # The block at its head on a shackle, the hook block its fall comes down to.
    head = path[-3]
    eye = [
        (0.0, -HEAD_IN + 0.034 * math.cos(a), head.z - 0.082 + 0.034 * math.sin(a))
        for a in (2 * math.pi * k / 14 for k in range(14))
    ]
    iron.append(tube(eye, 0.011, 8, closed=True))
    iron += block((0.0, -HEAD_IN, head.z - 0.235), 0.21, 2)
    iron += block((0.0, -HEAD_IN, FALL_DOWN + 0.19), 0.18, 2)
    hook = spline(
        [
            (0.0, -HEAD_IN, FALL_DOWN + 0.1),
            (0.0, -HEAD_IN - 0.004, FALL_DOWN + 0.055),
            (0.0, -HEAD_IN + 0.036, FALL_DOWN + 0.02),
            (0.0, -HEAD_IN + 0.03, FALL_DOWN - 0.022),
            (0.0, -HEAD_IN - 0.012, FALL_DOWN - 0.028),
            (0.0, -HEAD_IN - 0.042, FALL_DOWN + 0.004),
        ],
        4,
    )
    iron.append(tube(hook, 0.0125, 8))
    # The fall: its parts of manila between the blocks, its hauling part down to the cleat on the bar.
    for x in (-0.015, 0.015):
        for off in (-0.06, 0.06):
            rope.append(
                tube(
                    [
                        (x, -HEAD_IN + off, head.z - 0.24),
                        (x * 1.2, -HEAD_IN + off * 0.86, FALL_DOWN + 0.2),
                    ],
                    0.0105,
                    6,
                )
            )
    lead = [
        (0.016, -HEAD_IN + 0.066, head.z - 0.23),
        (0.05, -0.7, head.z - 0.5),
        (0.09, -0.12, bend - 0.2),
        (0.1, -0.012, 1.3),
    ]
    rope.append(tube(spline(lead, 6), 0.0105, 6))
    iron.append(slab(0.07, 0.108, -0.024, 0.024, 1.12, 1.2, 0.006))
    horn = spline(
        [
            (0.103, 0.0, 1.0),
            (0.12, 0.0, 1.06),
            (0.124, 0.0, 1.16),
            (0.12, 0.0, 1.26),
            (0.103, 0.0, 1.32),
        ],
        3,
    )
    iron.append(tube(horn, 0.0145, 8))
    for k in range(4):
        z = 1.085 + k * 0.05
        turn_ = [
            (
                0.112 + 0.026 * math.cos(a),
                0.05 * math.sin(a),
                z + 0.03 * math.sin(a) * (1 if k % 2 else -1),
            )
            for a in (2 * math.pi * s / 14 for s in range(14))
        ]
        rope.append(tube(turn_, 0.0098, 6, closed=True))
    mesh(owner, "White", join(*white), 45.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    mesh(owner, "Canvas", join(*rope), 60.0)
    return owner


clear()
stage()
places = (
    (stowed_boat, (0.0, 0.0, 0.0)),
    (boat_davit, (LENGTH * 0.5 - 0.7, HEAD_IN, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("boats")
