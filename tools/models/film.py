"""What the intro's shots need that no ship carries (ADR 0369), built in Blender: run headless, it
writes art/models/film/film.blend, which tools/export_assets.py exports as assets/models/film.glb.

    blender -b --factory-startup -P tools/models/film.py

nest_bell   - the lookouts' bell over the Titanic's nest, hung at the pivot, swung about its crown
bell_rope   - its clapper and the lanyard under that, hung at the same pivot, 0.72 to its last knot
bell_arm    - what the bell hangs from: an arm out of the mast's face to the pivot of the bell, 0.72
coal_shovel - its grip at the pivot, its shaft and blade below, the blade's hollow looking ahead (-Y)
violin      - its button at the pivot, its neck below, its strings looking ahead (-Y)
cello       - stood up on its spike, 1.36 tall, its strings looking ahead (-Y)
violin_bow  - its frog at the pivot, its stick below, its hair looking ahead (-Y)
lifeboat    - one of her boats afloat, open, along X, its oars out: the water at its pivot's height,
              its boards 0.08 over that and its thwarts 0.50
lowered_boat - the same boat on its falls, let down from the deck, its oars along its thwarts
rowed_boat  - the same afloat, nothing in its four rowlocks (0.42 astern of the thwarts at -1.6, -0.5,
              0.6 and 1.7, on -Y, Y, -Y and Y): its oars are held (`oar`)
oar         - 4.4 long, along Z: gripped at the pivot, 0.13 of it over that, its blade below and
              widest along Y
clock_1140  - a wall clock at the hour she struck, a little larger than her own it hangs over
boat_lantern - an oil lantern, alight, 0.34 to the top of its bail: its foot at the pivot
page_a, page_b, page_c - sheets of the ship's paper, curled by the water, 0.20 by 0.27 flat (X, Y),
              their middles at the pivot
bowler      - a man's hat, its brim at the pivot's height, its crown up
claret      - a glass of it, 0.18 tall, its foot at the pivot
white_flower - a carnation for a buttonhole, 0.05 across: the pivot where its stem goes through the
              cloth, the stem 0.07 down from there, the flower over it and looking ahead (-Y)
spent_flower - the same after an hour in the sea
suitcase    - of leather, its corners and lock of brass, its middle at the pivot, its lid ahead (-Y)
open_furnace - one of a boiler's three furnaces standing open (machinery.py's boiler_front has them
              shut): its middle at the pivot on the front's plate, looking ahead (-Y), its coals
              burning, its door swung back on its right
furnace_embers - what glows through the register and the ashpit of a shut one, its middle at the pivot
coal_heap   - 1.5 by 1.1 and 0.45 high on the plates, its middle at the pivot
stokehold   - black plates and frames before the bulkhead (X 0, looking along X) and her side (Y 0,
              looking along Y) of a boiler room's end, the corner of its plates at the pivot
torn_seam   - a seam of her side the ice has opened, seen from inside: a black slit along X, its
              plates peeled into the room (-Y), its middle at the pivot on the plate's face
hero_berg   - the iceberg close to (film_berg.py): the waterline at its pivot's height, its long way
              along X, the side she scrapes looking ahead (-Y), 27 m high
ice_shard_a to d - what breaks off it, a metre across, about their middles
torn_fore, torn_aft - what hangs out of her where she breaks (film_tear.py): out of her after piece's
              fore end and of her fore piece's after one, the pivot on her middle line at her main
              deck, X to her bow
broken_board, broken_board_short, torn_leaf - what flies out of the break: deck boards broken off at
              both ends along X, and a curled leaf of her plate, their middles at the pivot
"""

import itertools
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
import film_berg  # noqa: E402
import film_tear  # noqa: E402
from boat_hull import LENGTH, half_breadth, hull_point, planked, stations  # noqa: E402
from clock import clock_face  # noqa: E402
from kit import (  # noqa: E402
    box,
    box_uv,
    clear,
    faced,
    finish,
    join,
    lathe,
    loft,
    mesh,
    move,
    part,
    rivet,
    save,
    slab,
    spline,
    stage,
    swept,
    triangles,
    tube,
)


def nest_bell(at):
    owner = part("nest_bell", at)
    outside = [
        (0.0, -0.030),
        (0.045, -0.034),
        (0.078, -0.055),
        (0.094, -0.100),
        (0.100, -0.170),
        (0.112, -0.230),
        (0.134, -0.272),
        (0.150, -0.292),
        (0.146, -0.300),
    ]
    inside = [(radius - 0.012, z + 0.006) for radius, z in reversed(outside[2:-1])]
    bell = lathe([*outside, *inside, (0.0, -0.05)], 40)
    crown = tube(
        [
            (-0.022, 0, -0.035),
            (-0.020, 0, -0.008),
            (0, 0, 0.004),
            (0.020, 0, -0.008),
            (0.022, 0, -0.035),
        ],
        0.009,
        8,
    )
    mesh(owner, "Brass", join(bell, crown), 35.0)
    return owner


def bell_rope(at):
    owner = part("bell_rope", at)
    clapper = join(
        tube([(0, 0, -0.06), (0, 0, -0.27)], 0.006, 6),
        move(
            lathe([(0, 0.026), (0.020, 0.016), (0.026, 0.0), (0.020, -0.016), (0, -0.026)], 14),
            (0, 0, -0.285),
        ),
    )
    mesh(owner, "Iron", clapper, 40.0)
    line = spline([(0, 0, -0.31), (0.004, 0, -0.42), (-0.003, 0, -0.55), (0.002, 0, -0.74)], 5)
    knots = [
        move(
            lathe([(0, 0.022), (0.015, 0.012), (0.018, 0.0), (0.014, -0.014), (0, -0.022)], 10),
            (0, 0, z),
        )
        for z in (-0.40, -0.72)
    ]
    mesh(owner, "Hemp", join(tube(line, 0.0075, 7), *knots), 70.0)
    return owner


def bell_arm(at):
    """Out of the mast's fore face, which stands 0.72 behind the pivot."""
    owner = part("bell_arm", at)
    back = 0.74
    bars = [
        tube(spline([(0, back, 0.02), (0, back * 0.5, 0.055), (0, 0.0, 0.03)], 6), 0.018, 8),
        tube(spline([(0, back, -0.26), (0, back * 0.62, -0.10), (0, 0.18, 0.02)], 6), 0.012, 8),
        box((0.10, 0.02, 0.42), (0, back, -0.10), 0.006),
        tube([(0, 0, 0.034), (0, 0, -0.004)], 0.011, 8),
    ]
    mesh(owner, "Iron", join(*bars), 40.0)
    return owner


