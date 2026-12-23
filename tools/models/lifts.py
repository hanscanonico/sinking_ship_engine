"""Her passenger lifts, built in Blender: exec this file in the live Blender (it reads kit.py beside it), or
run it headless, and it writes art/models/lifts/lifts.blend, which tools/export_assets.py exports as
assets/models/lifts.glb (ADR 0392). Drawn from photographs of the Olympic's two lift entrances.

    blender -b --factory-startup -P tools/models/lifts.py

A front stands on its wall's face (Y = 0) at the middle of its gate, on the floor, toward -Y; its lining
runs through the wall. A car's pivot is the middle of its floor, its gate at -Y. A leaf hangs in the
gate's own plane, alike from either side, so a gate's other leaf is the same one turned half round.

First class, three side by side:
  lift_bay            BAY of the oak front: an arch between fluted pilasters under a pointed pediment, the
                      dial of its landings on the left one, a push under it.
  lift_bay_middle     as it, under a rounded pediment with a carved cartouche.
  lift_leaf           half the wrought-iron gate, scrolled, its head a quarter of the arch. Pivot: the
                      foot of its meeting edge; it runs to +X, into the wall as the gate opens.
  lift_car            white panelled, a leather seat along its back, brass rails, a red carpet.
Second class, one alone:
  second_lift_front   an oak doorcase with a frieze and a deep cornice.
  second_lift_leaf    half its door, an oval light in it. Pivot: its hinge at the sill; it runs to +X.
  second_lift_car     oak panelled, a plain bench.
Either:
  lift_pointer        the dial's hand. Pivot: its tip, on the dial.
  lift_cables         a metre of a car's four ropes, drawn out from its roof to the head of its shaft.
  lift_guide          a metre of the rail a car runs on, standing out of the shaft's side.
  lift_gear           a winding engine: motor, worm box, brake and sheave on their bed.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    arc,
    band,
    bolted,
    clear,
    cushion,
    cylinder,
    faced,
    fielded,
    join,
    lathe,
    leaf,
    loft,
    mesh,
    moulded,
    move,
    part,
    rounded,
    save,
    slab,
    spline,
    stage,
    triangles,
    tube,
)

# The first class's gate: its opening, its arch, the wall it stands in, a bay of its front.
WIDE, HIGH, DEEP = 1.0625, 2.1, 0.21875
R = WIDE / 2
SPRING = HIGH - R
BAY, TOP = 1.875, 2.55
BOARD = 0.014
SLOT = (DEEP / 2 - 0.025, DEEP / 2 + 0.025)
# The second class's.
DOOR, DOOR_DEEP = 1.0, 0.25
CASE, CASE_TOP = 0.78, 2.42
# Half a car, wide and deep, and how high it is within.
FIRST, SECOND = (0.86, 1.0), (0.675, 0.925)
WITHIN = 2.3
FRONT = 0.018
# The dial: its middle on its wall, its height, how far apart its landings are and its hand's travel.
DIAL_FOOT, DIAL_STEP = 1.6, 0.0725


def solid(outline, front, back, ease=0.003):
    """A convex (x, z) outline standing from a depth to another along Y, its front edge eased."""
    middle = (
        sum(x for x, _ in outline) / len(outline),
        sum(z for _, z in outline) / len(outline),
    )

    def loop_at(depth, inward):
        points = []
        for x, z in outline:
            way = Vector((middle[0] - x, middle[1] - z))
            step = way.normalized() * inward if way.length > 1e-6 else way
            points.append((x + step.x, depth, z + step.y))
        return points

    return loft([loop_at(front, ease), loop_at(front + ease, 0.0), loop_at(back, 0.0)])


def run(x0, x1, profile, back=0.0):
    """A straight moulding from x0 to x1: its profile's (out, z) points, out of the wall at `back`."""
    return loft([[(x, back - out, z) for out, z in profile] for x in (x0, x1)])


def girdle(x0, x1, face, profile):
    """A moulding round three sides of a pilaster standing `face` out: (out, z) rows, foot to head."""
    return loft(
        [
            [
                (x0 - out, 0.0, z),
                (x0 - out, -face - out, z),
                (x1 + out, -face - out, z),
                (x1 + out, 0.0, z),
            ]
            for out, z in profile
        ]
    )


def stations(foot=0.0, steps=20, corners=()):
    """Places round the arch from one jamb's foot to the other's: a middle and the way out of it."""
    angles = sorted({180.0 * k / steps for k in range(steps + 1)} | set(corners), reverse=True)
    ways = [(math.cos(math.radians(a)), math.sin(math.radians(a))) for a in angles]
    return [((-1.0, 0.0), foot), *((way, SPRING) for way in ways), ((1.0, 0.0), foot)]


def around(profile, foot=0.0, steps=20):
    """A profile of (radius, y) points carried round the arch and down its jambs."""
    return loft(
        [
            [(way[0] * radius, y, z + way[1] * radius) for radius, y in profile]
            for way, z in stations(foot, steps)
        ]
    )


def cut_board(half, top, radius, front, back, foot=0.0):
    """A board to a rectangle's edge with the arch cut out of it."""
    corner = math.degrees(math.atan2(top - SPRING, half))
    inner, outer = [], []
    for way, z in stations(foot, 20, (corner, 180.0 - corner)):
        inner.append((way[0] * radius, z + way[1] * radius))
        reach = min(
            half / abs(way[0]) if abs(way[0]) > 1e-9 else math.inf,
            (top - z) / way[1] if way[1] > 1e-9 else math.inf,
        )
        outer.append((way[0] * reach, z + way[1] * reach))
    return band(inner, outer, front, back)


def fluted(x, half, out, z0, z1, flutes=5):
    """A pilaster's shaft, its flutes cut round."""
    margin, line = 0.012, [(x - half, 0.0), (x - half, -out)]
    pitch = (2 * half - 2 * margin) / flutes
    for flute in range(flutes):
        middle = x - half + margin + (flute + 0.5) * pitch
        for step in range(5):
            angle = math.pi * step / 4
            line.append(
                (
                    middle - 0.36 * pitch * math.cos(angle),
                    -out + 0.36 * pitch * math.sin(angle) * 0.9,
                )
            )
    line += [(x + half, -out), (x + half, 0.0)]
    return loft([[(a, b, z) for a, b in line] for z in (z0, z1)])


def pilaster(x):
    """A fluted pilaster on its plinth, a moulded cap and a block of the entablature over it."""
    half, out = 0.09, 0.04
    x0, x1 = x - half, x + half
    return [
        slab(x0 - 0.018, x1 + 0.018, -out - 0.018, 0.0, 0.0, 0.2, 0.004, 2),
        girdle(
            x0,
            x1,
            out,
            [
                (0.016, 0.2),
                (0.02, 0.207),
                (0.02, 0.218),
                (0.014, 0.225),
                (0.006, 0.229),
                (0.006, 0.236),
                (0.011, 0.241),
                (0.011, 0.249),
                (0.004, 0.255),
                (0.0, 0.262),
            ],
        ),
        fluted(x, half, out, 0.26, 1.905),
        girdle(
            x0,
            x1,
            out,
            [
                (0.0, 1.9),
                (0.007, 1.905),
                (0.009, 1.913),
                (0.007, 1.921),
                (0.0, 1.926),
                (0.0, 1.985),
                (0.005, 1.99),
                (0.005, 1.998),
                (0.016, 2.018),
                (0.02, 2.028),
                (0.02, 2.052),
                (0.012, 2.054),
                (0.012, 2.15),
                (0.02, 2.156),
                (0.024, 2.17),
                (0.036, 2.176),
                (0.036, 2.192),
                (0.0, 2.194),
            ],
        ),
    ]


CORNICE = [
    (0.0, 0.0),
    (0.02, 0.0),
    (0.024, 0.01),
    (0.036, 0.016),
    (0.042, 0.026),
    (0.056, 0.03),
    (0.066, 0.046),
    (0.07, 0.05),
    (0.07, 0.062),
    (0.0, 0.062),
]
BED, RISE, SPREAD = 2.19, 0.223, 0.86


def raked(height, steps):
    """A pediment's cornice over a line of heights from end to end, cut plumb."""
    rows = []
    for step in range(steps + 1):
        x = -SPREAD + 2 * SPREAD * step / steps
        rows.append([(x, -BOARD - out, height(x) + up) for out, up in CORNICE])
    return loft(rows)


def keystone(top):
    foot = HIGH - 0.016
    face = [(-0.042, foot), (0.042, foot), (0.064, top), (-0.064, top)]
    inner = [(-0.026, foot + 0.02), (0.026, foot + 0.02), (0.044, top - 0.02), (-0.044, top - 0.02)]
    return [
        solid(face, -0.062, 0.0, 0.004),
        solid(inner, -0.068, -0.06, 0.004),
        slab(-0.074, 0.074, -0.074, 0.0, top, top + 0.016, 0.003, 2),
    ]


def stroke(points, wide, y):
    """A flat band of ink along a line of (x, z) points, looking to -Y."""
    bm, line, rows = bmesh.new(), [Vector(point) for point in points], []
    for k, point in enumerate(line):
        ahead = (line[min(k + 1, len(line) - 1)] - line[max(k - 1, 0)]).normalized()
        aside = Vector((-ahead.y, ahead.x)) * wide / 2
        rows.append([bm.verts.new((q.x, y, q.y)) for q in (point - aside, point + aside)])
    for low, high in zip(rows, rows[1:]):
        bm.faces.new((low[0], low[1], high[1], high[0]))
    return faced(bm, lambda _: (0.0, -1.0, 0.0))


def lettered(words, x, z, high, y):
    """Plain capitals about a middle, `high` tall, as a dial is lettered."""
    w = 0.15

    def round_(cx, cz, rx, rz, a0, a1, steps=12):
        turn_ = [math.radians(a0 + (a1 - a0) * k / steps) for k in range(steps + 1)]
        return [(cx + rx * math.cos(a), cz + rz * math.sin(a)) for a in turn_]

    stem_ = [(0.08, 0.0), (0.08, 1.0)]
    glyphs = {
        "A": (
            0.74,
            [[(0.04, 0.0), (0.37, 1.0)], [(0.37, 1.0), (0.7, 0.0)], [(0.16, 0.32), (0.58, 0.32)]],
        ),
        "B": (
            0.62,
            [
                stem_,
                [(0.08, 0.93), (0.3, 0.93), *round_(0.3, 0.73, 0.2, 0.2, 80, -90, 8), (0.08, 0.53)],
                [
                    (0.08, 0.53),
                    (0.32, 0.53),
                    *round_(0.32, 0.3, 0.23, 0.23, 80, -90, 8),
                    (0.08, 0.07),
                ],
            ],
        ),
        "C": (0.74, [round_(0.42, 0.5, 0.34, 0.43, 48, 312, 16)]),
        "D": (
            0.72,
            [
                stem_,
                [(0.08, 0.93), (0.26, 0.93), *round_(0.26, 0.5, 0.38, 0.43, 85, -85), (0.08, 0.07)],
            ],
        ),
        "E": (0.6, [stem_, *([(0.08, z_), (0.56, z_)] for z_ in (0.07, 0.52, 0.93))]),
        "F": (0.58, [stem_, *([(0.08, z_), (0.54, z_)] for z_ in (0.5, 0.93))]),
        "O": (0.82, [round_(0.41, 0.5, 0.34, 0.43, 0, 360, 18)]),
        "T": (0.68, [[(0.34, 0.0), (0.34, 1.0)], [(0.02, 0.93), (0.66, 0.93)]]),
    }
    gap, pieces = 0.12, []
    pen = -(sum(glyphs[letter][0] for letter in words) + gap * (len(words) - 1)) / 2
    for letter in words:
        wide, strokes = glyphs[letter]
        for line in strokes:
            placed = [(x + (pen + a) * high, z + (b - 0.5) * high) for a, b in line]
            pieces.append(stroke(placed, w * high, y))
        pen += wide + gap
    return pieces


def dial(x, face, foot, decks, step=DIAL_STEP):
    """The landings' dial on a wall: a brass frame, its card, the slot its hand runs in, the decks'
    letters beside it and the two pushes under it."""
    head = foot + step * (len(decks) - 1)
    x0, x1, z0, z1 = x - 0.052, x + 0.052, foot - 0.05, head + 0.05
    brass = [
        moulded(
            x0,
            x1,
            z0,
            z1,
            [
                (0.0, 0.0),
                (0.0, 0.016),
                (0.004, 0.02),
                (0.01, 0.02),
                (0.014, 0.015),
                (0.016, 0.006),
                (0.016, 0.0),
            ],
            -face,
        ),
        slab(x - 0.026, x + 0.026, -face - 0.006, -face, z0 - 0.3, z0 - 0.2, 0.002),
    ]
    card = [slab(x0 + 0.012, x1 - 0.012, -face - 0.004, -face, z0 + 0.012, z1 - 0.012, 0.0)]
    ink = [slab(x - 0.0245, x - 0.0205, -face - 0.0046, -face, foot - 0.012, head + 0.012, 0.0)]
    for k, deck in enumerate(decks):
        high = 0.026 if len(deck) == 1 else 0.012
        ink += lettered(deck, x + 0.019, foot + step * k, high, -face - 0.0048)
    pushes = [
        move(lathe([(0.0105, 0.0), (0.0105, 0.005), (0.0, 0.007)], 14, "-Y"), (x, -face - 0.006, z))
        for z in (z0 - 0.232, z0 - 0.268)
    ]
    return brass, card, ink, pushes