def coal_shovel(at):
    owner = part("coal_shovel", at)
    grip = tube(spline([(-0.052, 0, -0.012), (-0.045, 0, -0.075), (0, 0, -0.125)], 5), 0.0085, 8)
    other = tube(spline([(0.052, 0, -0.012), (0.045, 0, -0.075), (0, 0, -0.125)], 5), 0.0085, 8)
    bar = tube([(-0.056, 0, -0.010), (0.056, 0, -0.010)], 0.0155, 10)
    shaft = tube([(0, 0, -0.115), (0, 0.004, -0.50), (0, 0.020, -0.78)], 0.0175, 10)
    mesh(owner, "Tread", join(bar, shaft), 50.0)
    blade = []
    for z, wide, deep, _bow in (
        (-0.74, 0.020, 0.012, 0.000),
        (-0.80, 0.060, 0.018, 0.012),
        (-0.86, 0.128, 0.026, 0.020),
        (-0.98, 0.136, 0.026, 0.020),
        (-1.10, 0.140, 0.022, 0.012),
    ):
        row = []
        for step in range(11):
            share = step / 10 * 2 - 1
            row.append(
                Vector(
                    (
                        share * wide,
                        deep + 0.012 - abs(share) ** 3 * (0.034 if wide > 0.1 else 0.012),
                        z,
                    )
                )
            )
        for step in range(10, -1, -1):
            share = step / 10 * 2 - 1
            row.append(
                Vector(
                    (
                        share * wide,
                        deep + 0.0155 - abs(share) ** 3 * (0.034 if wide > 0.1 else 0.012),
                        z,
                    )
                )
            )
        blade.append(row)
    mesh(
        owner,
        "Plate",
        join(loft(blade), grip, other, tube([(0, 0.016, -0.70), (0, 0.022, -0.80)], 0.022, 10)),
        40.0,
    )
    return owner


def outline(swell):
    """Half the violin's width by how far down it is, 0 at its button."""
    points = [
        (0.0, 0.020),
        (0.008, 0.055),
        (0.030, 0.088),
        (0.072, 0.103),
        (0.112, 0.094),
        (0.142, 0.066),
        (0.176, 0.054),
        (0.208, 0.058),
        (0.236, 0.074),
        (0.272, 0.083),
        (0.318, 0.074),
        (0.346, 0.044),
        (0.355, 0.014),
    ]
    line = spline([(wide + swell, 0, -down) for down, wide in points], 3)
    return [(max(point.x, 0.004), point.z) for point in line]


def strung(owner, chinned=1, grown=lambda bm: bm, metal=()):
    """A violin, or what is grown from one, its strings and what more of it is metal in one."""
    half = outline(0.0)
    edge = outline(0.0035)

    def ring(line, y):
        return [Vector((x, y, z)) for x, z in line] + [
            Vector((-x, y, z)) for x, z in reversed(line)
        ]

    ribs = [ring(half, 0.0), ring(half, 0.030)]

    def plate(y0, out):
        rows = [ring(edge, y0), ring(edge, y0 + out * 0.004)]
        for share, rise in ((0.86, 0.008), (0.62, 0.013), (0.34, 0.0165), (0.08, 0.018)):
            rows.append(
                [
                    Vector(
                        (p.x * share, y0 + out * rise, -0.18 + (p.z + 0.18) * (0.25 + 0.75 * share))
                    )
                    for p in ring(edge, 0.0)
                ]
            )
        return loft(rows)

    neck = loft(
        [
            [
                Vector((x * w, y + d, z))
                for x, y in ((-1, 0.0), (-0.7, 0.012), (0, 0.018), (0.7, 0.012), (1, 0.0))
            ]
            for z, w, d in (
                (-0.345, 0.0160, -0.006),
                (-0.42, 0.0135, -0.004),
                (-0.485, 0.0120, 0.000),
            )
        ]
    )
    box_ = loft(
        [
            [Vector((x * w, y, z)) for x, y in ((-1, -0.004), (-1, d), (1, d), (1, -0.004))]
            for z, w, d in ((-0.482, 0.012, 0.018), (-0.53, 0.0115, 0.026), (-0.565, 0.009, 0.030))
        ]
    )
    scroll = move(
        lathe(
            [
                (0, 0.019),
                (0.009, 0.017),
                (0.013, 0.010),
                (0.016, 0.0),
                (0.013, -0.010),
                (0.009, -0.017),
                (0, -0.019),
            ],
            16,
            "X",
        ),
        (0, 0.020, -0.578),
    )
    mesh(
        owner,
        "Wood",
        grown(join(loft(ribs), plate(0.0, -1.0), plate(0.030, 1.0), neck, box_, scroll)),
        45.0,
    )
    board = loft(
        [
            [
                Vector((x * w, y - 0.006 * (1 - x * x), z))
                for x, y in (
                    (-1, -0.022),
                    (-0.5, -0.022),
                    (0, -0.022),
                    (0.5, -0.022),
                    (1, -0.022),
                    (1, -0.015),
                    (-1, -0.015),
                )
            ]
            for z, w in ((-0.215, 0.021), (-0.35, 0.016), (-0.485, 0.012))
        ]
    )
    tail = loft(
        [
            [Vector((x * w, -0.026 - 0.003 * (1 - x * x), z)) for x in (-1, 0, 1)]
            + [Vector((x * w, -0.021, z)) for x in (1, -1)]
            for z, w in ((-0.012, 0.010), (-0.115, 0.021))
        ]
    )
    rest = [
        move(
            lathe(
                [(0.0, 0.004), (0.026, 0.004), (0.031, 0.0), (0.026, -0.004), (0.0, -0.004)],
                18,
                "Y",
            ),
            (0.055, -0.022, -0.030),
        )
    ] * chinned
    pegs = [
        tube(
            [
                (-0.030, 0.008 + 0.004 * i, -0.496 - 0.016 * i),
                (0.030, 0.008 + 0.004 * i, -0.496 - 0.016 * i),
            ],
            0.0032,
            6,
        )
        for i in range(4)
    ]
    holes = [
        tube(
            spline(
                [
                    (side * 0.028, -0.0135, -0.165),
                    (side * 0.040, -0.0125, -0.180),
                    (side * 0.036, -0.0135, -0.200),
                    (side * 0.046, -0.0115, -0.222),
                ],
                4,
            ),
            0.0024,
            6,
        )
        for side in (-1, 1)
    ]
    mesh(owner, "Iron", grown(join(board, tail, *rest, *pegs, *holes)), 50.0)
    bridge = slab(-0.020, 0.020, -0.040, -0.016, -0.192, -0.188, 0.001)
    strings = [
        tube(
            [(x, -0.028, -0.112), (x * 1.05, -0.041, -0.190), (x * 0.55, -0.0285, -0.482)],
            0.0007,
            4,
        )
        for x in (-0.0165, -0.0055, 0.0055, 0.0165)
    ]
    mesh(owner, "Bright", join(grown(join(*strings)), *metal), 60.0)
    mesh(owner, "Tread", grown(bridge), 40.0)
    return owner


def violin(at):
    return strung(part("violin", at))


def cello(at):
    """The violin's shape grown, its ribs the deeper, stood on its spike."""
    owner = part("cello", at)
    way = (
        Matrix.Translation((0.0, 0.0, 0.20))
        @ Matrix.Rotation(math.pi, 4, "Y")
        @ Matrix.Diagonal((2.0, 3.0, 2.0, 1.0))
    )
    spike = tube([(0.0, 0.045, 0.0), (0.0, 0.045, 0.22)], 0.005, 8)
    return strung(owner, 0, lambda bm: move(bm, matrix=way), [spike])