def cartouche(z):
    """A carved shield between two sprays of laurel, over the middle gate."""
    boss = lathe(
        [(0.062, 0.0), (0.06, 0.018), (0.046, 0.034), (0.025, 0.043), (0.0, 0.046)], 20, "-Y"
    )
    bmesh.ops.scale(boss, vec=(0.9, 1.0, 1.3), verts=boss.verts)
    pieces = [move(boss, (0.0, -0.08, z))]
    ring = [
        (0.07 * math.cos(a), -0.086, z + 0.098 * math.sin(a))
        for a in (2 * math.pi * k / 24 for k in range(24))
    ]
    pieces.append(tube(ring, 0.01, 6, closed=True))
    pieces.append(solid(rounded(-0.066, z - 0.094, 0.066, z + 0.094, 0.056, 5), -0.082, 0.0, 0.004))
    out = (0.0, -1.0, 0.0)
    for side in (-1, 1):
        stem_ = spline(
            [
                (side * 0.015, -0.084, z - 0.118),
                (side * 0.09, -0.086, z - 0.105),
                (side * 0.16, -0.086, z - 0.045),
                (side * 0.19, -0.086, z + 0.03),
                (side * 0.175, -0.086, z + 0.092),
            ],
            4,
        )
        pieces.append(tube(stem_, 0.0055, 5))
        for k in range(2, len(stem_), 2):
            at, ahead = stem_[k], (stem_[k] - stem_[k - 1]).normalized()
            aside = Vector((ahead.z, 0.0, -ahead.x))
            long = 0.062 - 0.0016 * k
            for lean in (-1, 1):
                tip = at + ahead * long * 0.75 + aside * lean * long * 0.62
                belly = (
                    at
                    + ahead * long * 0.32
                    + aside * lean * long * 0.36
                    + Vector((0.0, -0.012, 0.0))
                )
                pieces.append(leaf([at, belly, tip], [0.004, 0.0135, 0.0025], out, 0.007, -0.15))
    # Its crest: a shell of five lobes, and the knot the sprays are tied in.
    for angle in (-56, -28, 0, 28, 56):
        a = math.radians(angle)
        tip = Vector((0.07 * math.sin(a), -0.088, z + 0.082 + 0.058 * math.cos(a)))
        belly = Vector((0.038 * math.sin(a), -0.1, z + 0.086 + 0.03 * math.cos(a)))
        pieces.append(
            leaf([(0.0, -0.082, z + 0.074), belly, tip], [0.005, 0.0125, 0.007], out, 0.008, -0.1)
        )
    pieces.append(
        move(lathe([(0.02, 0.0), (0.018, 0.012), (0.0, 0.02)], 10, "-Y"), (0.0, -0.08, z - 0.12))
    )
    return pieces


def bay(name, at, middle):
    owner = part(name, at)
    half = BAY / 2
    oak = [
        cut_board(half, TOP, R, -BOARD, 0.0),
        # The arch's shoulders, through the wall.
        band(
            *shoulders(),
            0.0,
            DEEP - 0.001,
        ),
        around(
            [
                (R - 0.012, SLOT[0]),
                (R - 0.012, -0.03),
                (R + 0.002, -0.035),
                (R + 0.014, -0.031),
                (R + 0.02, -0.024),
                (R + 0.056, -0.024),
                (R + 0.062, -0.034),
                (R + 0.076, -0.043),
                (R + 0.086, -0.04),
                (R + 0.088, 0.0),
                (R + 0.004, 0.0),
                (R + 0.004, SLOT[0]),
            ]
        ),
        around(
            [
                (R - 0.012, SLOT[1]),
                (R + 0.004, SLOT[1]),
                (R + 0.004, DEEP),
                (R - 0.012, DEEP),
            ],
            steps=14,
        ),
        run(
            -half,
            half,
            [
                (0.0, 2.476),
                (0.024, 2.476),
                (0.027, 2.486),
                (0.038, 2.494),
                (0.044, 2.508),
                (0.058, 2.526),
                (0.063, 2.53),
                (0.063, TOP),
                (0.0, TOP),
            ],
        ),
        *pilaster(-0.725),
        *pilaster(0.725),
        *keystone(2.225 if middle else 2.27),
    ]
    bed = [(0.0, BED), (0.024, BED), (0.028, 2.2), (0.036, 2.206), (0.036, 2.214), (0.0, 2.216)]
    for side in (-1, 1):
        oak.append(run(side * 0.076, side * 0.607, bed, -BOARD))
        # Half the narrow panelled strip between two bays.
        x0, x1 = side * 0.846, side * half
        oak.append(slab(side * 0.834, x1, -BOARD - 0.012, 0.0, 0.0, 0.15, 0.003))
        for z0, z1 in ((0.2, 0.95), (1.03, 2.1)):
            oak.append(slab(x0, x0 + side * 0.014, -BOARD - 0.011, -BOARD, z0, z1, 0.004))
            for z in (z0, z1 - 0.014):
                oak.append(slab(x0, x1, -BOARD - 0.011, -BOARD, z, z + 0.014, 0.004))
    if middle:
        round_ = (SPREAD**2 + RISE**2) / (2 * RISE)
        oak.append(raked(lambda x: BED + math.sqrt(round_**2 - x * x) - (round_ - RISE), 18))
        oak += cartouche(2.36)
    else:
        oak.append(raked(lambda x: BED + RISE * (1.0 - abs(x) / SPREAD), 2))
    brass, card, ink, pushes = dial(-0.725, 0.04, DIAL_FOOT, "EDCBA")
    # The sill: a brass nosing, steel either side of the groove the gate runs in.
    brass.append(slab(-R, R, -0.03, 0.012, 0.0, 0.009, 0.002))
    steel = [
        slab(-R, R, 0.012, SLOT[0] + 0.012, 0.0, 0.008, 0.001),
        slab(-R, R, SLOT[1] - 0.012, DEEP + 0.004, 0.0, 0.008, 0.001),
    ]
    channel = around(
        [(R - 0.002, SLOT[0]), (R + 0.004, SLOT[0]), (R + 0.004, SLOT[1]), (R - 0.002, SLOT[1])],
        steps=14,
    )
    mesh(owner, "Oak", join(*oak), 38.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "White", join(*card, *pushes), 40.0)
    mesh(owner, "Plate", join(*steel), 40.0)
    mesh(owner, "Bore", join(channel, *ink), 40.0)
    return owner


def shoulders():
    """The arch and the square hole over it, as the two lines of the board that fills between."""
    inner, outer = [], []
    corners = {180.0 * k / 16 for k in range(17)}
    for angle in sorted(corners, reverse=True):
        a = math.radians(angle)
        way = (math.cos(a), math.sin(a))
        reach = R / max(abs(way[0]), abs(way[1]))
        inner.append((way[0] * R, SPRING + way[1] * R))
        outer.append((way[0] * reach, SPRING + way[1] * reach))
    return inner, outer