def violin_bow(at):
    owner = part("violin_bow", at)
    stick = tube(
        spline(
            [
                (0, 0.012, 0.03),
                (0, 0.010, -0.10),
                (0, 0.004, -0.38),
                (0, 0.010, -0.66),
                (0, 0.016, -0.70),
            ],
            6,
        ),
        0.0042,
        7,
    )
    mesh(owner, "Wood", join(stick, box((0.010, 0.026, 0.016), (0, 0.002, -0.695), 0.002)), 45.0)
    mesh(owner, "Iron", box((0.012, 0.022, 0.050), (0, 0.000, -0.015), 0.003), 40.0)
    mesh(owner, "Linen", slab(-0.005, 0.005, -0.0135, -0.0125, -0.69, -0.03, 0.0002), 60.0)
    return owner


def clock_1140(at):
    owner = part("clock_1140", at)
    brass, dial, marks = clock_face((0.0, -0.012, 0.0), 0.165, (11, 40))
    mesh(owner, "Brass", brass, 40.0)
    mesh(owner, "White", dial, 35.0)
    mesh(owner, "Iron", marks, 35.0)
    return owner


def boat_lantern(at):
    owner = part("boat_lantern", at)
    foot = [
        (0.0, 0.0),
        (0.066, 0.0),
        (0.071, 0.005),
        (0.071, 0.012),
        (0.062, 0.020),
        (0.058, 0.046),
        (0.049, 0.055),
        (0.024, 0.058),
        (0.020, 0.072),
        (0.0, 0.074),
    ]
    hood = [
        (0.0, 0.196),
        (0.049, 0.196),
        (0.055, 0.202),
        (0.052, 0.211),
        (0.034, 0.224),
        (0.029, 0.244),
        (0.036, 0.249),
        (0.034, 0.257),
        (0.012, 0.266),
        (0.0, 0.267),
    ]
    iron = [lathe(foot, 28), lathe(hood, 28)]
    # The two side tubes its air comes down, a guard about its glass, and its bail.
    for side in (-1.0, 1.0):
        iron.append(
            tube(
                [
                    (side * 0.056, 0.0, 0.034),
                    (side * 0.080, 0.0, 0.050),
                    (side * 0.085, 0.0, 0.120),
                    (side * 0.080, 0.0, 0.196),
                    (side * 0.050, 0.0, 0.214),
                ],
                0.0065,
                8,
            )
        )
    for z in (0.104, 0.156):
        turns = [2.0 * math.pi * k / 28 for k in range(28)]
        ring = [(0.051 * math.cos(a), 0.051 * math.sin(a), z) for a in turns]
        iron.append(tube(ring, 0.0016, 5, closed=True))
    arch = [math.pi * k / 16 for k in range(17)]
    bail = [(0.083 * math.cos(a), 0.0, 0.150 + 0.190 * math.sin(a)) for a in arch]
    iron.append(tube(bail, 0.0022, 6))
    glass = [
        (0.034, 0.060),
        (0.044, 0.085),
        (0.0475, 0.120),
        (0.043, 0.160),
        (0.032, 0.197),
        (0.0305, 0.197),
        (0.0415, 0.160),
        (0.046, 0.120),
        (0.0425, 0.085),
        (0.0325, 0.060),
    ]
    flame = [
        (0.0, 0.074),
        (0.006, 0.079),
        (0.0095, 0.091),
        (0.0080, 0.106),
        (0.0040, 0.121),
        (0.0, 0.132),
    ]
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Glass", lathe(glass, 28), 50.0)
    mesh(owner, "Fire", lathe(flame, 12), 80.0)
    return owner


def claret(at):
    owner = part("claret", at)
    glass = [
        (0.0, 0.0),
        (0.035, 0.0),
        (0.0355, 0.0012),
        (0.026, 0.0030),
        (0.0090, 0.0065),
        (0.0040, 0.014),
        (0.0034, 0.050),
        (0.0040, 0.078),
        (0.0120, 0.0865),
        (0.0260, 0.0990),
        (0.0345, 0.1180),
        (0.0362, 0.1360),
        (0.0338, 0.1590),
        (0.0300, 0.1800),
        (0.0292, 0.1803),
        (0.0330, 0.1590),
        (0.0354, 0.1360),
        (0.0337, 0.1185),
        (0.0252, 0.1000),
        (0.0110, 0.0880),
        (0.0, 0.0855),
    ]
    wine = [
        (0.0, 0.0862),
        (0.0108, 0.0886),
        (0.0249, 0.1006),
        (0.0333, 0.1188),
        (0.0350, 0.1360),
        (0.0338, 0.1490),
        (0.0342, 0.1497),
    ]
    face = [(0.0342, 0.1497), (0.0330, 0.1491), (0.0, 0.1490)]
    # Its gilt lip, solid: what is seen through leaves the lens nothing to focus on.
    lip = [(0.0290, 0.1796), (0.0298, 0.1808), (0.0304, 0.1796), (0.0309, 0.1772), (0.0299, 0.1772)]
    # Its sides as the lens sees them from ahead, solid too: the glass itself blurs away with the room.
    ahead = math.radians(86.0)
    sides = [
        swept(
            [
                (way * r * math.sin(ahead), -r * math.cos(ahead), z)
                for r, z in spline(glass[6:14], 3)
            ],
            [0.0003, *[0.00042] * 20, 0.0003],
            8,
        )
        for way in (-1.0, 1.0)
    ]
    mesh(owner, "Glass", lathe(glass, 48), 50.0)
    mesh(owner, "Silver", join(*sides), 60.0)
    mesh(owner, "Upholstery", lathe(wine, 48), 40.0)
    mesh(owner, "Leather", lathe(face, 48), 40.0)
    mesh(owner, "Brass", lathe(lip, 48), 40.0)
    return owner


# How far along a carnation's petal its rows lie; from the fourth on it is its pale rim.
PETAL_ROWS, PETAL_RIM = (0.0, 0.18, 0.36, 0.54, 0.70, 0.84, 0.94, 1.0), 3


def petal(draw, long, wide, rises, turn, limp=0.0, teeth=10):
    """One of a carnation's: a narrow claw that opens to a ruffled fan, its edge cut in teeth.

    Both its sides, as its throat and its rim. `limp`, 0 to 1, is how far water has taken it down.
    """
    columns = 2 * teeth
    waves, phase = draw.uniform(1.5, 2.6), draw.uniform(0.0, 6.28)
    deep = draw.uniform(0.0024, 0.0044) * (1.0 - 0.45 * limp)
    curls = draw.uniform(0.5, 1.5)
    hangs = limp * draw.uniform(0.9, 2.3)
    narrows = 1.0 - 0.42 * limp * draw.uniform(0.5, 1.0)
    cuts = [draw.uniform(0.55, 1.25) for _ in range(columns + 1)]
    around = Matrix.Rotation(turn, 3, "Z")
    above = around @ Vector((0.0, math.sin(rises), math.cos(rises)))
    lines, at, tilt = [], Vector((0.0, 0.0)), rises
    for row, share in enumerate(PETAL_ROWS):
        if row:
            step = long * (share - PETAL_ROWS[row - 1])
            tilt = rises + curls * (0.30 - share) * share * 1.6 - hangs * share**1.4
            at = at + Vector((math.cos(tilt), math.sin(tilt))) * step
        line = []
        for column in range(columns + 1):
            across = column / columns * 2.0 - 1.0
            half = wide * narrows * (0.10 + 0.90 * share**1.05)
            # A fan's edge is round, and only its last rows are cut.
            short = long * share * 0.26 * across**2
            if row >= len(PETAL_ROWS) - 2:
                cut = 0.058 if row == len(PETAL_ROWS) - 1 else 0.012
                short += long * cut * cuts[column] * (column % 2)
            wave = deep * share**1.7 * math.sin(across * math.pi * waves + phase)
            wave += 0.30 * deep * share**4 * math.sin(across * math.pi * 5.6 + 2.0 * phase)
            out = at.x - short * math.cos(tilt) - wave * math.sin(tilt)
            up = at.y - short * math.sin(tilt) + wave * math.cos(tilt)
            line.append(Vector((across * half, -out, up)))
        lines.append(line)
    made = []
    for rows in (range(PETAL_RIM + 1), range(PETAL_RIM, len(PETAL_ROWS))):
        sides = []
        for way, under in ((1.0, 0.0), (-1.0, 0.00022)):
            bm = bmesh.new()
            grid = [
                [bm.verts.new(around @ (place - Vector((0.0, 0.0, under)))) for place in lines[row]]
                for row in rows
            ]
            for low, high in itertools.pairwise(grid):
                for corners in zip(low, low[1:], high[1:], high, strict=False):
                    bm.faces.new(corners)
            sides.append(faced(bm, lambda _, way=way: above * way))
        made.append(join(*sides))
    return made


def rounded(made, heart, share):
    """Lit as one round thing and less leaf by leaf: every normal turned to look away from its heart."""
    made.modifiers.clear()
    data = made.data
    data.normals_split_custom_set_from_vertices(
        [
            (own.vector * (1.0 - share) + (vert.co - heart).normalized() * share).normalized()
            for own, vert in zip(data.vertex_normals, data.vertices, strict=True)
        ]
    )


def carnation(owner, seed, rows, limp=0.0, lost=0.0):
    """A bloom over the cup it grows from, its stem through a buttonhole, looking up at whoever is by."""
    draw = random.Random(seed)
    throats, rims = [], []
    # From the outermost row in: fewer, shorter, more upright, till they crowd its heart.
    for count, long, wide, rises in rows:
        first = draw.uniform(0.0, 6.28)
        for index in range(count):
            turn = first + 2.0 * math.pi * (index + draw.uniform(-0.22, 0.22)) / count
            grown, lifts = draw.uniform(0.88, 1.08), draw.uniform(-0.12, 0.12)
            if draw.random() < lost:
                continue
            throat, rim = petal(draw, long * grown, wide * grown, rises + lifts, turn, limp)
            throats.append(throat)
            rims.append(rim)
    # So full that no gap between its petals is seen to the bottom of.
    heart = [(0.0, -0.003), (0.0046, -0.001), (0.0060, 0.0016), (0.0044, 0.0040), (0.0, 0.0050)]
    throats.append(lathe(heart, 16))
    looks = Matrix.Translation((0.0, -0.015, 0.021)) @ Matrix.Rotation(math.radians(50.0), 4, "X")
    # Its cup: a tube that splits into five points, two scales about its foot.
    cup = lathe(
        [(0.0, -0.0225), (0.0026, -0.0222), (0.0041, -0.0195), (0.0047, -0.012), (0.0053, -0.003)],
        20,
    )
    points = [
        move(
            loft(
                [
                    [
                        (-0.0030, 0.0, 0.0),
                        (0.0030, 0.0, 0.0),
                        (0.0030, 0.0006, 0.0),
                        (-0.0030, 0.0006, 0.0),
                    ],
                    [
                        (-0.0019, -0.0014, 0.0045),
                        (0.0019, -0.0014, 0.0045),
                        (0.0019, -0.0008, 0.0045),
                        (-0.0019, -0.0008, 0.0045),
                    ],
                    [
                        (-0.0002, -0.0036, 0.0082),
                        (0.0002, -0.0036, 0.0082),
                        (0.0002, -0.0033, 0.0082),
                        (-0.0002, -0.0033, 0.0082),
                    ],
                ]
            ),
            matrix=Matrix.Rotation(2.0 * math.pi * k / 5.0, 4, "Z")
            @ Matrix.Translation((0.0, -0.0050, -0.0035)),
        )
        for k in range(5)
    ]
    scales = lathe([(0.0030, -0.0235), (0.0050, -0.0205), (0.0054, -0.0170), (0.0044, -0.0160)], 16)
    stem = [
        (0.0, -0.0005, 0.0065),
        (0.0, 0.0015, -0.012),
        (0.0015, 0.002, -0.040),
        (0.004, 0.0, -0.070),
    ]
    leaves = [
        swept(
            spline(
                [
                    (0.0005, 0.001, -0.016),
                    (way * 0.006, -0.004, -0.007),
                    (way * 0.014, -0.010, -0.001),
                    (way * 0.024, -0.012, -0.006 - 0.010 * limp),
                ],
                3,
            ),
            [0.0008, 0.0012, 0.0015, 0.0016, 0.0016, 0.0015, 0.0013, 0.0010, 0.0006, 0.0002],
            6,
        )
        for way in (-1.0, 1.0)
    ]
    middle = looks @ Vector((0.0, 0.0, -0.004))
    rounded(mesh(owner, "Linen", move(join(*rims), matrix=looks), 180.0), middle, 0.28)
    rounded(mesh(owner, "Canvas", move(join(*throats), matrix=looks), 180.0), middle, 0.28)
    green = join(
        move(join(cup, scales, *points), matrix=looks), tube(spline(stem, 5), 0.0015, 10), *leaves
    )
    mesh(owner, "Baize", green, 50.0)


def white_flower(at):
    owner = part("white_flower", at)
    rows = (
        (7, 0.0246, 0.0172, 0.02),
        (7, 0.0236, 0.0170, 0.30),
        (6, 0.0218, 0.0160, 0.60),
        (6, 0.0196, 0.0140, 0.90),
        (5, 0.0176, 0.0116, 1.16),
        (4, 0.0160, 0.0092, 1.36),
        (3, 0.0146, 0.0070, 1.52),
    )
    carnation(owner, 1912, rows)
    return owner


def spent_flower(at):
    """The same after an hour in the sea: petals gone from it, the others limp and stuck together."""
    owner = part("spent_flower", at)
    rows = (
        (6, 0.0240, 0.0158, -0.24),
        (6, 0.0230, 0.0156, 0.14),
        (6, 0.0212, 0.0146, 0.50),
        (5, 0.0190, 0.0128, 0.86),
        (5, 0.0172, 0.0106, 1.14),
        (4, 0.0154, 0.0084, 1.36),
        (3, 0.0140, 0.0064, 1.52),
    )
    carnation(owner, 1913, rows, limp=0.5, lost=0.16)
    return owner


def suitcase(at):
    owner = part("suitcase", at)
    wide, deep, high = 0.66, 0.21, 0.43
    body = box((wide, deep, high), (0, 0, 0), 0.022, 3)
    straps = [
        slab(
            x - 0.021,
            x + 0.021,
            -deep / 2 - 0.005,
            deep / 2 + 0.005,
            -high / 2 - 0.005,
            high / 2 + 0.005,
            0.004,
        )
        for x in (-0.19, 0.19)
    ]
    grip = tube(
        spline(
            [
                (-0.075, 0, high / 2),
                (-0.062, 0, high / 2 + 0.036),
                (0.062, 0, high / 2 + 0.036),
                (0.075, 0, high / 2),
            ],
            5,
        ),
        0.010,
        8,
    )
    mesh(owner, "Leather", join(body, *straps, grip), 45.0)
    corners = [
        box(
            (0.058, 0.058, 0.058),
            (x * (wide / 2 - 0.024), y * (deep / 2 - 0.024), z * (high / 2 - 0.024)),
            0.018,
            2,
        )
        for x in (-1, 1)
        for y in (-1, 1)
        for z in (-1, 1)
    ]
    locks = [
        slab(x - 0.026, x + 0.026, -deep / 2 - 0.009, -deep / 2 + 0.002, 0.10, 0.145, 0.003)
        for x in (-0.09, 0.09)
    ]
    mesh(owner, "Brass", join(*corners, *locks), 45.0)
    return owner