def volute(x, z, big, small, start, turn_, steps=18):
    """A scroll's curl: from its outside in, about a middle; start and turn_ in degrees."""
    return [
        (
            x
            + (big + (small - big) * (k / steps) ** 0.8)
            * math.cos(math.radians(start + turn_ * k / steps)),
            0.0,
            z
            + (big + (small - big) * (k / steps) ** 0.8)
            * math.sin(math.radians(start + turn_ * k / steps)),
        )
        for k in range(steps + 1)
    ]


def forged(points, thick=0.0062):
    """Square iron bent to a line."""
    return tube(points, thick, 4)


def scrolled(first, between, last, thick=0.0062):
    """Two curls and the bar that joins them, both curls given from their outside in."""
    return forged([*reversed(first), *spline([first[0], *between, last[0]], 4)[1:-1], *last], thick)


def lift_leaf(at):
    owner = part("lift_leaf", at)
    out = R + 0.012
    edge, low, thick = 0.004, 0.012, 0.011
    flat = 0.028

    def frame_line(inset):
        reach = out - inset
        return [
            (edge + inset, low + inset),
            (reach, low + inset),
            *(
                (reach * math.cos(math.radians(a)), SPRING + reach * math.sin(math.radians(a)))
                for a in (0, 10, 20, 30, 40, 50, 60, 70, 80)
            ),
            (edge + inset, SPRING + math.sqrt(reach**2 - (edge + inset) ** 2)),
        ]

    iron = [band(frame_line(flat), frame_line(0.0), -thick, thick, closed=True)]
    x0, x1 = edge + flat, out - flat
    middle = (x0 + x1) / 2
    bands = ((0.3, 0.385), (1.5, 1.585))
    for pair in bands:
        for z in pair:
            iron.append(slab(x0 - 0.004, x1 + 0.004, -0.008, 0.008, z - 0.008, z + 0.008, 0.002))
        # A running wave between each two rails.
        z, waves = sum(pair) / 2, 4
        iron.append(
            forged(
                [
                    (
                        x0 + (x1 - x0) * k / 32,
                        0.0,
                        z - 0.026 * math.cos(2 * math.pi * waves * k / 32),
                    )
                    for k in range(33)
                ],
                0.0052,
            )
        )
    for k in range(1, 9):
        x = x0 + (x1 - x0) * k / 9
        iron.append(forged([(x, 0.0, low + 0.024), (x, 0.0, 0.294)], 0.0056))
    # An oval high in the leaf's middle, two uprights falling from it to curl out at their feet, two
    # more beside them curled at both ends, and a scroll from the oval to either stile.
    oval_ = [(middle + x, 0.0, z) for x, z in oval(0.041, 0.057, 1.402, 18)]
    iron.append(tube(oval_, 0.0068, 4, closed=True))
    brass = [button((middle, 0.0, 1.336), 0.0145), button((middle, 0.0, 1.402), 0.012)]
    for side in (-1, 1):
        curl = side * 440.0
        inner, outer = middle + side * 0.034, middle + side * 0.137
        feet = 180.0 if side > 0 else 0.0
        iron.append(
            forged(
                [
                    (middle + side * 0.008, 0.0, 1.338),
                    (middle + side * 0.024, 0.0, 1.3),
                    (inner, 0.0, 1.25),
                    *volute(inner + side * 0.044, 0.468, 0.044, 0.011, feet, curl, 18),
                ],
                0.0068,
            )
        )
        head = volute(outer - side * 0.033, 1.2, 0.033, 0.009, 180.0 - feet, curl, 15)
        foot = volute(outer + side * 0.036, 0.462, 0.036, 0.01, feet, curl, 15)
        iron.append(forged([*reversed(head), *foot], 0.0064))
        iron.append(
            scrolled(
                volute(middle + side * 0.086, 1.437, 0.031, 0.009, 90.0, curl, 14),
                [(middle + side * 0.15, 0.0, 1.474), (middle + side * 0.206, 0.0, 1.43)],
                volute(middle + side * 0.178, 1.352, 0.034, 0.01, 180.0 - feet, -curl, 14),
                0.0056,
            )
        )
        brass.append(button((outer, 0.0, 0.83), 0.0125))
        brass.append(button((inner, 0.0, 0.83), 0.0125))
        # Under the arch, an ogee drop with its feet curled in.
        iron.append(
            forged(
                [
                    *spline(
                        [
                            (0.325, 0.0, 1.915),
                            (0.325 + side * 0.014, 0.0, 1.865),
                            (0.325 + side * 0.056, 0.0, 1.785),
                            (0.325 + side * 0.076, 0.0, 1.7),
                        ],
                        3,
                    ),
                    *volute(0.325 + side * 0.04, 1.645, 0.036, 0.01, 180.0 - feet, -curl, 14),
                ],
                0.0064,
            )
        )
    # And a great C by the meeting edge, a curl in the corner by the jamb.
    iron.append(
        scrolled(
            volute(0.1, 1.665, 0.058, 0.013, -90.0, -500.0, 20),
            [(0.17, 0.0, 1.615), (0.212, 0.0, 1.7), (0.205, 0.0, 1.85), (0.165, 0.0, 1.945)],
            volute(0.1, 1.905, 0.052, 0.013, 80.0, 500.0, 20),
            0.0068,
        )
    )
    iron.append(forged(volute(0.462, 1.632, 0.036, 0.01, -90.0, 430.0, 13), 0.0052))
    brass += [
        button((0.1, 0.0, 1.665), 0.015),
        button((0.1, 0.0, 1.905), 0.015),
        button((0.325, 0.0, 1.915), 0.013),
    ]
    # The lock on two curls, and a pull on either face.
    for way in (-1, 1):
        iron.append(
            forged(
                [
                    (edge + 0.05, 0.0, 0.87 + way * 0.006),
                    *volute(0.098, 0.87 + way * 0.034, 0.028, 0.008, -90.0 * way, way * 420.0, 13),
                ],
                0.0052,
            )
        )
    brass.append(slab(edge, edge + 0.058, -0.017, 0.017, 0.81, 0.93, 0.003, 2))
    for side in (-1, 1):
        brass.append(
            tube(
                [
                    (edge + 0.029, side * 0.015, 0.838),
                    (edge + 0.029, side * 0.042, 0.848),
                    (edge + 0.029, side * 0.042, 0.892),
                    (edge + 0.029, side * 0.015, 0.902),
                ],
                0.0055,
                6,
            )
        )
    # Black paint kept as new: Iron wears bright along every edge, and a scroll is all edges.
    mesh(owner, "Coal", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def button(at, radius):
    """A boss on both faces of an iron leaf."""
    line = [
        (0.0, -0.013),
        (radius * 0.75, -0.0095),
        (radius, 0.0),
        (radius * 0.75, 0.0095),
        (0.0, 0.013),
    ]
    return move(lathe(line, 8, "-Y"), at)


def wall(width, bays):
    """A car's wall within, on Y = 0, looking to -Y: a dado of fielded panels, tall ones over it."""
    half = width / 2
    lining = [
        slab(-half, half, 0.0, 0.012, 0.0, WITHIN, 0.0),
        run(-half, half, [(0.0, 0.0), (0.016, 0.0), (0.016, 0.1), (0.008, 0.112), (0.0, 0.116)]),
        run(
            -half,
            half,
            [
                (0.0, 0.885),
                (0.012, 0.889),
                (0.016, 0.9),
                (0.028, 0.908),
                (0.03, 0.922),
                (0.018, 0.932),
                (0.0, 0.936),
            ],
        ),
        run(
            -half,
            half,
            [
                (0.0, 2.13),
                (0.01, 2.134),
                (0.013, 2.146),
                (0.013, 2.176),
                (0.022, 2.186),
                (0.034, 2.222),
                (0.062, 2.262),
                (0.09, 2.28),
                (0.09, WITHIN),
                (0.0, WITHIN),
            ],
        ),
    ]
    pitch = (width - 0.06) / bays
    bead = [(0.0, 0.0), (0.003, 0.012), (0.012, 0.014), (0.018, 0.006), (0.024, 0.0)]
    for k in range(bays):
        x0 = -half + 0.03 + pitch * k + 0.035
        x1 = x0 + pitch - 0.07
        lining.append(fielded(x0, x1, 0.165, 0.84, 0.0, -1, 0.9, 0.04))
        lining.append(moulded(x0, x1, 0.985, 2.085, bead))
        lining.append(
            moulded(
                x0 + 0.05,
                x1 - 0.05,
                1.035,
                2.035,
                [(0.0, 0.0), (0.002, 0.006), (0.008, 0.006), (0.011, 0.0)],
            )
        )
    return lining


def turned_to(yaw_deg, to):
    return Matrix.Translation(to) @ Matrix.Rotation(math.radians(yaw_deg), 4, "Z")


def handrail(half_long):
    """A brass rail along a wall on Y = 0, on three brackets."""
    made = [tube([(-half_long, -0.062, 1.0), (half_long, -0.062, 1.0)], 0.0125, 10)]
    for x in (-half_long + 0.08, 0.0, half_long - 0.08):
        made.append(tube([(x, 0.0, 0.975), (x, -0.045, 0.975), (x, -0.062, 0.99)], 0.007, 6))
        made.append(
            move(lathe([(0.022, 0.0), (0.02, 0.006), (0.0, 0.008)], 12, "-Y"), (x, 0.0, 0.975))
        )
    for x in (-half_long, half_long):
        made.append(
            move(
                lathe(
                    [(0.0, -0.016), (0.013, -0.009), (0.016, 0.0), (0.013, 0.009), (0.0, 0.016)],
                    10,
                    "X",
                ),
                (x, -0.062, 1.0),
            )
        )
    return made


def car(name, at, size, finish, seat, floor, bays):
    """A car open at -Y: its lining, its seat, lamp, rails and the lever it is worked by; its frame."""
    owner = part(name, at)
    half, back = size
    front = -1.03125 + FRONT if size is FIRST else -0.953125 + FRONT
    in_x, in_y = half - 0.03, back - 0.03
    made = {}

    def add(finish_name, *pieces):
        made.setdefault(finish_name, []).extend(pieces)

    begin = front + 0.058
    long, middle = in_y - begin, (in_y + begin) / 2
    sides = ((90.0, (-in_x, middle, 0.0)), (-90.0, (in_x, middle, 0.0)))
    for yaw, to in sides:
        for key, pieces in ((finish, wall(long, 3)), ("Brass", handrail(long / 2 - 0.16))):
            add(key, *(move(piece, matrix=turned_to(yaw, to)) for piece in pieces))
    add(finish, *(move(piece, (0.0, in_y, 0.0)) for piece in wall(2 * in_x, bays)))
    # Corner posts and the head over its front.
    for side in (-1, 1):
        add(
            finish, slab(side * (in_x - 0.03), side * half, front, front + 0.06, 0.0, WITHIN, 0.004)
        )
    add(finish, slab(0.03 - in_x, in_x - 0.03, front, front + 0.05, 2.14, WITHIN, 0.004))
    # Overhead: a coffer with a bowl of light in it.
    add(finish, slab(-half, half, front, back, WITHIN, WITHIN + 0.02, 0.0))
    add(
        finish,
        move(
            moulded(
                -in_x + 0.2,
                in_x - 0.2,
                -(long / 2 - 0.22),
                long / 2 - 0.22,
                [(0.0, 0.0), (0.004, 0.02), (0.02, 0.026), (0.032, 0.014), (0.04, 0.0)],
            ),
            matrix=Matrix.Translation((0.0, middle, WITHIN))
            @ Matrix.Rotation(math.radians(90), 4, "X"),
        ),
    )
    lamp = Matrix.Translation((0.0, middle, WITHIN))
    add(
        "Brass",
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.155, 0.0),
                    (0.16, -0.01),
                    (0.156, -0.026),
                    (0.14, -0.034),
                    (0.136, -0.022),
                ],
                28,
            ),
            matrix=lamp,
        ),
        move(
            lathe([(0.0, -0.118), (0.007, -0.114), (0.009, -0.106), (0.005, -0.098)], 10),
            matrix=lamp,
        ),
    )
    bowl = [
        (0.137, -0.026),
        (0.13, -0.05),
        (0.108, -0.075),
        (0.072, -0.094),
        (0.032, -0.103),
        (0.0, -0.105),
    ]
    add("Opal", move(lathe(bowl, 28), matrix=lamp))
    # The seat along its back.
    deep, seat_top = 0.29, 0.46
    x0, x1 = -in_x + 0.012, in_x - 0.012
    y0, y1 = in_y - deep, in_y
    add(
        finish if finish == "Oak" else "Wood",
        slab(x0, x1, y0 + 0.012, y1, seat_top - 0.075, seat_top - 0.04, 0.005, 2),
        slab(x0 + 0.03, x1 - 0.03, y0 + 0.05, y0 + 0.068, 0.0, seat_top - 0.07, 0.003),
    )
    if seat == "Leather":
        thirds = [x0 + (x1 - x0) * k / 3 for k in range(4)]
        for a, b in zip(thirds, thirds[1:]):
            add(
                seat,
                cushion(
                    a + 0.004,
                    b - 0.004,
                    y0,
                    y1 - 0.045,
                    seat_top - 0.045,
                    seat_top + 0.02,
                    0.016,
                    0.022,
                    0.03,
                ),
            )
            pad = cushion(a + 0.004, b - 0.004, -0.38, 0.0, 0.0, 0.05, 0.012, 0.018, 0.03)
            up = Matrix.Translation((0.0, y1, seat_top + 0.035)) @ Matrix.Rotation(
                math.radians(90), 4, "X"
            )
            up = up @ Matrix.Translation((0.0, 0.38, 0.0))
            add(seat, move(pad, matrix=up))
    else:
        slats = 4
        for k in range(slats):
            y = y0 + 0.012 + (deep - 0.03) * k / slats
            add(
                seat,
                slab(
                    x0,
                    x1,
                    y,
                    y + (deep - 0.03) / slats - 0.008,
                    seat_top - 0.04,
                    seat_top - 0.012,
                    0.005,
                    2,
                ),
            )
    # The lever, by the gate on the right as one goes in.
    lever = turned_to(-90.0, (in_x, front + 0.3, 1.12))
    add(
        "Brass",
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.082, 0.0),
                    (0.082, 0.05),
                    (0.074, 0.062),
                    (0.03, 0.07),
                    (0.02, 0.085),
                    (0.0, 0.088),
                ],
                24,
                "-Y",
            ),
            matrix=lever,
        ),
        move(
            tube([(0.0, -0.078, 0.0), (0.05, -0.082, 0.052), (0.09, -0.086, 0.094)], 0.008, 8),
            matrix=lever,
        ),
    )
    add(
        "Wood",
        move(
            lathe(
                [(0.0, -0.02), (0.012, -0.016), (0.017, 0.0), (0.012, 0.016), (0.0, 0.02)], 12, "-Y"
            ),
            matrix=lever @ Matrix.Translation((0.094, -0.09, 0.098)),
        ),
    )
    # Its floor, and the frame it hangs in.
    add(floor, slab(-in_x, in_x, front + 0.07, in_y, -0.02, 0.0, 0.0))
    add("Brass", slab(-half, half, front, front + 0.07, -0.02, 0.003, 0.002))
    add("Tread", slab(-half, half, front + 0.004, back, -0.05, -0.0205, 0.0))
    add("Wood", slab(-half, half, front, back, WITHIN + 0.0205, WITHIN + 0.05, 0.0))
    iron = [
        slab(-half, half, y - 0.035, y + 0.035, z, z + 0.075, 0.003)
        for y, z in (
            (front + 0.1, -0.126),
            (middle, -0.126),
            (back - 0.1, -0.126),
            (middle, WITHIN + 0.05),
        )
    ]
    iron += [
        slab(side * (half - 0.05), side * half, front + 0.05, back, -0.12, -0.05, 0.002)
        for side in (-1, 1)
    ]
    iron.append(
        move(
            lathe(
                [(0.0, 0.0), (0.05, 0.0), (0.05, 0.03), (0.026, 0.045), (0.026, 0.08), (0.0, 0.08)],
                14,
            ),
            (0.0, middle, WITHIN + 0.125),
        )
    )
    add("Iron", *iron)
    for key, pieces in made.items():
        if pieces:
            mesh(owner, key, join(*pieces), 40.0)
    return owner