# Half as long as the seam has opened, metres, and how far each of its lips has parted from its line.
SEAM = 1.72
PARTED = (0.24, 0.17)


def lump_of_coal(draw, size, flat=1.0):
    """Split along flat faces, no two alike."""
    bm = bmesh.new()
    for _ in range(11):
        way = Vector((draw.gauss(0, 1), draw.gauss(0, 1), draw.gauss(0, 1))).normalized() * size
        bm.verts.new((way.x, way.y, way.z * flat))
    bmesh.ops.convex_hull(bm, input=bm.verts)
    loose = [vert for vert in bm.verts if not vert.link_faces]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    return bm


# An open furnace: how wide its mouth is, how far its casting stands out over the shut door it hides
# and how far out its bricks end, all radii and metres.
MOUTH, CASTING, BRICKS = 0.37, 0.27, 0.125


def open_furnace(at):
    owner = part("open_furnace", at)
    draw = random.Random(24)
    iron, bright, fire, brick, clinker = [], [], [], [], []
    casting = [
        (MOUTH, BRICKS + 0.03),
        (MOUTH, CASTING - 0.018),
        (MOUTH + 0.012, CASTING - 0.004),
        (MOUTH + 0.03, CASTING),
        (MOUTH + 0.075, CASTING - 0.004),
        (MOUTH + 0.092, CASTING - 0.026),
        (MOUTH + 0.10, 0.17),
        (MOUTH + 0.125, 0.125),
        (MOUTH + 0.205, 0.115),
        (MOUTH + 0.222, 0.10),
        (MOUTH + 0.222, 0.0),
    ]
    iron.append(lathe(casting, 56, "-Y"))
    for k in range(12):
        a = 2 * math.pi * (k + 0.5) / 12
        reach = MOUTH + 0.165
        bright.append(rivet((reach * math.cos(a), -0.115, reach * math.sin(a)), 0.021))
    # Down its bore the bricks glow the more the farther in: rings of them, and white heat within.
    brick.append(lathe([(0.27, BRICKS), (MOUTH + 0.004, BRICKS + 0.035)], 48, "-Y"))
    fire.append(lathe([(0.0, BRICKS - 0.004), (0.275, BRICKS - 0.004)], 40, "-Y"))
    # Its bed: white hot under, heaped from the sill to the back with lumps half alight.
    sill, back = Vector((0.0, -BRICKS - 0.095, -0.155)), Vector((0.0, -BRICKS - 0.004, -0.02))
    rows = []
    for k in range(9):
        spot = sill.lerp(back, k / 8.0)
        half = math.sqrt(MOUTH * MOUTH - spot.z * spot.z) * 0.99
        rows.append([Vector((x, spot.y, spot.z)) for x in (-half, -half / 3, half / 3, half)])
    fire.append(loft(rows, first=False, last=False, closed=False))
    for _ in range(230):
        share = draw.random()
        spot = sill.lerp(back, share)
        low = -math.sqrt(MOUTH * MOUTH - 0.01) if share < 0.12 else spot.z
        z = draw.uniform(low, spot.z)
        half = math.sqrt(max(MOUTH * MOUTH - z * z, 0.0)) - 0.02
        size = draw.uniform(0.016, 0.040)
        lump = move(lump_of_coal(draw, size), (draw.uniform(-half, half), spot.y, z + size * 0.3))
        (brick if draw.random() < 0.26 else clinker).append(lump)
    # Its door on its two hinges, back past its own breadth, the plate that shields it inside.
    hinge = Vector((MOUTH + 0.12, -CASTING + 0.02, 0.0))
    swings = Matrix.Translation(hinge) @ Matrix.Rotation(math.radians(112.0), 4, "Z")
    leaf = [
        lathe(
            [(0.0, 0.052), (0.25, 0.046), (0.36, 0.030), (0.395, 0.016), (0.40, 0.0), (0.0, 0.0)],
            48,
            "-Y",
        ),
        move(
            lathe([(0.0, 0.0), (0.33, 0.0), (0.335, 0.012), (0.0, 0.012)], 40, "Y"), (0, 0.022, 0)
        ),
    ]
    for x, z in ((0.17, 0.17), (-0.17, 0.17), (0.17, -0.17), (-0.17, -0.17)):
        leaf.append(rivet((x, 0.034, z), 0.016, "Y"))
    for z in (-0.16, 0.16):
        leaf.append(slab(-0.02, 0.46, -0.062, -0.040, z - 0.026, z + 0.026, 0.004))
        iron.append(
            slab(hinge.x - 0.03, hinge.x + 0.03, hinge.y, -0.10, z - 0.045, z + 0.045, 0.005)
        )
        bright.append(move(tube([(0, 0, -0.06), (0, 0, 0.06)], 0.013, 10), (*hinge.xy, z)))
    # Hung from the hinge by its right rim, seen shut.
    for piece in leaf:
        iron.append(move(piece, matrix=swings @ Matrix.Translation((-0.46, -0.02, 0.0))))
    grip = tube(
        [(-0.30, -0.05, 0.10), (-0.33, -0.10, 0.09), (-0.33, -0.10, -0.09), (-0.30, -0.05, -0.10)],
        0.011,
        8,
    )
    bright.append(move(grip, matrix=swings @ Matrix.Translation((-0.46, -0.02, 0.0))))
    mesh(owner, "Plate", join(*iron), 38.0)
    mesh(owner, "Bright", join(*bright), 38.0)
    mesh(owner, "Glow", join(*brick), 60.0)
    mesh(owner, "Fire", join(*fire), 15.0)
    mesh(owner, "Coal", join(*clinker), 15.0)
    return owner


def furnace_embers(at):
    """Over the dark slabs machinery.py's boiler_front has there, a hair out."""
    owner = part("furnace_embers", at)
    slots = [
        slab(x - 0.03, x + 0.03, -0.0635, -0.0615, -0.2, -0.02, 0.0)
        for x in (-0.24 + 0.12 * k for k in range(5))
    ]
    mesh(owner, "Fire", join(*slots, slab(-0.3, 0.3, -0.013, -0.011, -0.78, -0.62, 0.0)), 15.0)
    return owner


def coal_heap(at):
    owner = part("coal_heap", at)
    draw = random.Random(31)
    half, deep, high = 0.75, 0.55, 0.45

    def stands(x, y):
        off = math.hypot(x / half, y / deep)
        return high * max(1.0 - off, 0.0) ** 0.8 * (1.0 + 0.12 * math.sin(9.0 * x + 4.0 * y))

    under = bmesh.new()
    count = 18
    grid = [
        [
            under.verts.new((x, y, stands(x, y) - 0.03))
            for y in (deep * (2.0 * j / count - 1.0) for j in range(count + 1))
        ]
        for x in (half * (2.0 * i / count - 1.0) for i in range(count + 1))
    ]
    for low, up in zip(grid, grid[1:]):
        for j in range(count):
            under.faces.new((low[j], up[j], up[j + 1], low[j + 1]))
    lumps = [under]
    for _ in range(560):
        a, off = draw.uniform(0.0, 2 * math.pi), draw.random() ** 0.6 * 1.18
        x, y = half * off * math.cos(a), deep * off * math.sin(a)
        size = 0.018 + 0.062 * draw.random() ** 2.4
        lumps.append(move(lump_of_coal(draw, size, 0.8), (x, y, stands(x, y) + size * 0.25)))
    mesh(owner, "Coal", join(*lumps), 15.0)
    return owner


def framed(long, high, frames, stringers, draw):
    """A wall of lapped plates and the frames before them, along X from 0, up Z, looking ahead (-Y)."""
    plates, ribs = [], []
    strakes = [0.0, 1.22, 2.30, 3.42, high]
    for row, (low, up) in enumerate(zip(strakes, strakes[1:])):
        out = 0.0 if row % 2 else 0.012
        plates.append(slab(0.0, long, -out - 0.004, 0.03, low - 0.05, up + 0.05, 0.002))
        if not row:
            continue
        # Two rows of rivets along each lap, and a butt here and there.
        for at in (0.028, -0.028):
            for k in range(int(long / 0.085)):
                x = 0.04 + 0.085 * k + (0.0425 if at < 0 else 0.0)
                if x < long:
                    plates.append(rivet((x, -0.016, low + at), 0.0125))
    for x in (long * 0.31, long * 0.72):
        for low, up in zip(strakes, strakes[1:]):
            x += draw.uniform(-0.5, 0.5)
            plates.append(slab(x - 0.07, x + 0.07, -0.022, 0.0, low + 0.06, up - 0.06, 0.002))
            for side in (-0.042, 0.042):
                for k in range(int((up - low - 0.16) / 0.1)):
                    plates.append(rivet((x + side, -0.022, low + 0.1 + 0.1 * k), 0.0125))
    for x in frames:
        ribs.append(slab(x - 0.006, x + 0.006, -0.17, -0.004, 0.0, high, 0.002))
        ribs.append(slab(x - 0.006, x + 0.082, -0.182, -0.17, 0.0, high, 0.002))
        ribs.append(slab(x - 0.082, x + 0.006, -0.028, -0.012, 0.0, high, 0.002))
        for k in range(int(high / 0.12)):
            ribs.append(rivet((x - 0.045, -0.028, 0.06 + 0.12 * k), 0.0115))
        # The bracket at its foot.
        foot = [(-0.17, 0.0), (-0.52, 0.0), (-0.52, 0.05), (-0.25, 0.44), (-0.17, 0.44)]
        ribs.append(loft([[Vector((x + side, y, z)) for y, z in foot] for side in (-0.006, 0.006)]))
    for z in stringers:
        ribs.append(slab(0.0, long, -0.205, -0.182, z - 0.075, z + 0.075, 0.003))
        ribs.append(slab(0.0, long, -0.26, -0.192, z - 0.083, z - 0.071, 0.002))
    return plates, ribs


def stokehold(at):
    owner = part("stokehold", at)
    draw = random.Random(6)
    high = 4.6
    # The bulkhead runs away from the corner along +Y and looks along +X.
    along = Matrix.Rotation(math.pi / 2, 4, "Z")
    plates, ribs = framed(10.4, high, [0.55 + 0.92 * k for k in range(11)], (2.95,), draw)
    whole = [move(piece, matrix=along) for piece in plates]
    bars = [move(piece, matrix=along) for piece in ribs]
    # Her side looks along +Y: turned about, so its X runs back to the corner.
    turn = Matrix.Translation((4.2, 0.0, 0.0)) @ Matrix.Rotation(math.pi, 4, "Z")
    plates, ribs = framed(4.2, high, [4.2 - x for x in (0.42, 1.24, 2.06, 2.88, 3.70)], (), draw)
    whole += [move(piece, matrix=turn) for piece in plates]
    bars += [move(piece, matrix=turn) for piece in ribs]
    mesh(owner, "Iron", join(*bars), 38.0)
    mesh(owner, "Plate", join(*whole), 38.0)
    return owner