def lift_car(at):
    return car("lift_car", at, FIRST, "White", "Leather", "Upholstery", 3)


def second_lift_car(at):
    return car("second_lift_car", at, SECOND, "Oak", "Oak", "Serge", 2)


def second_lift_front(at):
    owner = part("second_lift_front", at)
    half = DOOR / 2
    casing = 0.105
    oak = [
        # Boards either side of the doorway and over it.
        *(
            slab(side * half, side * CASE, -BOARD, 0.0, 0.0, CASE_TOP - 0.02, 0.0)
            for side in (-1, 1)
        ),
        slab(-half, half, -BOARD, 0.0, HIGH, CASE_TOP - 0.02, 0.0),
    ]
    profile = [
        (-0.012, 0.03),
        (-0.012, -0.03),
        (0.0, -0.036),
        (0.014, -0.032),
        (0.02, -0.025),
        (0.066, -0.025),
        (0.074, -0.036),
        (0.092, -0.044),
        (casing, -0.04),
        (casing, 0.0),
        (0.002, 0.0),
        (0.002, 0.03),
    ]
    oak.append(
        loft(
            [
                [(-half - out, y, 0.0) for out, y in profile],
                [(-half - out, y, HIGH + out) for out, y in profile],
                [(half + out, y, HIGH + out) for out, y in profile],
                [(half + out, y, 0.0) for out, y in profile],
            ]
        )
    )
    # The doorway's lining behind its leaves, and the stop they shut on.
    line = [(-half, 0.0), (-half, HIGH), (half, HIGH), (half, 0.0)]
    within = [
        (-half + 0.012, 0.0),
        (-half + 0.012, HIGH - 0.012),
        (half - 0.012, HIGH - 0.012),
        (half - 0.012, 0.0),
    ]
    stop = [
        (-half + 0.034, 0.0),
        (-half + 0.034, HIGH - 0.034),
        (half - 0.034, HIGH - 0.034),
        (half - 0.034, 0.0),
    ]
    oak.append(band(within, line, 0.03, DOOR_DEEP - 0.001))
    oak.append(band(stop, within, 0.05, 0.075))
    for side in (-1, 1):
        x0, x1 = side * (half + casing + 0.02), side * (CASE - 0.03)
        oak.append(slab(side * (half + casing), side * CASE, -BOARD - 0.014, 0.0, 0.0, 0.16, 0.003))
        for z0, z1 in ((0.22, 0.92), (1.0, 2.08)):
            oak.append(
                moulded(
                    min(x0, x1),
                    max(x0, x1),
                    z0,
                    z1,
                    [(0.0, 0.0), (0.003, 0.012), (0.012, 0.014), (0.018, 0.006), (0.022, 0.0)],
                    -BOARD,
                )
            )
        # A bead up its corner.
        oak.append(cylinder(0.014, CASE_TOP - 0.13, 8, "Z", 0.0, 0.0))
        move(oak[-1], (side * (CASE - 0.004), -0.01, 0.0))
    # Its frieze: a long panel, dentils under a deep cornice turned back at its ends.
    oak.append(
        moulded(
            -half,
            half,
            HIGH + casing + 0.012,
            CASE_TOP - 0.13,
            [(0.0, 0.0), (0.003, 0.01), (0.01, 0.011), (0.015, 0.0)],
            -BOARD,
        )
    )
    crown = [
        (0.0, -0.13),
        (0.016, -0.13),
        (0.02, -0.118),
        (0.03, -0.112),
        (0.03, -0.086),
        (0.052, -0.082),
        (0.06, -0.066),
        (0.096, -0.058),
        (0.1, -0.036),
        (0.116, -0.022),
        (0.128, -0.014),
        (0.13, 0.0),
        (0.0, 0.0),
    ]
    oak.append(
        loft(
            [
                [(-CASE - out, 0.0, CASE_TOP + up) for out, up in crown],
                [(-CASE - out, -BOARD - out, CASE_TOP + up) for out, up in crown],
                [(CASE + out, -BOARD - out, CASE_TOP + up) for out, up in crown],
                [(CASE + out, 0.0, CASE_TOP + up) for out, up in crown],
            ]
        )
    )
    count = 32
    for k in range(count):
        x = -CASE + 0.024 + (2 * CASE - 0.048) * k / (count - 1)
        oak.append(
            slab(
                x - 0.012,
                x + 0.012,
                -BOARD - 0.046,
                -BOARD - 0.02,
                CASE_TOP - 0.11,
                CASE_TOP - 0.088,
                0.0,
            )
        )
    brass, card, ink, pushes = dial(
        -(half + casing + CASE) / 2 + 0.004, BOARD, SECOND_DIAL, (*"FEDCBA", "BOAT"), SECOND_STEP
    )
    brass.append(slab(-half, half, -0.03, 0.02, 0.0, 0.009, 0.002))
    steel = slab(-half, half, 0.02, DOOR_DEEP + 0.004, 0.0, 0.008, 0.001)
    mesh(owner, "Oak", join(*oak), 38.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "White", join(*card, *pushes), 40.0)
    mesh(owner, "Plate", steel, 40.0)
    mesh(owner, "Bore", join(*ink), 40.0)
    return owner