def torn_seam(at):
    owner = part("torn_seam", at)
    draw = random.Random(1912)
    count = 46
    xs = [SEAM * (2.0 * i / count - 1.0) for i in range(count + 1)]
    ragged = [[draw.uniform(-0.035, 0.035) for _ in xs] for _ in PARTED]

    def lip(side, i):
        """Where the hole ends over (0) or under (1) its line."""
        share = abs(xs[i]) / SEAM
        open_ = PARTED[side] * (1.0 - share**2.4) + 0.012
        bow = 0.05 * math.sin(xs[i] * 2.1 + 0.6)
        return bow + (1 - 2 * side) * max(open_ + ragged[side][i] * (1.0 - share**4), 0.006)

    def sheet(places):
        """Black, a hair out of the plate: from low to high at each x."""
        return loft(
            [
                [
                    Vector((x, y, z))
                    for y, z in ((-0.004, low), (-0.004, high), (0.02, high), (0.02, low))
                ]
                for x, low, high in places
            ]
        )

    dark = [sheet([(x, lip(1, i), lip(0, i)) for i, x in enumerate(xs)])]
    leaves, lips = [], []
    for side in (0, 1):
        up = 1.0 - 2.0 * side
        start = 1
        while start < count - 1:
            wide = draw.randint(3, 7)
            end = min(start + wide, count - 1)
            middle = abs(xs[(start + end) // 2]) / SEAM
            long = (0.12 + 0.30 * (1.0 - middle**2)) * draw.uniform(0.65, 1.25)
            turns = math.radians(draw.uniform(72.0, 128.0))
            twist = draw.uniform(-0.30, 0.30)
            torn = [draw.uniform(0.72, 1.12) for _ in range(start, end + 1)]
            rows = []
            for step in range(6):
                share = step / 5.0
                row = []
                for k, i in enumerate(range(start, end + 1)):
                    far = long * share * torn[k]
                    # Rolled back off the hole, tighter toward its torn edge.
                    angle = turns * share
                    out = far * math.sin(angle * 0.5) / max(angle * 0.5, 1e-3) if share else 0.0
                    lean = out * math.sin(angle * 0.5)
                    rise = out * math.cos(angle * 0.5) * 0.55
                    aside = twist * lean * (k / max(end - start, 1) - 0.5)
                    row.append(
                        Vector((xs[i] + aside, -0.006 - lean, lip(side, i) + up * (rise - 0.01)))
                    )
                rows.append(row)
            back = [[point + Vector((0.0, 0.011, 0.004 * up)) for point in row] for row in rows]
            leaves.append(
                loft([front + list(reversed(behind)) for front, behind in zip(rows[:5], back[:5])])
            )
            lips.append(
                loft([front + list(reversed(behind)) for front, behind in zip(rows[4:], back[4:])])
            )
            start = end
    mesh(owner, "Bright", join(*lips), 38.0)
    # The tear running on past its ends.
    for end in (-1, 1):
        x, z = end * (SEAM - 0.02), lip(0, 0 if end < 0 else count)
        line = [(x, z)]
        for _ in range(7):
            line.append(
                (
                    line[-1][0] + end * draw.uniform(0.05, 0.12),
                    line[-1][1] + draw.uniform(-0.06, 0.06),
                )
            )
        thin = [0.012 * (1.0 - i / 7.0) + 0.0008 for i in range(len(line))]
        dark.append(sheet([(x, z - w, z + w) for (x, z), w in zip(line, thin)]))
    mesh(owner, "Dark", join(*dark), 60.0)
    heads = []
    for side, off in ((0, 0.13), (0, 0.20), (1, 0.13), (1, 0.20)):
        for i in range(0, count + 1):
            x = xs[i]
            z = 0.05 * math.sin(x * 2.1 + 0.6) + (1 - 2 * side) * (PARTED[side] + off)
            # Those nearest the tear have sprung.
            if draw.random() < 0.30 * (1.0 - abs(x) / SEAM) + 0.05:
                continue
            heads.append(rivet((x, 0.0, z), 0.0125))
    mesh(owner, "Plate", join(*leaves, *heads), 38.0)
    return owner


# How high over its keel's chocks the water stands on an afloat boat: it rides light, so its boards are dry.
AFLOAT = 0.48
THWARTS = (-2.7, -1.6, -0.5, 0.6, 1.7, 2.7)


def fall(x):
    """What a boat's end is let down by: a block hooked to it and its three parts of rope."""
    hook = tube([Vector((x, 0.0, 0.84)), Vector((x, 0.0, 1.34))], 0.022, 8)
    block = slab(x - 0.055, x + 0.055, -0.10, 0.10, 1.30, 1.62)
    ropes = [
        tube([Vector((x, y, 1.58)), Vector((x, y * 0.8, 17.0))], 0.014, 7)
        for y in (-0.055, 0.0, 0.055)
    ]
    return hook, block, ropes


def page(name, bends, dog_eared):
    """A sheet of the ship's paper gone soft: 0.20 by 0.27, curled, its middle at the pivot."""

    def make(at):
        owner = part(name, at)
        across, along = 8, 10
        rows = []
        for i in range(along + 1):
            v = i / along - 0.5
            row = []
            for k in range(across + 1):
                u = k / across - 0.5
                curl = bends[0] * u * u + bends[1] * v * v + bends[2] * u * v
                lift = dog_eared * max(0.0, u + v - 0.62) ** 1.3
                ruffle = 0.004 * math.sin(9.0 * u + 13.0 * v)
                row.append((0.20 * u, 0.27 * v, curl + lift + ruffle))
            rows.append(row)
        sheet = [
            loft(rows, first=False, last=False, closed=False),
            loft([row[::-1] for row in rows], first=False, last=False, closed=False),
        ]
        under = move(sheet[1], (0.0, 0.0, -0.0012))
        mesh(owner, "White", join(sheet[0], under), 60.0)
        return owner

    return make


def bowler(at):
    """A man's hat, its brim at the pivot's height, its crown up."""
    owner = part("bowler", at)
    felt = [
        (0.0, 0.118),
        (0.030, 0.117),
        (0.058, 0.108),
        (0.078, 0.088),
        (0.087, 0.060),
        (0.090, 0.028),
        (0.092, 0.010),
        (0.104, 0.002),
        (0.126, 0.004),
        (0.140, 0.014),
        (0.146, 0.026),
        (0.142, 0.027),
        (0.135, 0.018),
        (0.124, 0.009),
        (0.104, 0.007),
        (0.088, 0.011),
        (0.083, 0.030),
        (0.078, 0.070),
        (0.055, 0.100),
        (0.0, 0.110),
    ]
    band = [(0.0905, 0.012), (0.0925, 0.014), (0.0915, 0.040), (0.0890, 0.041)]
    oval = Matrix.Diagonal((0.92, 1.12, 1.0, 1.0))
    mesh(owner, "Leather", move(lathe(felt, 40), matrix=oval), 60.0)
    mesh(owner, "Iron", move(lathe(band, 40), matrix=oval), 60.0)
    return owner


def oar(at):
    """Along Z: gripped at the pivot, its blade below and as wide along Y as it dips."""
    owner = part("oar", at)
    loom = [
        (0.13, 0.019),
        (0.10, 0.021),
        (-0.36, 0.021),
        (-0.42, 0.029),
        (-1.6, 0.030),
        (-3.5, 0.022),
    ]
    round_ = [(math.cos(math.tau * k / 12), math.sin(math.tau * k / 12)) for k in range(12)]
    shaft = loft([[(a * r, b * r, z) for a, b in round_] for z, r in loom])
    blade = [
        [
            (a * thick, b * wide, z)
            for a, b in ((-1, -0.6), (0, -1), (1, -0.6), (1, 0.6), (0, 1), (-1, 0.6))
        ]
        for z, wide, thick in (
            (-3.34, 0.020, 0.018),
            (-3.55, 0.058, 0.012),
            (-3.90, 0.074, 0.009),
            (-4.18, 0.078, 0.007),
            (-4.24, 0.066, 0.006),
        )
    ]
    mesh(owner, "Wood", join(shaft, loft(blade)), 40.0)
    return owner


def lifeboat(at, name="lifeboat", hung=False, oars=True):
    """`hung` on its falls, its oars stowed; or afloat, with them out or with nothing in its rowlocks."""
    owner = part(name, at)
    down = Matrix.Translation((0.0, 0.0, -AFLOAT))
    lining = []
    for side in (-1.0, 1.0):
        rows = [
            [hull_point(u, v, side, -0.022) for v in (0.0, 0.2, 0.4, 0.6, 0.8, 1.0)]
            for u in stations(40, 0.985)
        ]
        lining.append(
            faced(
                loft(rows, first=False, last=False, closed=False),
                lambda face, side=side: (0.0, -side, 0.3),
            )
        )
    wood = []
    for side in (-1.0, 1.0):
        for v, wide, deep, out in ((1.0, 0.034, 0.042, 0.004), (0.862, 0.016, 0.02, 0.012)):
            rows = []
            for u in stations(60, 0.988):
                p = hull_point(u, v, side, out)
                ring = ((-1.0, -0.8), (0.5, -1.0), (1.0, -0.4), (1.0, 0.4), (0.5, 1.0), (-1.0, 0.8))
                z = p.z - (0.03 if v == 1.0 else 0.0)
                rows.append([(p.x, p.y + side * wide * a, z + deep * b) for a, b in ring])
            wood.append(loft(rows))
    for end in (-1.0, 1.0):
        stem = [hull_point(end * u, 0.0, 1.0) for u in (0.70, 0.80, 0.87, 0.92, 0.955, 0.98, 0.995)]
        wood.append(tube([*stem, stem[-1] + Vector((0.0, 0.0, 0.10))], 0.036, 8))
    boards = [
        slab(-3.3, 3.3, y - 0.135, y + 0.135, 0.535, 0.56) for y in (-0.42, -0.14, 0.14, 0.42)
    ]
    for x in THWARTS:
        half = half_breadth(x / (LENGTH * 0.5)) - 0.05
        boards.append(slab(x - 0.13, x + 0.13, -half, half, 0.945, 0.98))
    if hung:
        # Its oars still lie along the thwarts.
        for y, z in ((-0.62, 1.01), (-0.70, 1.02), (0.64, 1.01), (0.72, 1.02)):
            wood.append(tube([Vector((-2.1, y, z)), Vector((2.0, y * 0.94, z))], 0.026, 8))
    for index, x in enumerate(() if hung else THWARTS[1:5]):
        side = 1.0 if index % 2 else -1.0
        rail = hull_point((x + (0.35 if oars else -0.42)) / (LENGTH * 0.5), 1.0, side)
        boards.append(
            slab(
                rail.x - 0.04,
                rail.x + 0.04,
                rail.y - 0.03,
                rail.y + 0.03,
                rail.z - 0.01,
                rail.z + 0.05,
            )
        )
        if not oars:
            continue
        # Each oar from inboard over the rail to its blade in the water.
        grip, blade = Vector((x + 0.1, side * 0.25, 1.36)), Vector((x + 0.95, side * 3.35, 0.44))
        way = (blade - grip).normalized()
        wood.append(tube([grip, grip.lerp(blade, 0.35), blade], 0.024, 8))
        flat = way.cross(Vector((0.0, 0.0, 1.0))).normalized()
        thick = way.cross(flat) * 0.011
        rows = [
            [
                blade + way * (d - 0.55) + flat * a * w + thick * b
                for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))
            ]
            for d, w in ((-0.05, 0.026), (0.12, 0.07), (0.55, 0.078), (0.62, 0.066))
        ]
        wood.append(loft(rows))
    line = []
    for k in range(217):
        hang = math.sin(math.pi * (k % 24) / 24)
        line.append((k, hang))
    ropes = [
        tube(
            [
                hull_point(-0.78 + 1.56 * k / 216, 0.835 - 0.17 * hang, side, 0.028 + 0.012 * hang)
                for k, hang in line
            ],
            0.0105,
            6,
        )
        for side in (-1.0, 1.0)
    ]
    irons = []
    for x in (-3.72, 3.72) if hung else ():
        hook, block, lines = fall(x)
        irons.append(hook)
        wood.append(block)
        ropes += lines
    for finished, pieces, sharp in (
        ("White", [planked(-1.0), planked(1.0), *lining], 40.0),
        ("Wood", wood, 40.0),
        ("Tread", boards, 40.0),
        ("Hemp", ropes, 55.0),
        ("Iron", irons, 40.0),
    ):
        if pieces:
            mesh(owner, finished, move(join(*pieces), matrix=down), sharp)
    return owner


def one_piece(data):
    """Only the largest of what holds together: no crumb hangs in the air beside it."""
    bm = bmesh.new()
    bm.from_mesh(data)
    left, pieces = set(bm.verts), []
    while left:
        piece, edge = set(), [left.pop()]
        while edge:
            vert = edge.pop()
            piece.add(vert)
            beside = {link.other_vert(vert) for link in vert.link_edges} & left
            left -= beside
            edge += beside
        pieces.append(piece)
    crumbs = [v for piece in pieces if piece is not max(pieces, key=len) for v in piece]
    bmesh.ops.delete(bm, geom=crumbs, context="VERTS")
    bm.to_mesh(data)
    bm.free()


def iced(name, at, solid, most, foot=None):
    """A part of ice, its skin of so many triangles; under `foot` it has none."""
    owner = part(name, at)
    points, faces = solid
    bm = bmesh.new()
    verts = [bm.verts.new(point) for point in points]
    for face in faces:
        bm.faces.new([verts[index] for index in face])
    if foot is not None:
        sunk = [face for face in bm.faces if max(v.co.z for v in face.verts) < foot]
        bmesh.ops.delete(bm, geom=sunk, context="FACES")
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    box_uv(bm)
    data = bpy.data.meshes.new(f"{name}.Ice")
    bm.to_mesh(data)
    bm.free()
    made = bpy.data.objects.new(f"{name}.Ice", data)
    made.data.materials.append(finish("Ice"))
    bpy.context.scene.collection.objects.link(made)
    made.parent = owner
    thinner = made.modifiers.new("thinner", "DECIMATE")
    thinner.ratio = min(1.0, most / len(data.polygons))
    bpy.context.view_layer.objects.active = made
    bpy.ops.object.modifier_apply(modifier="thinner")
    one_piece(data)
    # Its broken faces meet in edges; within one it is rounded.
    data.shade_smooth()
    data.set_sharp_from_angle(angle=math.radians(33.0))
    return owner


def hero_berg(at):
    return iced("hero_berg", at, film_berg.sculpt(), 150000, film_berg.FOOT)


def ice_shard(index):
    name = "ice_shard_" + "abcd"[index]
    return lambda at: iced(name, at, film_berg.shard(index), 1800)


clear()
stage()
places = (
    (bell_arm, (0.0, -1.12, 2.42)),
    (nest_bell, (0.0, -1.12, 2.42)),
    (bell_rope, (0.0, -1.12, 2.42)),
    (coal_shovel, (2.0, 0.0, 1.2)),
    (violin, (2.6, 0.0, 1.2)),
    (violin_bow, (3.0, 0.0, 1.2)),
    (cello, (3.4, 0.0, 0.0)),
    (lifeboat, (0.0, 8.0, 0.0)),
    (lambda at: lifeboat(at, "lowered_boat", hung=True), (0.0, 16.0, 0.0)),
    (lambda at: lifeboat(at, "rowed_boat", oars=False), (0.0, 24.0, 0.0)),
    (oar, (1.4, 0.0, 4.0)),
    (page("page_a", (0.16, -0.05, 0.10), 0.06), (1.4, 1.0, 1.0)),
    (page("page_b", (-0.06, 0.20, -0.16), 0.0), (1.8, 1.0, 1.0)),
    (page("page_c", (0.26, 0.10, 0.05), 0.10), (2.2, 1.0, 1.0)),
    (bowler, (2.6, 1.0, 1.0)),
    (clock_1140, (4.6, 0.0, 1.8)),
    (suitcase, (3.8, 0.0, 1.0)),
    (boat_lantern, (5.2, 0.0, 1.0)),
    (claret, (5.6, 0.0, 1.0)),
    (white_flower, (5.9, 0.0, 1.0)),
    (spent_flower, (5.9, 0.4, 1.0)),
    (torn_seam, (6.0, 0.0, 1.5)),
    (open_furnace, (8.5, 0.0, 1.5)),
    (furnace_embers, (8.5, 0.0, 3.5)),
    (coal_heap, (10.5, 0.0, 0.0)),
    (stokehold, (12.5, 0.0, 0.0)),
    (hero_berg, (0.0, 60.0, 0.0)),
    *((ice_shard(index), (2.0 * index, 90.0, 1.0)) for index in range(4)),
    (lambda at: film_tear.torn_end("torn_fore", at, 1.0, 41), (-60.0, 0.0, 0.0)),
    (lambda at: film_tear.torn_end("torn_aft", at, -1.0, 97), (-90.0, 0.0, 0.0)),
    (lambda at: film_tear.broken_board("broken_board", at, 1.9, 7), (7.0, 0.0, 1.0)),
    (lambda at: film_tear.broken_board("broken_board_short", at, 0.9, 11), (7.0, 0.0, 1.4)),
    (lambda at: film_tear.torn_leaf("torn_leaf", at, 23), (7.0, 0.0, 2.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("film")