SECOND_DIAL, SECOND_STEP = 1.52, 0.0525


def oval(wide, high, z, count=30):
    return [
        (wide * math.cos(a), z + high * math.sin(a))
        for a in (2 * math.pi * k / count for k in range(count))
    ]


def second_lift_leaf(at):
    owner = part("second_lift_leaf", at)
    wide, foot, head = DOOR / 2 - 0.016, 0.012, HIGH - 0.016
    thick, x0 = 0.019, 0.004
    middle, light = (x0 + wide) / 2, 1.46
    # A board with an oval cut in it, over a panelled one.
    rows = 30
    hole = [(middle + x, z) for x, z in oval(0.115, 0.255, light, rows)]
    edge, z0, z1 = [], 1.06, head
    for k in range(rows):
        a = 2 * math.pi * k / rows
        way = (math.cos(a), math.sin(a))
        reach = min(
            ((wide - x0) / 2) / abs(way[0]) if abs(way[0]) > 1e-9 else math.inf,
            ((z1 - light) if way[1] > 0 else (light - z0)) / abs(way[1])
            if abs(way[1]) > 1e-9
            else math.inf,
        )
        edge.append((middle + way[0] * reach, light + way[1] * reach))
    oak = [
        band(hole, edge, -thick, thick, closed=True),
        # What an even step round the oval leaves of the board's four corners.
        *(corner_fill(edge, x, z, thick) for x in (x0, wide) for z in (z0, z1)),
        slab(x0, wide, -thick, thick, foot, z0, 0.0),
    ]
    trim = [(0.0, 0.0), (0.004, 0.009), (0.013, 0.011), (0.02, 0.0)]
    for side in (-1, 1):
        y = side * thick
        for a, b in ((0.12, 0.36), (0.44, 0.96)):
            oak.append(fielded(x0 + 0.075, wide - 0.075, a, b, y, side, 0.8, 0.045))
        rim = [
            [
                (middle + x, y + side * out, z)
                for x, z in oval(0.115 + grow - 0.004, 0.255 + grow - 0.004, light, rows)
            ]
            for grow, out in trim
        ]
        ring = loft(rim, first=False, last=False)
        oak.append(ring)
        oak.append(
            moulded(
                x0 + 0.05,
                wide - 0.05,
                1.11,
                head - 0.07,
                [(0.0, 0.0), (0.003, 0.006), (0.009, 0.006), (0.012, 0.0)],
                y,
                side,
            )
        )
    brass = [slab(wide - 0.066, wide - 0.018, -thick - 0.003, thick + 0.003, 0.96, 1.12, 0.002)]
    for side, axis in ((-1, "-Y"), (1, "Y")):
        brass.append(
            move(
                lathe(
                    [
                        (0.012, 0.0),
                        (0.009, 0.012),
                        (0.009, 0.024),
                        (0.022, 0.034),
                        (0.024, 0.044),
                        (0.016, 0.054),
                        (0.0, 0.057),
                    ],
                    14,
                    axis,
                ),
                (wide - 0.042, side * (thick + 0.003), 1.05),
            )
        )
    for z in (0.25, 1.05, 1.85):
        brass.append(cylinder(0.0085, 0.09, 8, "Z", 0.002, z - 0.045))
    pane = bmesh.new()
    pane.faces.new([pane.verts.new((x, 0.0, z)) for x, z in hole])
    mesh(owner, "Oak", join(*oak), 38.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Clear", pane, 40.0)
    # Cut stars and a border on the glass.
    etched = [
        tube(
            [(middle + x, 0.0, z) for x, z in oval(0.092, 0.225, light, 26)], 0.0016, 4, closed=True
        )
    ]
    for k in range(6):
        a = math.pi * k / 6
        etched.append(
            tube(
                [
                    (middle - 0.05 * math.cos(a), 0.0, light - 0.09 * math.sin(a)),
                    (middle + 0.05 * math.cos(a), 0.0, light + 0.09 * math.sin(a)),
                ],
                0.0014,
                4,
            )
        )
    mesh(owner, "White", join(*etched), 40.0)
    return owner


def corner_fill(edge, x, z, thick):
    """The triangle between a rectangle's corner and the two of a line's points either side of it."""
    ordered = sorted(edge, key=lambda point: (point[0] - x) ** 2 + (point[1] - z) ** 2)
    on_side = next(point for point in ordered if abs(point[0] - x) < 1e-6)
    on_level = next(point for point in ordered if abs(point[1] - z) < 1e-6)
    line = [(x, z), on_side, on_level]
    return loft([[(a, y, b) for a, b in line] for y in (-thick, thick)])


def lift_pointer(at):
    owner = part("lift_pointer", at)
    hand = [(0.0, 0.0), (-0.018, 0.0085), (-0.018, -0.0085)]
    mesh(
        owner,
        "Brass",
        join(
            solid(hand, -0.007, -0.001, 0.0008),
            slab(-0.0245, -0.017, -0.006, -0.001, -0.004, 0.004, 0.0008),
        ),
        40.0,
    )
    return owner


def lift_cables(at):
    owner = part("lift_cables", at)
    ropes = [
        tube([(x, y, 0.0), (x, y, 1.0)], 0.0075, 5, caps=False)
        for x in (-0.03, 0.03)
        for y in (-0.018, 0.018)
    ]
    mesh(owner, "Iron", join(*ropes), 60.0)
    return owner


def lift_guide(at):
    owner = part("lift_guide", at)
    mesh(
        owner,
        "Bright",
        join(
            slab(-0.03, 0.03, -0.007, 0.0, 0.0, 1.0, 0.0),
            slab(-0.006, 0.006, -0.034, -0.007, 0.0, 1.0, 0.0),
        ),
        40.0,
    )
    return owner


def lift_gear(at):
    """1.6 long (X), 0.84 deep and 1.05 high on its bed; its ropes go down through the deck."""
    owner = part("lift_gear", at)
    axle = 0.62
    iron = [
        slab(-0.8, 0.8, -0.36, -0.26, 0.0, 0.12, 0.006, 2),
        slab(-0.8, 0.8, 0.26, 0.36, 0.0, 0.12, 0.006, 2),
        *(slab(x - 0.05, x + 0.05, -0.28, 0.28, 0.0, 0.1, 0.006) for x in (-0.72, -0.2, 0.3, 0.74)),
        # The worm box the sheave turns on.
        slab(-0.16, 0.2, 0.02, 0.24, 0.1, 0.88, 0.03, 3),
        move(cylinder(0.15, 0.24, 24, "Y", 0.012), (0.02, 0.01, axle)),
        slab(-0.24, 0.28, 0.06, 0.2, 0.12, 0.34, 0.04, 3),
    ]
    # The motor: a ribbed barrel between two end bells.
    motor = Matrix.Translation((0.52, 0.13, 0.24 + 0.1)) @ Matrix.Rotation(math.radians(90), 4, "Y")
    barrel = [(0.0, -0.24), (0.1, -0.235), (0.17, -0.19), (0.18, -0.15)]
    for k in range(5):
        z = -0.13 + 0.052 * k
        barrel += [(0.205, z), (0.205, z + 0.03), (0.194, z + 0.036), (0.194, z + 0.048)]
    barrel += [(0.18, 0.15), (0.17, 0.19), (0.1, 0.235), (0.0, 0.24)]
    iron.append(move(lathe(barrel, 28), matrix=motor))
    iron.append(slab(0.36, 0.68, 0.0, 0.26, 0.1, 0.17, 0.004))
    # The sheave: a grooved rim, six spokes, its hub.
    rim = [
        (0.27, -0.05),
        (0.34, -0.05),
        (0.345, -0.04),
        *((0.322 if k % 2 else 0.342, -0.036 + 0.009 * k) for k in range(9)),
        (0.345, 0.04),
        (0.34, 0.05),
        (0.27, 0.05),
        (0.262, 0.0),
        (0.27, -0.05),
    ]
    wheel = [
        lathe(rim, 40),
        lathe([(0.0, -0.075), (0.06, -0.075), (0.06, 0.075), (0.0, 0.075)], 18),
    ]
    for k in range(6):
        a = 2 * math.pi * k / 6
        wheel.append(
            tube(
                [
                    (0.05 * math.cos(a), 0.05 * math.sin(a), 0.0),
                    (0.275 * math.cos(a), 0.275 * math.sin(a), 0.0),
                ],
                0.02,
                6,
            )
        )
    sheave = Matrix.Translation((0.02, -0.12, axle)) @ Matrix.Rotation(math.radians(90), 4, "X")
    iron += [move(piece, matrix=sheave) for piece in wheel]
    iron.append(slab(-0.05, 0.09, -0.27, -0.2, 0.1, axle + 0.07, 0.012, 2))
    # Its brake: a drum on the motor's shaft, two shoes and their weighted arm.
    bright = [
        move(cylinder(0.12, 0.09, 26, "X", 0.004), (0.24, 0.13, 0.34)),
        move(cylinder(0.022, 0.4, 12, "X"), (0.1, 0.13, 0.34)),
    ]
    signal = [
        slab(
            0.25,
            0.32,
            0.13 + side * 0.125 - 0.018,
            0.13 + side * 0.125 + 0.018,
            0.16,
            0.5,
            0.008,
            2,
        )
        for side in (-1, 1)
    ]
    signal.append(tube([(0.285, -0.01, 0.5), (0.285, 0.29, 0.5)], 0.011, 8))
    signal.append(tube([(0.285, 0.27, 0.5), (0.52, 0.27, 0.62), (0.68, 0.27, 0.66)], 0.012, 8))
    signal.append(
        move(
            lathe(
                [
                    (0.0, -0.045),
                    (0.05, -0.045),
                    (0.055, -0.035),
                    (0.055, 0.035),
                    (0.05, 0.045),
                    (0.0, 0.045),
                ],
                18,
            ),
            (0.68, 0.27, 0.66),
        )
    )
    # Its terminals, an oiler on the box, and a plate with its maker's name.
    brass = [
        slab(0.44, 0.6, -0.055, 0.0, 0.52, 0.56, 0.003),
        *(cylinder(0.012, 0.035, 8, "Z", 0.002, 0.56) for _ in range(1)),
        move(
            lathe(
                [(0.0, 0.0), (0.03, 0.0), (0.034, 0.03), (0.026, 0.05), (0.01, 0.06), (0.0, 0.075)],
                16,
            ),
            (0.02, 0.13, 0.875),
        ),
        slab(-0.09, 0.13, 0.238, 0.246, 0.5, 0.62, 0.002),
        bolted(8, 0.115, (0.02, 0.01, axle), 0.02, "-Y", 0.01),
    ]
    move(brass[1], (0.48, -0.03, 0.0))
    ropes = [
        tube(
            [(0.02 + side * 0.332, -0.12 + y, axle), (0.02 + side * 0.332, -0.12 + y, -0.02)],
            0.0075,
            5,
            caps=False,
        )
        for side in (-1, 1)
        for y in (-0.018, 0.0, 0.018)
    ]
    over = [
        tube(
            [
                Vector(point) + Vector((0.0, y, 0.0))
                for point in arc((0.02, -0.12, axle), 0.332, 180.0, 0.0, 16)
            ],
            0.0075,
            5,
            caps=False,
        )
        for y in (-0.018, 0.0, 0.018)
    ]
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright, *ropes, *over), 40.0)
    mesh(owner, "Signal", join(*signal), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


clear()
stage()
places = (
    (lambda at: bay("lift_bay", at, False), (0.0, 0.0, 0.0)),
    (lambda at: bay("lift_bay_middle", at, True), (2.5, 0.0, 0.0)),
    (lift_leaf, (4.5, 0.0, 0.0)),
    (lift_car, (6.5, 0.0, 0.0)),
    (second_lift_front, (9.0, 0.0, 0.0)),
    (second_lift_leaf, (10.5, 0.0, 0.0)),
    (second_lift_car, (12.5, 0.0, 0.0)),
    (lift_pointer, (14.0, 0.0, 0.0)),
    (lift_cables, (14.5, 0.0, 0.0)),
    (lift_guide, (15.0, 0.0, 0.0)),
    (lift_gear, (16.5, 0.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("lifts")
