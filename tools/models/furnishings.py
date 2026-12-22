"""The Titanic's washrooms, linen rooms and bakery furnished, built in Blender: exec this file in the
live Blender (it reads kit.py beside it), or run it headless, and it writes
art/models/furnishings/furnishings.blend, which tools/export_assets.py exports as
assets/models/furnishings.glb.

    blender -b --factory-startup -P tools/models/furnishings.py

A floor piece stands on its pivot, centred over it, its back to its wall along +Y and its front
toward -Y, made to the box its blocker is (the client scales it to the box: furniture_fittings):

water_closet  - 0.5 x 0.7 x 1.0: a glazed pan on its foot, a mahogany seat, a cistern on the wall
bathtub       - 1.7 x 0.75 x 0.6: a roll-top bath on four feet, its taps at its head
wash_basin    - 0.6 x 0.5 x 1.0: a glazed basin on its pedestal, a tiled splashback, two taps
linen_shelves - 1.0 x 0.5 x 1.15: an open press of deal, its shelves stacked with folded linen
bake_oven     - 1.6 x 1.2 x 1.2: a baker's oven, its iron front, two doors and their handles
gym_rower     - 2.0 x 0.7 x 0.6: a rowing machine, its sliding seat between two sculls
gym_cycle     - 1.5 x 0.5 x 1.2: a cycle racing machine on its stand, a dial before the rider
gym_horse     - 1.2 x 0.6 x 1.15: an electric horse, a saddle on a ram over its motor's housing
wicker_chair  - 0.8 x 0.8 x 0.45 to its seat, its back to 0.9: a café's basket chair facing -Y, woven
                cane round a drum, a rolled rim to its back and arms, a green cushion
barber_chair  - 0.66 x 0.87 x 1.16: a barber's chair facing -Y, leather on an enamelled foot, its
                arms, its head rest, a nickel foot rest before it and its lever at its side

A wall piece has the wall's face as Y = 0 and stands out of it toward -Y:

wall_shelf    - 1.0 long, 0.25 out, 0.4 high: a shelf on two brackets, tins and jars on it
greatcoat     - 0.5 wide, 0.98 to 1.79 high, 0.11 out: a bridge coat hung on a brass hook, its skirt
                in folds, its sleeves at its sides, two rows of brass buttons (its pivot on the floor)
trellis       - 1.0 wide, 0.1 to 2.1 high, 0.05 out: a café's wall panel, to stand side by side: a
                lattice of green laths in its frame, ivy climbing it (its pivot on the floor)
brine_coil    - 1.0 wide, 0.5 high, 0.13 out: five brine pipes one over another on an iron bracket,
                hung high on a wall side by side, its pipes running on from one to the next (its
                pivot at its foot on the wall)
hung_carcass  - 0.36 wide, 0.22 deep, hanging 1.26 from its hook: a carcass of mutton in its muslin,
                its hind legs spread on a gambrel (its pivot at the top of its hook)
meat_rail     - 1.0 long, 0.2 down from the deckhead: an iron bar on two hangers for the hooks of
                hung meat (its pivot under the bar's middle)
switchboard   - 1.0 wide, 2.0 high, 0.2 out: a panel of her main switchboard, to stand side by side:
                marble in an iron frame stood off the wall, two meters, three double-pole knife
                switches, four fuses, a rheostat's wheel, bus bars behind its foot (its pivot on the floor)
"""

import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    arc,
    clear,
    cushion,
    cylinder,
    faced,
    fielded,
    hexagon,
    join,
    knob,
    lathe,
    leaf,
    loft,
    loop,
    mesh,
    moulded,
    move,
    nut_on,
    on_top,
    part,
    prism,
    ringed,
    rivet,
    rounded,
    side_prism,
    slab,
    spline,
    stage,
    strand,
    swept,
    triangles,
    tube,
)

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(REPO, "art", "models", "furnishings", "furnishings.blend")

# How far apart the parts stand in the file, to be seen side by side.
SPACING = 2.0


def tap(at, spun=0.0):
    """A pillar tap of nickel: its flange, its body, its spout out toward -Y, its capstan head."""
    x, y, z = at
    body = [
        (0.021, 0.0),
        (0.021, 0.004),
        (0.015, 0.008),
        (0.0115, 0.016),
        (0.0115, 0.034),
        (0.015, 0.04),
        (0.016, 0.052),
        (0.0125, 0.058),
        (0.009, 0.062),
        (0.009, 0.068),
        (0.013, 0.07),
        (0.0135, 0.082),
        (0.0, 0.085),
    ]
    spout = spline(
        [(0.0, -0.008, 0.046), (0.0, -0.03, 0.05), (0.0, -0.05, 0.047), (0.0, -0.06, 0.032)], 3
    )
    bits = [
        lathe(body, 18),
        swept(
            spout,
            [0.0105, 0.0098, 0.0092, 0.0088, 0.0086, 0.0084, 0.0083, 0.0084, 0.009, 0.0094],
            10,
        ),
    ]
    for spoke in range(4):
        angle = math.pi / 4 + math.pi / 2 * spoke
        way = (math.cos(angle), math.sin(angle))
        bits.append(tube([(0.0, 0.0, 0.0765), (0.022 * way[0], 0.022 * way[1], 0.0765)], 0.0038, 7))
        bits.append(
            move(
                lathe([(0.0, -0.006), (0.0052, -0.003), (0.0052, 0.003), (0.0, 0.006)], 8),
                (0.0245 * way[0], 0.0245 * way[1], 0.0765),
            )
        )
    return move(move(join(*bits), matrix=Matrix.Rotation(spun, 4, "Z")), (x, y, z))


def oval(middle, across, deep, z, sides=32, back=1.0):
    """An oval's line at a height, its back half drawn out or in by a share."""
    line = []
    for k in range(sides):
        a = 2 * math.pi * k / sides
        y = deep * math.sin(a)
        line.append((across * math.cos(a), middle + (y * back if y > 0.0 else y), z))
    return line


def water_closet(at):
    """A glazed pan on its moulded foot, a mahogany seat and lid raised against a panelled cistern, a
    flush pipe, a pull on its chain."""
    owner = part("water_closet", at)
    pan = []
    for z, across, deep, middle in (
        (0.0, 0.128, 0.17, -0.085),
        (0.018, 0.13, 0.172, -0.085),
        (0.03, 0.12, 0.162, -0.085),
        (0.05, 0.108, 0.15, -0.085),
        (0.12, 0.094, 0.13, -0.08),
        (0.18, 0.096, 0.13, -0.082),
        (0.25, 0.122, 0.165, -0.092),
        (0.32, 0.156, 0.21, -0.102),
        (0.355, 0.172, 0.232, -0.106),
        (0.366, 0.18, 0.241, -0.107),
        (0.38, 0.1805, 0.2415, -0.107),
        (0.385, 0.174, 0.235, -0.107),
        (0.383, 0.142, 0.198, -0.107),
        (0.36, 0.13, 0.185, -0.107),
        (0.28, 0.1, 0.14, -0.1),
        (0.21, 0.062, 0.085, -0.09),
        (0.205, 0.0, 0.0, -0.09),
    ):
        pan.append(oval(middle, max(across, 0.0005), max(deep, 0.0005), z))
    # The trap behind it, bent up from the pan's foot and down to the floor by the wall.
    trap = spline(
        [
            (0.0, 0.02, 0.2),
            (0.0, 0.09, 0.25),
            (0.0, 0.16, 0.24),
            (0.0, 0.2, 0.15),
            (0.0, 0.205, 0.05),
            (0.0, 0.205, 0.0),
        ],
        4,
    )
    horn = lathe([(0.062, 0.0), (0.062, 0.012), (0.055, 0.018), (0.052, 0.03)], 24)
    mesh(
        owner,
        "White",
        join(
            loft(pan),
            swept(trap, [0.05] * len(trap), 18),
            move(horn, (0.0, 0.205, 0.0)),
            move(cylinder(0.034, 0.05, 20, "Y", 0.004), (0.0, 0.088, 0.335)),
        ),
        45.0,
    )
    seat = []
    for wide, z in (
        (0.0, 0.392),
        (0.006, 0.387),
        (0.05, 0.387),
        (0.058, 0.393),
        (0.06, 0.402),
        (0.052, 0.409),
        (0.03, 0.412),
        (0.008, 0.409),
        (0.0, 0.402),
    ):
        seat.append(oval(-0.107, 0.124 + wide, 0.178 + wide * 1.05, z, 36))
    wood = [loft([*seat, seat[0]], first=False, last=False)]
    # Its lid raised, rounded at its head, a panel run in its face.
    lid = (
        [(-0.17, 0.0), (0.17, 0.0), (0.183, 0.1), (0.186, 0.22)]
        + [
            (0.186 * math.cos(math.radians(d)), 0.22 + 0.19 * math.sin(math.radians(d)))
            for d in range(12, 169, 12)
        ]
        + [(-0.186, 0.22), (-0.183, 0.1)]
    )
    lean = Matrix.Translation((0.0, 0.15, 0.424)) @ Matrix.Rotation(math.radians(-6.0), 4, "X")
    wood.append(move(prism(lid, 0.018, "-Y", 0.004, 2), matrix=lean))
    wood.append(slab(-0.19, 0.19, 0.115, 0.162, 0.388, 0.41, 0.005, 2))
    # The cistern: a panelled box under a moulded lid.
    wood.append(slab(-0.236, 0.236, 0.214, 0.35, 0.73, 0.972, 0.003))
    wood.append(
        moulded(
            -0.236,
            0.236,
            0.736,
            0.966,
            ringed(
                [(0.0, 0.0), (0.0, 0.007), (0.002, 0.009), (0.03, 0.009)],
                [(0.034, 0.006), (0.037, 0.0)],
            ),
            0.214,
        )
    )
    wood.append(fielded(-0.196, 0.196, 0.776, 0.926, 0.2135, out=0.9))
    wood.append(
        on_top(
            -0.25,
            0.25,
            0.2,
            0.35,
            ((0.012, 0.0), (0.007, 0.007), (0.0, 0.011), (0.0, 0.026), (0.003, 0.03)),
            0.97,
            filled=True,
        )
    )
    wood.append(
        on_top(
            -0.246,
            0.246,
            0.204,
            0.35,
            ((0.012, 0.0), (0.004, 0.004), (0.0, 0.009), (0.0, 0.015), (0.008, 0.02)),
            0.715,
            filled=True,
        )
    )
    wood.append(slab(-0.23, 0.23, 0.222, 0.35, 0.713, 0.74, 0.002))
    mesh(owner, "Wood", join(*wood), 40.0)
    pipe = spline(
        [
            (0.0, 0.282, 0.735),
            (0.0, 0.282, 0.6),
            (0.0, 0.28, 0.46),
            (0.0, 0.25, 0.372),
            (0.0, 0.18, 0.336),
            (0.0, 0.1, 0.335),
        ],
        4,
    )
    bright = [tube(pipe, 0.0165, 14)]
    for place, axis in (
        ((0.0, 0.282, 0.7), "Z"),
        ((0.0, 0.282, 0.52), "Z"),
        ((0.0, 0.142, 0.335), "Y"),
    ):
        bright.append(
            move(
                lathe(
                    [(0.0165, -0.011), (0.0225, -0.009), (0.0225, 0.009), (0.0165, 0.011)], 16, axis
                ),
                place,
            )
        )
    for x in (-0.09, 0.09):
        bright.append(move(cylinder(0.0085, 0.05, 12, "X", 0.002, -0.025), (x, 0.148, 0.414)))
        bright.append(slab(x - 0.012, x + 0.012, 0.12, 0.15, 0.408, 0.413, 0.0015))
    # The lever out of the cistern's side, its chain and its pull.
    bright.append(
        tube(spline([(0.19, 0.23, 0.945), (0.19, 0.196, 0.948), (0.19, 0.172, 0.94)], 3), 0.0055, 8)
    )
    for link in range(13):
        flat = link % 2 == 0
        ring_ = [
            (
                0.19 + (0.0042 * math.cos(a) if flat else 0.0),
                0.172 + (0.0 if flat else 0.0042 * math.cos(a)),
                0.93 - 0.0125 * link + 0.0082 * math.sin(a),
            )
            for a in (2 * math.pi * k / 10 for k in range(10))
        ]
        bright.append(tube(ring_, 0.0013, 5, closed=True))
    pull = [
        (0.0, 0.0),
        (0.004, 0.0),
        (0.0055, -0.006),
        (0.0045, -0.012),
        (0.0105, -0.03),
        (0.011, -0.044),
        (0.0065, -0.056),
        (0.0, -0.058),
    ]
    mesh(owner, "Bright", join(*bright), 42.0)
    mesh(owner, "Linen", move(lathe(pull, 14), (0.19, 0.172, 0.772)), 45.0)
    return owner


def bathtub(at):
    """A roll-top bath of enamelled iron on four claw feet, its taps on its rim at its head (+X), its
    plug on its chain, its waste in its floor."""
    owner = part("bathtub", at)
    half_x, half_y = 0.85, 0.375
    rows = []
    # Out from under its floor, up its side, over its rolled rim and down within.
    for inset, z, soft in (
        (0.33, 0.115, 0.1),
        (0.2, 0.118, 0.17),
        (0.125, 0.135, 0.2),
        (0.09, 0.175, 0.23),
        (0.07, 0.25, 0.26),
        (0.052, 0.36, 0.29),
        (0.04, 0.45, 0.31),
        (0.034, 0.478, 0.315),
        (0.02, 0.482, 0.33),
        (0.006, 0.489, 0.34),
        (0.0, 0.501, 0.345),
        (0.005, 0.512, 0.34),
        (0.018, 0.518, 0.33),
        (0.036, 0.514, 0.315),
        (0.05, 0.5, 0.3),
        (0.057, 0.47, 0.295),
        (0.066, 0.36, 0.285),
        (0.086, 0.24, 0.26),
        (0.12, 0.175, 0.23),
        (0.18, 0.146, 0.18),
        (0.3, 0.138, 0.07),
    ):
        # Its foot (-X) slopes to lie against, its head stands steeper.
        slope = 0.17 * max(0.0, (0.5 - z) / 0.36) ** 1.25 if inset > 0.035 else 0.0
        line = loop(
            -half_x + inset + slope,
            half_x - inset,
            -half_y + inset,
            half_y - inset,
            max(0.02, min(soft, half_y - inset - 0.002)),
            8,
        )
        rows.append([(x, y, z) for x, y in line])
    mesh(owner, "White", loft(rows), 50.0)
    feet = []
    for x in (-1, 1):
        for y in (-1, 1):
            # A claw on its ball, its knee let into the bath's side under a leaf.
            px, py = (0.6 if x > 0 else -0.52), 0.205
            out = Vector((x * 0.55, y * 0.85, 0.0)).normalized()
            spot = Vector((px, y * py, 0.0))
            leg = spline(
                [
                    spot - out * 0.03 + Vector((0.0, 0.0, 0.165)),
                    spot + out * 0.035 + Vector((0.0, 0.0, 0.14)),
                    spot + out * 0.055 + Vector((0.0, 0.0, 0.1)),
                    spot + out * 0.03 + Vector((0.0, 0.0, 0.062)),
                    spot + out * 0.042 + Vector((0.0, 0.0, 0.04)),
                ],
                3,
            )
            feet.append(
                swept(
                    leg,
                    [
                        0.036,
                        0.038,
                        0.037,
                        0.034,
                        0.03,
                        0.025,
                        0.021,
                        0.018,
                        0.0175,
                        0.019,
                        0.021,
                        0.022,
                        0.018,
                    ],
                    12,
                )
            )
            ball = [
                (0.0, 0.0),
                (0.017, 0.002),
                (0.0255, 0.012),
                (0.0275, 0.024),
                (0.0225, 0.037),
                (0.0, 0.045),
            ]
            middle = spot + out * 0.046
            feet.append(move(lathe(ball, 16), middle))
            for toe in (-0.9, 0.0, 0.9):
                way = Matrix.Rotation(toe, 3, "Z") @ out
                claw = [
                    middle + Vector((0.0, 0.0, 0.044)),
                    middle + way * 0.021 + Vector((0.0, 0.0, 0.04)),
                    middle + way * 0.0305 + Vector((0.0, 0.0, 0.024)),
                    middle + way * 0.027 + Vector((0.0, 0.0, 0.007)),
                ]
                feet.append(
                    swept(spline(claw, 2), [0.01, 0.0105, 0.01, 0.009, 0.0075, 0.0055, 0.0025], 7)
                )
            top = [
                spot + out * 0.055 + Vector((0.0, 0.0, 0.1)),
                spot + out * 0.062 + Vector((0.0, 0.0, 0.15)),
                spot + out * 0.08 + Vector((0.0, 0.0, 0.195)),
            ]
            feet.append(
                leaf(spline(top, 3), [0.012, 0.024, 0.032, 0.034, 0.028, 0.016, 0.003], out, 0.006)
            )
    mesh(owner, "Brass", join(*feet), 50.0)
    bright = [tap((half_x - 0.03, y * 0.09, 0.515), -math.pi / 2) for y in (-1, 1)]
    bright.append(
        move(
            lathe([(0.034, 0.0), (0.034, 0.003), (0.026, 0.004), (0.022, 0.001), (0.0, 0.0)], 24),
            (0.5, 0.0, 0.1385),
        )
    )
    # The overflow's rose at its head, the plug's chain from it over the floor.
    rose = lathe([(0.03, 0.0), (0.03, 0.003), (0.024, 0.0055), (0.0, 0.0065)], 24, "-X")
    bright.append(move(rose, (0.7885, 0.0, 0.41)))
    for k in range(6):
        a = 2 * math.pi * k / 6
        bright.append(
            move(
                cylinder(0.0032, 0.001, 8, "-X", 0.0, 0.0058),
                (0.7885, 0.0165 * math.cos(a), 0.41 + 0.0165 * math.sin(a)),
            )
        )
    chain = spline(
        [
            (0.778, 0.0, 0.385),
            (0.768, 0.012, 0.28),
            (0.735, 0.03, 0.19),
            (0.68, 0.05, 0.156),
            (0.63, 0.045, 0.1455),
        ],
        6,
    )
    bright.append(tube(chain, 0.0021, 5))
    bright.append(
        move(
            lathe([(0.02, 0.0), (0.023, 0.003), (0.023, 0.011), (0.017, 0.014), (0.0, 0.0145)], 18),
            (0.612, 0.042, 0.139),
        )
    )
    mesh(owner, "Bright", join(*bright), 42.0)
    return owner


def sided(line, corner=9, more=6):
    """A rounded square's line with points along its straight sides too, for a round one to join."""
    whole = []
    for index, point in enumerate(line):
        whole.append(point)
        if index % corner == corner - 1:
            after = line[(index + 1) % len(line)]
            for step in range(1, more + 1):
                t = step / (more + 1)
                whole.append(tuple(a + (b - a) * t for a, b in zip(point, after)))
    return whole


def wash_basin(at):
    """A glazed basin on its fluted pedestal, a shaped splashback, its two taps, its waste and its plug."""
    owner = part("wash_basin", at)
    rows, sides = [], 48
    for r, z, flute in (
        (0.13, 0.0, 0.0),
        (0.13, 0.028, 0.0),
        (0.122, 0.036, 0.0),
        (0.108, 0.044, 0.0),
        (0.102, 0.06, 0.0),
        (0.088, 0.085, 0.02),
        (0.074, 0.13, 0.06),
        (0.066, 0.3, 0.07),
        (0.064, 0.52, 0.07),
        (0.072, 0.62, 0.05),
        (0.092, 0.68, 0.02),
        (0.13, 0.725, 0.0),
        (0.16, 0.745, 0.0),
    ):
        rows.append(
            [
                (
                    r * (1.0 - flute * (0.5 + 0.5 * math.cos(12 * a))) * math.cos(a),
                    0.05 + 0.92 * r * (1.0 - flute * (0.5 + 0.5 * math.cos(12 * a))) * math.sin(a),
                    z,
                )
                for a in (2 * math.pi * k / sides for k in range(sides))
            ]
        )
    white = [loft(rows)]
    # The basin's body, its rolled edge, its slab dished to an oval bowl.
    outer = []
    for inset, z, soft in (
        (0.12, 0.72, 0.12),
        (0.055, 0.735, 0.11),
        (0.02, 0.765, 0.09),
        (0.008, 0.81, 0.075),
        (0.002, 0.838, 0.07),
        (0.0, 0.852, 0.07),
        (0.004, 0.863, 0.066),
        (0.012, 0.868, 0.06),
        (0.022, 0.866, 0.052),
        (0.03, 0.86, 0.045),
    ):
        line = sided(loop(-0.3 + inset, 0.3 - inset, -0.25 + inset, 0.25 - inset * 0.25, soft, 8))
        outer.append([(x, y, z) for x, y in line])
    for across, deep, z in (
        (0.243, 0.166, 0.86),
        (0.235, 0.159, 0.8602),
        (0.231, 0.156, 0.8625),
        (0.224, 0.15, 0.862),
        (0.215, 0.143, 0.855),
        (0.204, 0.134, 0.835),
        (0.182, 0.118, 0.79),
        (0.132, 0.086, 0.756),
        (0.05, 0.034, 0.7445),
        (0.0004, 0.0004, 0.744),
    ):
        ring_ = []
        for x, y, _ in outer[9]:
            a = math.atan2((y + 0.04) / 0.18, x / 0.27)
            ring_.append((across * math.cos(a), -0.04 + deep * math.sin(a), z))
        outer.append(ring_)
    white.append(loft(outer))
    back = [
        (-0.3, 0.85),
        (0.3, 0.85),
        (0.3, 0.945),
        (0.285, 0.958),
        (0.24, 0.962),
        (0.19, 0.968),
        (0.14, 0.988),
        (0.08, 0.998),
        (0.0, 1.0),
        (-0.08, 0.998),
        (-0.14, 0.988),
        (-0.19, 0.968),
        (-0.24, 0.962),
        (-0.285, 0.958),
        (-0.3, 0.945),
    ]
    white.append(move(prism(back, 0.026, "-Y", 0.007, 2), (0.0, 0.237, 0.0)))
    mesh(owner, "White", join(*white), 48.0)
    bright = [tap((x * 0.135, 0.175, 0.862)) for x in (-1, 1)]
    bright.append(
        move(
            lathe([(0.024, 0.0), (0.024, 0.0025), (0.018, 0.0035), (0.014, 0.001), (0.0, 0.0)], 20),
            (0.0, -0.04, 0.7445),
        )
    )
    chain = spline(
        [
            (0.0, 0.186, 0.872),
            (0.0, 0.15, 0.864),
            (0.008, 0.108, 0.852),
            (0.012, 0.088, 0.8),
            (0.03, 0.05, 0.764),
        ],
        5,
    )
    bright.append(tube(chain, 0.0018, 5))
    bright.append(
        move(
            lathe(
                [(0.0095, 0.0), (0.0095, 0.0035), (0.004, 0.006), (0.004, 0.012), (0.0, 0.0125)], 12
            ),
            (0.0, 0.186, 0.861),
        )
    )
    bright.append(
        move(
            lathe([(0.013, 0.0), (0.016, 0.003), (0.016, 0.009), (0.0, 0.012)], 14),
            (0.036, 0.04, 0.7565),
        )
    )
    mesh(owner, "Bright", join(*bright), 42.0)
    return owner


def folded(x0, x1, y0, y1, z, thick):
    """A sheet folded in two: its fold round to -Y, its edges together behind."""
    half, outline = thick / 2, []
    for k in range(7):
        a = math.radians(-90.0 - 30.0 * k)
        outline.append((y0 + half + half * math.cos(a), z + half + half * math.sin(a)))
    outline += [
        (y1, z + thick - 0.002),
        (y1 - 0.004, z + half + 0.0012),
        (y0 + half * 1.6, z + half),
        (y1 - 0.002, z + half - 0.0012),
        (y1, z + 0.002),
    ]
    return side_prism(outline, x1 - x0, (x0 + x1) / 2, 0.0)


def linen_shelves(at):
    """An open press of scrubbed deal on its plinth, a moulded top, folded linen stacked on its shelves."""
    owner = part("linen_shelves", at)
    half_x, half_y, top = 0.5, 0.25, 1.15
    deal = []
    for side in (-1, 1):
        x = side * (half_x - 0.022)
        for k in range(3):
            y0 = -half_y + 0.012 + k * 0.1575
            deal.append(
                slab(x - 0.011, x + 0.011, y0 + 0.0008, y0 + 0.1567, 0.0, top - 0.03, 0.002)
            )
        deal.append(
            slab(
                *sorted((side * (half_x - 0.036), side * half_x)),
                -half_y,
                -half_y + 0.016,
                0.0,
                top - 0.032,
                0.003,
            )
        )
    for k in range(6):
        x0 = -0.468 + k * 0.156
        deal.append(slab(x0 + 0.0008, x0 + 0.1552, half_y - 0.014, half_y, 0.02, top - 0.03, 0.002))
    for z in (0.06, 0.4, 0.75):
        board = [
            (-half_y + 0.012, z + 0.003),
            (-half_y + 0.009, z + 0.008),
            (-half_y + 0.009, z + 0.02),
            (-half_y + 0.013, z + 0.025),
            (half_y - 0.014, z + 0.025),
            (half_y - 0.014, z),
        ]
        deal.append(side_prism([*board, (-half_y + 0.015, z)], 0.934, 0.0, 0.0))
        for side in (-1, 1):
            # The ledger each shelf's end lies on.
            deal.append(
                slab(
                    *sorted((side * 0.445, side * 0.467)),
                    -half_y + 0.03,
                    half_y - 0.02,
                    z - 0.024,
                    z,
                    0.002,
                )
            )
    deal.append(slab(-0.466, 0.466, -half_y + 0.004, -half_y + 0.02, 0.0, 0.062, 0.003))
    deal.append(slab(-0.466, 0.466, -half_y + 0.02, half_y - 0.013, top - 0.034, top - 0.01, 0.0))
    crown = (
        (0.018, -0.032),
        (0.013, -0.024),
        (0.005, -0.019),
        (0.0, -0.014),
        (0.0, -0.004),
        (0.004, 0.0),
    )
    deal.append(on_top(-half_x, half_x, -half_y, half_y, crown, top, filled=True))
    mesh(owner, "Tread", join(*deal), 40.0)
    chance, stacks = random.Random(5), []
    for index, z in enumerate((0.085, 0.425, 0.775)):
        for column in range(3):
            x = -0.303 + column * 0.303
            high = (0.16, 0.22, 0.12, 0.2, 0.25, 0.18, 0.14, 0.2, 0.23)[index * 3 + column]
            thick = (0.04, 0.028, 0.034)[(index + column) % 3]
            for fold in range(int(high / thick)):
                off, wide = 0.006 * (chance.random() - 0.5), 0.128 + 0.004 * chance.random()
                front = -0.212 + 0.012 * chance.random()
                stacks.append(
                    folded(
                        x - wide + off,
                        x + wide + off,
                        front,
                        0.17,
                        z + fold * thick,
                        thick - 0.0012,
                    )
                )
    mesh(owner, "Linen", join(*stacks), 45.0)
    return owner


def bake_oven(at):
    """A baker's oven of iron plate riveted to its angles, its front of glazed brick: two doors on strap
    hinges, their brass rails, a dial between them, two ash doors with their registers under."""
    owner = part("bake_oven", at)
    half_x, half_y, top = 0.8, 0.6, 1.2
    front = -half_y
    iron = [slab(-half_x + 0.004, half_x - 0.004, front + 0.05, half_y, 0.09, top - 0.04, 0.0)]
    iron.append(slab(-half_x + 0.03, half_x - 0.03, front + 0.07, half_y - 0.03, 0.0, 0.1, 0.004))
    crown = (
        (0.012, -0.066),
        (0.012, -0.05),
        (0.004, -0.044),
        (0.0, -0.036),
        (0.0, -0.008),
        (0.006, 0.0),
    )
    iron.append(on_top(-half_x, half_x, -half_y, half_y, crown, top, filled=True))
    for side in (-1, 1):
        for y in (front + 0.05, 0.0, half_y - 0.03):
            # The angles its side plates are riveted to.
            iron.append(
                slab(
                    *sorted((side * (half_x - 0.005), side * half_x)),
                    y,
                    y + 0.03,
                    0.1,
                    top - 0.066,
                    0.001,
                )
            )
            for k in range(11):
                iron.append(
                    move(
                        rivet((0.0, 0.0, 0.0), 0.0075, "X" if side > 0 else "-X"),
                        (side * (half_x - 0.0043), y + 0.015, 0.15 + 0.094 * k),
                    )
                )
    # The front's frame, a cast surround to each door with its bead.
    for x0, x1, z0, z1 in (
        (-half_x, half_x, 0.09, 0.13),
        (-half_x, half_x, 1.095, 1.136),
        (-half_x, -half_x + 0.03, 0.13, 1.095),
        (half_x - 0.03, half_x, 0.13, 1.095),
    ):
        iron.append(slab(x0, x1, front + 0.002, front + 0.06, z0, z1, 0.003))
    white = []
    for row in range(17):
        # Glazed brick laid in stretching bond, cut round nothing: the doors stand over it.
        z = 0.1325 + 0.0567 * row
        x = -0.768 - (0.0535 if row % 2 else 0.0)
        while x < 0.768:
            x0, x1 = max(x + 0.0015, -0.768), min(x + 0.1055, 0.768)
            hidden = any(
                a < x0 and x1 < b and c < z and z + 0.0567 < d
                for a, b, c, d in (
                    (-0.7, -0.06, 0.45, 0.95),
                    (0.06, 0.7, 0.45, 0.95),
                    (-0.6, -0.12, 0.16, 0.34),
                    (0.12, 0.6, 0.16, 0.34),
                )
            )
            if x1 - x0 > 0.012 and not hidden:
                white.append(
                    slab(x0, x1, front + 0.012, front + 0.05, z + 0.0012, z + 0.0552, 0.0022)
                )
            x += 0.107
    iron.append(slab(-0.77, 0.77, front + 0.0165, front + 0.052, 0.13, 1.096, 0.0))
    brass = []
    surround = ringed(
        [(0.0, 0.0), (0.0, 0.012), (0.004, 0.016), (0.02, 0.017), (0.024, 0.013)],
        [(0.03, 0.012), (0.034, 0.0)],
    )
    for x in (-0.38, 0.38):
        out = 1.0 if x > 0 else -1.0
        iron.append(moulded(x - 0.32, x + 0.32, 0.45, 0.95, surround, front + 0.014))
        iron.append(slab(x - 0.288, x + 0.288, front - 0.012, front + 0.014, 0.482, 0.918, 0.004))
        iron.append(
            moulded(
                x - 0.24,
                x + 0.24,
                0.53,
                0.87,
                ringed([(0.0, 0.0), (0.003, 0.004), (0.01, 0.005)], [(0.016, 0.003), (0.018, 0.0)]),
                front - 0.012,
            )
        )
        for z in (0.57, 0.83):
            # A strap hinge across the door, drawn to a point, its knuckle at its outer edge.
            strap = [
                (x + out * 0.29, z - 0.018),
                (x + out * 0.29, z + 0.018),
                (x + out * 0.05, z + 0.0125),
                (x - out * 0.12, z + 0.009),
                (x - out * 0.16, z),
                (x - out * 0.12, z - 0.009),
                (x + out * 0.05, z - 0.0125),
            ]
            iron.append(move(prism(strap, 0.007, "-Y", 0.0015, 1), (0.0, front - 0.0155, 0.0)))
            iron.append(
                move(
                    cylinder(0.0125, 0.06, 14, "Z", 0.002, -0.03), (x + out * 0.3, front - 0.012, z)
                )
            )
            for step in range(4):
                iron.append(rivet((x + out * (0.25 - 0.1 * step), front - 0.019, z), 0.0075))
        # The rail to draw it by, on two turned brackets; the latch at its inner edge.
        for end in (-0.21, 0.21):
            post = [
                (0.018, 0.0),
                (0.018, 0.004),
                (0.0085, 0.009),
                (0.0075, 0.028),
                (0.0125, 0.033),
                (0.0145, 0.044),
                (0.0125, 0.055),
                (0.0, 0.058),
            ]
            brass.append(move(lathe(post, 16, "-Y"), (x + end, front - 0.012, 0.7)))
        brass.append(move(cylinder(0.0105, 0.48, 16, "X", 0.003, -0.24), (x, front - 0.056, 0.7)))
        latch = spline(
            [
                (x - out * 0.262, front - 0.024, 0.665),
                (x - out * 0.262, front - 0.032, 0.735),
                (x - out * 0.262, front - 0.027, 0.79),
            ],
            3,
        )
        brass.append(swept(latch, [0.008, 0.0085, 0.009, 0.0085, 0.0075, 0.009, 0.0105], 10))
        brass.append(
            move(
                lathe([(0.016, 0.0), (0.016, 0.008), (0.011, 0.014), (0.0, 0.0155)], 16, "-Y"),
                (x - out * 0.262, front - 0.012, 0.665),
            )
        )
        # An ash door under it: its register's slots, its knob.
        ash = x * 0.95
        iron.append(moulded(ash - 0.24, ash + 0.24, 0.16, 0.34, surround, front + 0.014))
        iron.append(slab(ash - 0.21, ash + 0.21, front - 0.006, front + 0.014, 0.19, 0.31, 0.003))
        iron.append(
            move(
                lathe([(0.046, 0.0), (0.046, 0.004), (0.042, 0.007), (0.0, 0.008)], 28, "-Y"),
                (ash, front - 0.006, 0.25),
            )
        )
        for k in range(8):
            way = Matrix.Translation((ash, front - 0.0135, 0.25)) @ Matrix.Rotation(
                2 * math.pi * k / 8, 4, "Y"
            )
            brass.append(
                move(
                    prism(
                        [(-0.0035, 0.014), (0.0035, 0.014), (0.0075, 0.036), (-0.0075, 0.036)],
                        0.002,
                        "-Y",
                    ),
                    matrix=way,
                )
            )
        brass.append(move(knob(0.0125), (ash - out * 0.165, front - 0.006, 0.25)))
    # The dial of its heat over the pillar between, its damper's quadrant above.
    dial = [
        (0.047, 0.0),
        (0.047, 0.014),
        (0.043, 0.02),
        (0.037, 0.02),
        (0.036, 0.015),
        (0.036, 0.0),
    ]
    brass.append(move(lathe(dial, 32, "-Y"), (0.0, front + 0.012, 0.8)))
    white.append(
        move(lathe([(0.0365, 0.0145), (0.0, 0.0155)], 28, "-Y"), (0.0, front + 0.012, 0.8))
    )
    for k in range(9):
        way = Matrix.Translation((0.0, front - 0.0032, 0.8)) @ Matrix.Rotation(
            math.radians(-120 + 30 * k), 4, "Y"
        )
        iron.append(move(slab(-0.0009, 0.0009, -0.0008, 0.0002, 0.026, 0.033, 0.0), matrix=way))
    iron.append(
        move(
            prism(
                [(-0.002, -0.008), (0.002, -0.008), (0.0008, 0.027), (-0.0008, 0.027)], 0.0012, "-Y"
            ),
            matrix=Matrix.Translation((0.0, front - 0.0045, 0.8))
            @ Matrix.Rotation(math.radians(48), 4, "Y"),
        )
    )
    brass.append(slab(-0.15, 0.15, front - 0.004, front + 0.014, 1.008, 1.062, 0.003))
    for z, wide in ((1.045, 0.09), (1.026, 0.115)):
        iron.append(slab(-wide, wide, front - 0.0048, front - 0.0035, z - 0.0045, z + 0.0045, 0.0))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Brass", join(*brass), 42.0)
    return owner


def turned(bm, angle, axis, about=(0.0, 0.0, 0.0)):
    """A form turned by an angle about an axis through a point."""
    bmesh.ops.rotate(bm, cent=about, matrix=Matrix.Rotation(angle, 3, axis), verts=bm.verts)
    return bm


def wheel(radius, tyre, spokes, hub=0.03):
    """A wheel about Y: its rim, its hub and its spokes."""
    rim = lathe(
        [
            (radius - tyre, -tyre * 0.3),
            (radius - tyre * 0.55, -tyre / 2),
            (radius - tyre * 0.2, -tyre * 0.4),
            (radius, 0.0),
            (radius - tyre * 0.2, tyre * 0.4),
            (radius - tyre * 0.55, tyre / 2),
            (radius - tyre, tyre * 0.3),
            (radius - tyre, -tyre * 0.3),
        ],
        56,
        "Y",
    )
    core = move(cylinder(hub, 0.08, 12, "Y", 0.004), (0.0, -0.04, 0.0))
    bars = []
    for index in range(spokes):
        angle = 2 * math.pi * index / spokes
        out = (math.cos(angle) * (radius - tyre / 2), 0.0, math.sin(angle) * (radius - tyre / 2))
        bars.append(tube([(0.0, 0.0, 0.0), out], 0.0022, 5))
    return rim, join(core, *bars)


def gym_rower(at):
    """A rowing machine: two ash rails on cast feet, a seat on its wheels, a stretcher with its straps,
    two sculls on their riggers, each against a ram."""
    owner = part("gym_rower", at)
    ash = []
    for y in (-0.13, 0.13):
        rail = [
            (y - 0.03, 0.143),
            (y - 0.027, 0.14),
            (y + 0.027, 0.14),
            (y + 0.03, 0.143),
            (y + 0.03, 0.197),
            (y + 0.027, 0.2),
            (y + 0.012, 0.2),
            (y + 0.01, 0.196),
            (y - 0.01, 0.196),
            (y - 0.012, 0.2),
            (y - 0.027, 0.2),
            (y - 0.03, 0.197),
        ]
        ash.append(side_prism(rail, 2.0, 0.0, 0.002))
    ash += [slab(x - 0.03, x + 0.03, -0.1, 0.1, 0.15, 0.19, 0.003) for x in (-0.72, 0.1, 0.78)]
    board = prism(rounded(-0.2, 0.0, 0.2, 0.36, 0.035, 5), 0.026, "-Y", 0.005, 2)
    lean = (
        Matrix.Translation((0.52, 0.0, 0.198))
        @ Matrix.Rotation(math.radians(26), 4, "Y")
        @ Matrix.Rotation(-math.pi / 2, 4, "Z")
    )
    ash.append(move(board, matrix=lean))
    ash += [
        move(slab(y - 0.05, y + 0.05, -0.045, -0.01, 0.045, 0.062, 0.005), matrix=lean)
        for y in (-0.095, 0.095)
    ]
    ash.append(slab(-0.5, -0.14, -0.165, 0.165, 0.243, 0.262, 0.005, 2))
    for y in (-1, 1):
        out, back = Vector((0.13, y * 0.329, 0.468)), Vector((-0.3, y * 0.12, 0.582))
        line = [out.lerp(back, t) for t in (0.0, 0.1, 0.62, 0.66, 0.7, 0.85, 0.98, 1.0)]
        ash.append(swept(line, [0.017, 0.0185, 0.016, 0.0145, 0.0165, 0.0175, 0.0165, 0.011], 14))
    mesh(owner, "Tread", join(*ash), 40.0)
    iron = []
    for x in (-0.9, 0.9):
        # A cast foot: arched between its two pads, a web up to each rail.
        arch = [
            (-0.35, 0.0),
            (-0.21, 0.0),
            (-0.185, 0.03),
            (-0.1, 0.066),
            (0.0, 0.075),
            (0.1, 0.066),
            (0.185, 0.03),
            (0.21, 0.0),
            (0.35, 0.0),
            (0.35, 0.028),
            (0.3, 0.052),
            (0.215, 0.09),
            (0.18, 0.14),
            (-0.18, 0.14),
            (-0.215, 0.09),
            (-0.3, 0.052),
            (-0.35, 0.028),
        ]
        iron.append(side_prism(arch, 0.05, x, 0.006))
        iron += [
            slab(x - 0.035, x + 0.035, y - 0.045, y + 0.045, 0.13, 0.1405, 0.003)
            for y in (-0.13, 0.13)
        ]
        iron += [nut_on((x, y * 0.29, 0.056), 0.022, 0.008) for y in (-1, 1)]
    for y in (-1, 1):
        rig = spline(
            [
                (0.13, y * 0.158, 0.17),
                (0.13, y * 0.24, 0.2),
                (0.13, y * 0.325, 0.29),
                (0.13, y * 0.329, 0.4),
                (0.13, y * 0.329, 0.49),
            ],
            4,
        )
        iron.append(swept(rig, [0.012] * len(rig), 12))
        iron.append(
            swept(
                spline(
                    [(0.42, y * 0.158, 0.17), (0.3, y * 0.24, 0.215), (0.13, y * 0.325, 0.29)], 4
                ),
                [0.009] * 9,
                10,
            )
        )
        for x in (0.13, 0.42):
            iron.append(
                slab(x - 0.028, x + 0.028, *sorted((y * 0.158, y * 0.168)), 0.145, 0.195, 0.003)
            )
        # The thole its scull turns on.
        iron.append(
            move(
                lathe(
                    [
                        (0.0, 0.0),
                        (0.021, 0.0),
                        (0.021, 0.006),
                        (0.0135, 0.01),
                        (0.0135, 0.03),
                        (0.0, 0.032),
                    ],
                    16,
                ),
                (0.13, y * 0.329, 0.478),
            )
        )
        iron.append(slab(0.752, 0.8, y * 0.13 - 0.026, y * 0.13 + 0.026, 0.198, 0.212, 0.003))
        iron += [
            slab(
                0.758,
                0.794,
                y * 0.13 + side * 0.019 - 0.004,
                y * 0.13 + side * 0.019 + 0.004,
                0.21,
                0.246,
                0.003,
            )
            for side in (-1, 1)
        ]
    for x in (-0.45, -0.19):
        iron += [
            slab(
                x - 0.02,
                x + 0.02,
                y * 0.13 + side * 0.0145 - 0.0025,
                y * 0.13 + side * 0.0145 + 0.0025,
                0.206,
                0.244,
                0.001,
            )
            for y in (-1, 1)
            for side in (-1, 1)
        ]
    mesh(owner, "Iron", join(*iron), 42.0)
    bright = []
    for y in (-1, 1):
        foot, head, pin = (
            Vector((0.776, y * 0.13, 0.23)),
            Vector((0.46, y * 0.25, 0.355)),
            Vector((0.155, y * 0.325, 0.452)),
        )
        way = (head - foot).normalized()
        barrel = [
            foot,
            foot + way * 0.012,
            foot + way * 0.016,
            foot + way * 0.03,
            foot + way * 0.034,
            head - way * 0.02,
            head - way * 0.016,
            head - way * 0.001,
            head,
        ]
        bright.append(
            swept(barrel, [0.013, 0.0235, 0.0265, 0.0265, 0.022, 0.022, 0.0265, 0.0265, 0.012], 18)
        )
        bright.append(swept([head, pin], [0.008, 0.008], 12))
        bright.append(
            move(lathe([(0.0, -0.014), (0.012, -0.012), (0.012, 0.012), (0.0, 0.014)], 12), pin)
        )
        for x in (-0.45, -0.19):
            groove = [
                (0.0, -0.011),
                (0.019, -0.011),
                (0.0205, -0.009),
                (0.0175, -0.004),
                (0.0175, 0.004),
                (0.0205, 0.009),
                (0.019, 0.011),
                (0.0, 0.011),
            ]
            bright.append(move(lathe(groove, 20, "Y"), (x, y * 0.13, 0.2165)))
        bright.append(slab(-0.97, 0.45, y * 0.13 - 0.004, y * 0.13 + 0.004, 0.1955, 0.1985, 0.001))
    mesh(owner, "Bright", join(*bright), 42.0)
    hide = [cushion(-0.485, -0.155, -0.155, 0.155, 0.261, 0.316, -0.006, 0.022, 0.05, 0.0045)]
    for y in (-0.095, 0.095):
        bow = [
            (y - 0.062, -0.012, 0.17),
            (y - 0.058, -0.05, 0.17),
            (y - 0.03, -0.078, 0.17),
            (y + 0.03, -0.078, 0.17),
            (y + 0.058, -0.05, 0.17),
            (y + 0.062, -0.012, 0.17),
        ]
        hide.append(move(swept(spline(bow, 3), [0.019] * 16, 10, 0.18), matrix=lean))
    mesh(owner, "Leather", join(*hide), 42.0)
    return owner


def gym_cycle(at):
    """A cycle racing machine: a road frame on an iron stand, its wheel free to spin, a dial before the rider."""
    owner = part("gym_cycle", at)
    crank, hub, head, saddle = (
        (0.0, 0.0, 0.42),
        (-0.42, 0.0, 0.42),
        (0.42, 0.0, 0.9),
        (-0.14, 0.0, 0.9),
    )
    rim, spokes = wheel(0.33, 0.03, 28)
    move(rim, hub)
    move(spokes, hub)
    frame = [
        tube([crank, saddle, (-0.16, 0.0, 0.98)], 0.016, 10),
        tube([saddle, head], 0.016, 10),
        tube([head, crank], 0.018, 10),
        swept(
            [
                (0.4395, 0.0, 0.835),
                (0.4405, 0.0, 0.845),
                (0.441, 0.0, 0.85),
                (0.4585, 0.0, 1.005),
                (0.459, 0.0, 1.01),
                (0.46, 0.0, 1.02),
            ],
            [0.0225, 0.0235, 0.019, 0.019, 0.0235, 0.0225],
            18,
        ),
        slab(0.43, 0.462, -0.048, 0.048, 0.848, 0.872, 0.007, 2),
        move(cylinder(0.024, 0.08, 18, "Y", 0.003, -0.04), crank),
    ]
    for y in (-0.05, 0.05):
        frame.append(tube([crank, (hub[0], y, hub[2])], 0.01, 8))
        frame.append(tube([saddle, (hub[0], y, hub[2])], 0.009, 8))
        blade = spline(
            [
                (0.446, y * 0.7, 0.862),
                (0.47, y, 0.8),
                (0.52, y, 0.5),
                (0.545, y, 0.2),
                (0.57, y, 0.05),
            ],
            4,
        )
        frame.append(swept(blade, [0.0125 - 0.0003 * k for k in range(len(blade))], 12))
    grip = [
        (0.6, -0.2, 0.915),
        (0.625, -0.2, 0.955),
        (0.61, -0.2, 1.015),
        (0.545, -0.19, 1.05),
        (0.5, -0.1, 1.06),
    ]
    grip = spline([*grip, *[(x, -y, z) for x, y, z in reversed(grip)]], 4)
    bars = swept(grip, [0.011] * len(grip), 12)
    stem = tube([(0.46, 0.0, 1.02), (0.5, 0.0, 1.06)], 0.013, 8)
    # Its chain wheel pierced between five arms, its cog, and the chain over both.
    ring = move(
        lathe(
            [
                (0.084, -0.002),
                (0.098, -0.002),
                (0.101, 0.0),
                (0.098, 0.002),
                (0.084, 0.002),
                (0.084, -0.002),
            ],
            40,
            "Y",
        ),
        (0.0, -0.06, 0.42),
    )
    ring = join(ring, move(cylinder(0.03, 0.007, 20, "Y", 0.0, -0.0035), (0.0, -0.06, 0.42)))
    for arm in range(5):
        a = 2 * math.pi * arm / 5
        ring = join(
            ring,
            tube(
                [
                    (0.02 * math.cos(a), -0.06, 0.42 + 0.02 * math.sin(a)),
                    (0.087 * math.cos(a), -0.06, 0.42 + 0.087 * math.sin(a)),
                ],
                0.0045,
                6,
            ),
        )
    ring = join(ring, move(cylinder(0.036, 0.004, 24, "Y", 0.0, -0.002), (hub[0], -0.06, hub[2])))
    drive = [
        (0.101 * math.cos(math.radians(d)), -0.06, 0.42 + 0.101 * math.sin(math.radians(d)))
        for d in range(-81, 82, 18)
    ]
    drive += [
        (
            hub[0] + 0.037 * math.cos(math.radians(d)),
            -0.06,
            hub[2] + 0.037 * math.sin(math.radians(d)),
        )
        for d in range(99, 262, 27)
    ]
    ring = join(ring, tube(drive, 0.0042, 5, closed=True))
    cranks = [
        tube([(0.0, -0.07, 0.42), (0.12, -0.07, 0.31), (0.12, -0.11, 0.31)], 0.009, 6),
        tube([(0.0, 0.07, 0.42), (-0.12, 0.07, 0.53), (-0.12, 0.11, 0.53)], 0.009, 6),
        tube([(0.0, -0.075, 0.42), (0.0, 0.075, 0.42)], 0.014, 8),
    ]
    mesh(owner, "Bright", join(rim, spokes, bars, stem, ring, *cranks), 40.0)
    mesh(owner, "Signal", join(*frame), 40.0)
    stand = [slab(-0.75, 0.75, y - 0.03, y + 0.03, 0.0, 0.05, 0.008) for y in (-0.22, 0.22)] + [
        slab(x - 0.03, x + 0.03, -0.25, 0.25, 0.0, 0.06, 0.008) for x in (-0.66, 0.0, 0.66)
    ]
    props = [
        tube([(hub[0], y * 0.07, hub[2]), (hub[0] - 0.14, y * 0.22, 0.05)], 0.012, 8)
        for y in (-1, 1)
    ] + [
        tube([(hub[0], y * 0.07, hub[2]), (hub[0] + 0.14, y * 0.22, 0.05)], 0.012, 8)
        for y in (-1, 1)
    ]
    post = tube([(0.66, 0.0, 0.05), (0.66, 0.0, 1.02)], 0.014, 8)
    pedals = [
        slab(0.07, 0.17, -0.19, -0.11, 0.3, 0.32, 0.004),
        slab(-0.17, -0.07, 0.11, 0.19, 0.52, 0.54, 0.004),
    ]
    mesh(owner, "Iron", join(*stand, *props, post, *pedals), 40.0)
    # Its saddle, broad behind and drawn out to a nose, on two coils.
    rows = []
    for x, half, top_, low in (
        (-0.3, 0.05, 1.018, 0.995),
        (-0.294, 0.072, 1.03, 0.985),
        (-0.27, 0.084, 1.034, 0.978),
        (-0.22, 0.082, 1.03, 0.976),
        (-0.17, 0.056, 1.026, 0.98),
        (-0.12, 0.032, 1.025, 0.984),
        (-0.07, 0.024, 1.026, 0.986),
        (-0.045, 0.019, 1.022, 0.988),
        (-0.038, 0.008, 1.012, 0.997),
    ):
        rows.append(
            [
                (
                    x,
                    half * math.copysign(abs(math.cos(a)) ** 0.7, math.cos(a)),
                    (top_ + low) / 2
                    + (top_ - low) / 2 * math.copysign(abs(math.sin(a)) ** 0.8, math.sin(a)),
                )
                for a in (2 * math.pi * k / 20 for k in range(20))
            ]
        )
    seat = loft(rows)
    grips = [tube([(0.6, y * 0.2, 0.92), (0.615, y * 0.2, 0.98)], 0.015, 8) for y in (-1, 1)]
    mesh(owner, "Leather", join(seat, *grips), 40.0)
    # The dial faces the rider (-X): a white face in a brass rim, its two hands.
    face = move(cylinder(0.13, 0.012, 48, "X"), (0.648, 0.0, 1.06))
    mesh(owner, "White", face, 40.0)
    bezel = move(
        lathe(
            [
                (0.125, 0.0),
                (0.14, 0.0),
                (0.142, 0.012),
                (0.14, 0.03),
                (0.137, 0.036),
                (0.13, 0.034),
                (0.125, 0.026),
                (0.125, 0.0),
            ],
            48,
            "X",
        ),
        (0.64, 0.0, 1.06),
    )
    mesh(owner, "Brass", bezel, 40.0)
    hands = [
        tube([(0.645, 0.0, 1.06), (0.645, 0.07, 1.13)], 0.004, 5),
        tube([(0.645, 0.0, 1.06), (0.645, -0.09, 1.09)], 0.004, 5),
    ]
    mesh(owner, "Letters", join(*hands), 40.0)
    return owner


def gym_horse(at):
    """An electric horse: a saddle on a ram over an iron housing, its motor beside, stirrups and a rein bar."""
    owner = part("gym_horse", at)
    foot = slab(-0.6, 0.6, -0.28, 0.28, 0.0, 0.07, 0.015)
    housing = slab(-0.26, 0.3, -0.2, 0.2, 0.07, 0.5, 0.02)
    cap = slab(-0.29, 0.33, -0.23, 0.23, 0.48, 0.53, 0.012)
    ribbed = [(0.0, -0.13), (0.07, -0.13), (0.078, -0.126), (0.118, -0.118), (0.128, -0.108)]
    for rib in range(9):
        x = -0.094 + rib * 0.0225
        ribbed += [(0.128, x - 0.0055), (0.14, x - 0.0035), (0.14, x + 0.0035), (0.128, x + 0.0055)]
    ribbed += [(0.128, 0.108), (0.118, 0.118), (0.078, 0.126), (0.07, 0.13), (0.0, 0.13)]
    iron = [move(lathe(ribbed, 36, "X"), (-0.43, 0.0, 0.23))]
    iron.append(slab(-0.52, -0.34, -0.12, 0.12, 0.07, 0.125, 0.006))
    iron.append(slab(-0.475, -0.385, -0.05, 0.05, 0.35, 0.4, 0.006))
    iron += [nut_on((x, y, 0.07), 0.03, 0.01) for x in (-0.53, 0.53) for y in (-0.23, 0.23)]
    # The belt from its pulley into the housing, and the switch on the housing's side.
    iron.append(move(cylinder(0.05, 0.03, 24, "X", 0.004), (-0.3, 0.0, 0.23)))
    iron += [
        slab(-0.29, -0.255, -0.09, 0.09, 0.12, 0.34, 0.006),
        slab(-0.03, 0.07, -0.218, -0.198, 0.28, 0.4, 0.004),
    ]
    for x0, x1 in ((-0.2, 0.24),):
        iron.append(
            moulded(
                x0,
                x1,
                0.12,
                0.45,
                ringed(
                    [(0.0, 0.0), (0.002, 0.004), (0.012, 0.005)], [(0.018, 0.002), (0.019, 0.0)]
                ),
                -0.2,
            )
        )
    mesh(owner, "Plate", slab(-0.59, 0.59, -0.27, 0.27, 0.068, 0.0725, 0.0), 40.0)
    mesh(
        owner,
        "Brass",
        join(
            slab(-0.015, 0.055, -0.2215, -0.216, 0.3, 0.38, 0.0015),
            move(knob(0.011), (0.02, -0.221, 0.34)),
        ),
        40.0,
    )
    mesh(owner, "Iron", join(foot, housing, cap, *iron), 40.0)
    ram = cylinder(0.05, 0.36, 28, base=0.5)
    collar = cylinder(0.075, 0.05, 28, bevel=0.008, base=0.52)
    rein = tube([(0.33, 0.0, 0.5), (0.5, 0.0, 0.8), (0.5, 0.0, 1.131)], 0.016, 10)
    cross = tube([(0.5, -0.17, 1.131), (0.5, 0.17, 1.131)], 0.014, 10)
    irons = []
    for y in (-1, 1):
        irons.append(
            tube(
                [
                    (-0.07, y * 0.27, 0.36),
                    (-0.06, y * 0.27, 0.48),
                    (0.0, y * 0.27, 0.52),
                    (0.06, y * 0.27, 0.48),
                    (0.07, y * 0.27, 0.36),
                ],
                0.008,
                6,
            )
        )
        irons.append(slab(-0.075, 0.075, y * 0.27 - 0.03, y * 0.27 + 0.03, 0.345, 0.36, 0.003))
    mesh(owner, "Bright", join(ram, collar, rein, cross, *irons), 40.0)
    # The saddle's tree from cantle to pommel: at each place its half breadth, its top, its foot.
    tree = []
    for x, half, head, low in (
        (-0.36, 0.035, 1.0, 0.95),
        (-0.35, 0.1, 1.018, 0.93),
        (-0.32, 0.135, 1.02, 0.91),
        (-0.27, 0.152, 0.99, 0.885),
        (-0.18, 0.156, 0.955, 0.865),
        (-0.06, 0.142, 0.938, 0.85),
        (0.06, 0.118, 0.938, 0.85),
        (0.16, 0.096, 0.955, 0.86),
        (0.23, 0.076, 0.985, 0.87),
        (0.275, 0.055, 1.04, 0.885),
        (0.305, 0.036, 1.07, 0.91),
        (0.325, 0.014, 1.06, 0.95),
    ):
        line = []
        for k in range(20):
            a = 2 * math.pi * k / 20
            z = (head + low) / 2 + (head - low) / 2 * math.copysign(
                abs(math.sin(a)) ** 0.75, math.sin(a)
            )
            line.append((x, half * math.copysign(abs(math.cos(a)) ** 0.8, math.cos(a)), z))
        tree.append(line)
    seat = loft(tree)
    flaps = [
        slab(-0.16, 0.14, y * 0.165 - 0.012, y * 0.165 + 0.012, 0.62, 0.9, 0.01) for y in (-1, 1)
    ]
    leathers = [
        slab(-0.02, 0.02, y * 0.27 - 0.004, y * 0.27 + 0.004, 0.5, 0.86, 0.002) for y in (-1, 1)
    ]
    mesh(owner, "Leather", join(seat, *flaps, *leathers), 40.0)
    grips = [tube([(0.5, y * 0.17, 1.131), (0.5, y * 0.09, 1.131)], 0.019, 10) for y in (-1, 1)]
    mesh(owner, "Wood", join(*grips), 40.0)
    return owner


def barber_chair(at):
    """A barber's chair facing -Y: a leather seat, back and head rest on an enamelled foot, its arms,
    a nickel foot rest out before it, the lever that raises it at its side."""
    owner = part("barber_chair", at)
    mid = 0.04
    lean = -0.2
    foot = lathe(
        [
            (0.0, 0.0),
            (0.27, 0.0),
            (0.27, 0.025),
            (0.2, 0.06),
            (0.11, 0.1),
            (0.085, 0.16),
            (0.085, 0.3),
            (0.11, 0.34),
            (0.0, 0.34),
        ],
        48,
    )
    move(foot, (0.0, mid, 0.0))
    pan = slab(-0.255, 0.255, mid - 0.25, mid + 0.25, 0.44, 0.5, 0.015)
    frame = slab(-0.255, 0.255, 0.035, 0.07, -0.03, 0.5, 0.012)
    move(turned(frame, lean, "X"), (0.0, mid + 0.22, 0.56))
    mesh(owner, "White", join(foot, pan, frame), 40.0)

    ram = move(cylinder(0.05, 0.14, 28, base=0.32), (0.0, mid, 0.0))
    collar = move(cylinder(0.07, 0.03, 28, bevel=0.006, base=0.41), (0.0, mid, 0.0))
    bars = []
    for x in (-1, 1):
        bars.append(
            tube(
                spline(
                    [
                        (x * 0.16, mid - 0.24, 0.46),
                        (x * 0.16, mid - 0.34, 0.36),
                        (x * 0.16, mid - 0.4, 0.2),
                    ],
                    4,
                ),
                0.012,
                12,
            )
        )
        bars.append(
            tube(
                spline(
                    [
                        (x * 0.29, mid - 0.1, 0.47),
                        (x * 0.29, mid - 0.2, 0.6),
                        (x * 0.29, mid - 0.17, 0.765),
                    ],
                    4,
                ),
                0.0145,
                12,
            )
        )
        bars.append(tube([(x * 0.29, mid + 0.17, 0.47), (x * 0.29, mid + 0.21, 0.765)], 0.0145, 12))
    rest = slab(-0.2, 0.2, mid - 0.47, mid - 0.37, 0.17, 0.2, 0.006)
    lip = slab(-0.2, 0.2, mid - 0.47, mid - 0.455, 0.2, 0.225, 0.004)
    lever = tube([(0.24, mid + 0.1, 0.45), (0.31, mid + 0.1, 0.52), (0.31, mid, 0.69)], 0.011, 8)
    post = tube([(0.0, mid + 0.335, 1.0), (0.0, mid + 0.35, 1.09)], 0.012, 8)
    mesh(owner, "Bright", join(ram, collar, *bars, rest, lip, lever, post), 40.0)

    seat = cushion(-0.24, 0.24, mid - 0.265, mid + 0.2, 0.495, 0.602, 0.014, 0.034, 0.05, 0.005)
    # The back stuffed in three rolls and buttoned between them.
    back = [slab(-0.225, 0.225, -0.02, 0.04, 0.0, 0.5, 0.02, 3)]
    for roll in range(3):
        pad = cushion(
            -0.225,
            0.225,
            0.004 + roll * 0.165,
            0.161 + roll * 0.165,
            0.0,
            0.058,
            0.012,
            0.024,
            0.035,
            0.0,
        )
        back.append(
            move(
                pad,
                matrix=Matrix.Translation((0.0, 0.002, 0.0)) @ Matrix.Rotation(math.pi / 2, 4, "X"),
            )
        )
    for x in (-0.14, 0.0, 0.14):
        for z in (0.165, 0.33):
            back.append(
                move(lathe([(0.011, 0.0), (0.009, 0.0045), (0.0, 0.006)], 12, "-Y"), (x, -0.032, z))
            )
    back = move(turned(join(*back), lean, "X"), (0.0, mid + 0.22, 0.56))
    head = move(
        cushion(-0.1, 0.1, 1.06, 1.16, 0.0, 0.075, 0.01, 0.03, 0.035, 0.0035),
        matrix=Matrix.Translation((0.0, mid + 0.385, 0.0)) @ Matrix.Rotation(math.pi / 2, 4, "X"),
    )
    mesh(owner, "Leather", join(seat, back, head), 40.0)

    arms = [
        slab(x * 0.29 - 0.04, x * 0.29 + 0.04, mid - 0.22, mid + 0.25, 0.76, 0.8, 0.015, 3)
        for x in (-1, 1)
    ]
    knob = move(
        lathe([(0.0, 0.0), (0.016, 0.006), (0.02, 0.022), (0.012, 0.04), (0.0, 0.044)], 12),
        (0.31, mid, 0.68),
    )
    mesh(owner, "Wood", join(*arms, knob), 40.0)
    return owner


def wall_shelf(at):
    """A deal shelf on two scrolled iron brackets: canisters, stoneware jars and a scoop on it."""
    owner = part("wall_shelf", at)
    edge = [
        (0.0, 0.2),
        (-0.24, 0.2),
        (-0.247, 0.204),
        (-0.25, 0.2115),
        (-0.247, 0.219),
        (-0.241, 0.225),
        (0.0, 0.225),
    ]
    deal = [side_prism(edge, 1.0, 0.0, 0.002), slab(-0.5, 0.5, -0.014, 0.0, 0.226, 0.262, 0.004)]
    mesh(owner, "Tread", join(*deal), 40.0)
    iron, brass, white, linen = [], [], [], []
    for x in (-0.38, 0.38):
        iron += [
            slab(x - 0.012, x + 0.012, -0.005, 0.0, 0.0, 0.2, 0.0015),
            slab(x - 0.012, x + 0.012, -0.215, 0.0, 0.1935, 0.2, 0.0015),
        ]
        brace = spline(
            [
                (x, -0.006, 0.02),
                (x, -0.05, 0.034),
                (x, -0.105, 0.085),
                (x, -0.15, 0.15),
                (x, -0.195, 0.192),
            ],
            4,
        )
        iron.append(swept(brace, [0.0058] * len(brace), 8))
        curl = [
            (
                x,
                -0.046 - 0.034 * (1 - k / 13) * math.cos(math.radians(38 * k)),
                0.115 + 0.034 * (1 - k / 13) * math.sin(math.radians(38 * k)),
            )
            for k in range(12)
        ]
        iron.append(swept(curl, [0.005 - 0.0002 * k for k in range(12)], 7))
        for z in (0.045, 0.16):
            iron.append(rivet((x, -0.005, z), 0.006))
    for x, r, h in ((-0.4, 0.05, 0.14), (-0.275, 0.05, 0.14), (-0.13, 0.045, 0.1)):
        # A japanned canister: its rolled seams, its lid and its knob, its paper label.
        tin = [
            (r - 0.003, 0.0),
            (r, 0.002),
            (r, 0.006),
            (r - 0.0025, 0.009),
            (r - 0.0025, h - 0.034),
            (r, h - 0.031),
            (r + 0.001, h - 0.028),
            (r + 0.001, h - 0.014),
            (r - 0.002, h - 0.009),
            (r * 0.6, h - 0.005),
            (0.0, h - 0.004),
        ]
        iron.append(move(lathe([(0.0, 0.0), *tin], 20), (x, -0.12, 0.225)))
        brass.append(
            move(
                lathe(
                    [
                        (0.0035, 0.0),
                        (0.003, 0.004),
                        (0.007, 0.0095),
                        (0.0055, 0.0145),
                        (0.0, 0.016),
                    ],
                    12,
                ),
                (x, -0.12, 0.2195 + h),
            )
        )
        label = [
            (x + (r + 0.0004) * math.cos(a), -0.12 + (r + 0.0004) * math.sin(a))
            for a in (math.radians(-118 + 8 * k) for k in range(8))
        ]
        rows = [[(a, b, z) for a, b in label] for z in (0.225 + h * 0.24, 0.225 + h * 0.56)]
        linen.append(
            faced(
                loft(rows, first=False, last=False, closed=False),
                lambda face, x=x: face.calc_center_median() - Vector((x, -0.12, 0.3)),
            )
        )
    for x, h, r in ((0.02, 0.175, 0.042), (0.12, 0.175, 0.042), (0.395, 0.14, 0.05)):
        # A stoneware jar, glazed, corked under its tied cloth or its lid.
        jar = [
            (0.0, 0.0),
            (r - 0.004, 0.0),
            (r, 0.004),
            (r, h * 0.7),
            (r - 0.003, h * 0.78),
            (r - 0.012, h * 0.85),
            (r - 0.013, h * 0.89),
            (r - 0.008, h * 0.91),
            (r - 0.008, h * 0.95),
            (r - 0.012, h * 0.98),
            (0.0, h),
        ]
        white.append(move(lathe(jar, 20), (x, -0.115, 0.225)))
    for z, share in ((0.225 + 0.175 * 0.87, 0.031), (0.225 + 0.175 * 0.88, 0.031)):
        linen.append(
            move(
                lathe(
                    [(share - 0.001, -0.0015), (share + 0.0012, 0.0), (share - 0.001, 0.0015)], 20
                ),
                (0.12, -0.115, z),
            )
        )
    copper = [
        (0.0, 0.0),
        (0.05, 0.0),
        (0.054, 0.004),
        (0.0545, 0.105),
        (0.057, 0.109),
        (0.057, 0.113),
        (0.052, 0.114),
        (0.051, 0.108),
        (0.05, 0.008),
        (0.0, 0.006),
    ]
    brass.append(move(lathe(copper, 22), (0.26, -0.125, 0.225)))
    grip = spline(
        [
            (0.26, -0.178, 0.318),
            (0.26, -0.2, 0.315),
            (0.26, -0.207, 0.29),
            (0.26, -0.193, 0.265),
            (0.26, -0.178, 0.26),
        ],
        3,
    )
    brass.append(swept(grip, [0.0045] * len(grip), 8))
    scoop = Matrix.Translation((0.262, -0.118, 0.322)) @ Matrix.Rotation(math.radians(16), 4, "Y")
    iron.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.0075, 0.0),
                    (0.0075, 0.05),
                    (0.01, 0.062),
                    (0.0065, 0.07),
                    (0.0, 0.0725),
                ],
                10,
            ),
            matrix=scoop,
        )
    )
    mesh(owner, "Iron", join(*iron), 42.0)
    mesh(owner, "White", join(*white), 45.0)
    mesh(owner, "Brass", join(*brass), 42.0)
    mesh(owner, "Linen", join(*linen), 45.0)
    return owner


# The greatcoat's cloth: columns across its front, rows from its hem to its collar.
COAT_COLUMNS = 32
COAT_ROWS = 20
COAT_WALL = 0.012


def coat_front(u, v):
    """A point of the coat's front: u from -1 (its left edge) to 1, v from 0 (its hem) to 1."""
    top = 1.752 - 0.085 * abs(u) ** 1.6
    hem = 0.985 + 0.012 * math.sin(7.3 * u + 0.6) + 0.01 * u * u
    half = 0.2 + 0.04 * (1.0 - v) ** 1.5
    swell = (0.045 + 0.02 * math.sin(math.pi * v)) * max(0.0, 1.0 - u * u) ** 0.6
    folds = 0.014 * (1.0 - v) ** 1.3 * math.sin(4.5 * math.pi * u + 1.3 * math.sin(2.1 * u))
    # Its left front lies over its right, as a man's coat buttons.
    lap = 0.006 * min(1.0, max(0.0, (u - 0.06) / 0.04))
    out = max(COAT_WALL, COAT_WALL + swell + folds + lap)
    return (half * u, -out, hem + (top - hem) * v)


def coat_at(x, z):
    """The coat's front under a place on it, for what is sewn there."""
    u, v = x / 0.21, 0.5
    for _ in range(12):
        px, _, pz = coat_front(u, v)
        u -= (px - x) / 0.21
        v -= (pz - z) / 0.77
    return coat_front(u, v)


def cloth(point, columns, rows, back):
    """A sheet of cloth as one closed piece: point(a, b) over 0 to 1, its edges turned in to back."""
    bm = bmesh.new()
    grid = [
        [bm.verts.new(point(column / columns, row / rows)) for column in range(columns + 1)]
        for row in range(rows + 1)
    ]
    for row in range(rows):
        for column in range(columns):
            bm.faces.new(
                (
                    grid[row][column],
                    grid[row][column + 1],
                    grid[row + 1][column + 1],
                    grid[row + 1][column],
                )
            )
    middle = sum((vert.co.x for vert in bm.verts), 0.0) / len(bm.verts)
    edge = [e for e in bm.edges if e.is_boundary]
    turned = bmesh.ops.extrude_edge_only(bm, edges=edge)["geom"]
    for vert in (item for item in turned if isinstance(item, bmesh.types.BMVert)):
        vert.co.x = middle + (vert.co.x - middle) * 0.96
        vert.co.y = back(vert.co)
    rim = [item for item in turned if isinstance(item, bmesh.types.BMEdge) and item.is_boundary]
    bmesh.ops.holes_fill(bm, edges=rim, sides=0)
    return bm


def coat_body():
    """Its front, turned back at its edges to a flat back on the wall."""
    return cloth(
        lambda a, b: coat_front(-1.0 + 2.0 * a, b), COAT_COLUMNS, COAT_ROWS, lambda at: -0.003
    )


def coat_flap(x, z, wide=0.12, high=0.045):
    """A pocket's flap lying on the cloth under it."""

    def point(a, b):
        px, py, pz = coat_at(x + (a - 0.5) * wide, z - b * high)
        return (px, py - 0.005 + 0.002 * b, pz)

    return cloth(point, 8, 3, lambda at: at.y + 0.004)


def coat_sleeve_at(side, t):
    """A sleeve's middle, how far across and how deep it is, t from its shoulder to its cuff."""
    cap = math.sqrt(min(1.0, t / 0.1))
    elbow = math.exp(-(((t - 0.52) / 0.09) ** 2))
    cuff = 0.004 if t > 0.86 else 0.0
    across = (0.05 - 0.011 * t + 0.003 * math.sin(23.0 * t) + 0.004 * elbow) * cap + cuff
    deep = (0.033 - 0.006 * t + 0.003 * math.sin(19.0 * t + 1.0) - 0.004 * elbow) * cap + cuff
    x = side * (0.178 + 0.03 * cap + 0.035 * t - 0.022 * t * t)
    y = -(0.045 + 0.016 * math.sin(math.pi * t) + 0.004 * elbow)
    z = 1.668 - 0.012 * cap - 0.585 * t
    return x, y, z, across, deep


def coat_sleeve(side):
    """A sleeve hung at the coat's side: rounded to its shoulder, creased at its elbow, cuffed."""
    rings, sides = 16, 10
    bm = bmesh.new()
    made = []
    for ring_ in range(rings):
        x, y, z, across, deep = coat_sleeve_at(side, ring_ / (rings - 1))
        made.append(
            [
                bm.verts.new(
                    (
                        x + across * math.cos(2 * math.pi * k / sides),
                        min(-0.004, y + deep * math.sin(2 * math.pi * k / sides)),
                        z,
                    )
                )
                for k in range(sides)
            ]
        )
    for lower, upper in zip(made, made[1:]):
        for k in range(sides):
            after = (k + 1) % sides
            bm.faces.new((lower[k], lower[after], upper[after], upper[k]))
    bm.faces.new(made[0])
    bm.faces.new(list(reversed(made[-1])))
    return bm


def greatcoat(at):
    """A bridge coat hung on a brass hook: its skirt in folds, its sleeves at its sides."""
    owner = part("greatcoat", at)
    brass = [
        tube([(0.0, -0.002, 1.765), (0.0, -0.04, 1.765), (0.0, -0.055, 1.785)], 0.006, 8),
        slab(-0.015, 0.015, -0.006, 0.0, 1.745, 1.79, 0.002, 1),
    ]
    for x in (-0.05, 0.05):
        for z in (1.54, 1.43, 1.32, 1.21):
            _, y, _ = coat_at(x, z)
            brass.append(move(cylinder(0.012, 0.007, 12, "-Y", 0.003), (x, y + 0.001, z)))
    for side in (-1, 1):
        for t in (0.9, 0.94, 0.98):
            x, y, z, across, deep = coat_sleeve_at(side, t)
            brass.append(
                move(
                    cylinder(0.006, 0.005, 8, "-Y", 0.002),
                    (x + side * 0.55 * across, y - 0.82 * deep, z),
                )
            )
    mesh(owner, "Brass", join(*brass), 35.0)
    serge = [coat_body(), coat_sleeve(-1), coat_sleeve(1)]
    serge += [coat_flap(side * 0.125, 1.2) for side in (-1, 1)]
    # Its lapels turned back on its chest, and its collar laid over them round the hook.
    for side in (-1, 1):
        lapel = prism(
            [
                (side * 0.012, 1.6),
                (side * 0.078, 1.665),
                (side * 0.102, 1.702),
                (side * 0.086, 1.727),
                (side * 0.03, 1.742),
            ]
            if side > 0
            else [
                (side * 0.03, 1.742),
                (side * 0.086, 1.727),
                (side * 0.102, 1.702),
                (side * 0.078, 1.665),
                (side * 0.012, 1.6),
            ],
            0.007,
            "-Y",
            0.003,
            1,
        )
        serge.append(move(lapel, (0.0, -0.078 - (0.006 if side > 0 else 0.0), 0.0)))
    collar = prism(
        [
            (-0.104, 1.7),
            (-0.062, 1.713),
            (0.0, 1.732),
            (0.062, 1.713),
            (0.104, 1.7),
            (0.094, 1.732),
            (0.07, 1.759),
            (0.036, 1.775),
            (0.0, 1.78),
            (-0.036, 1.775),
            (-0.07, 1.759),
            (-0.094, 1.732),
        ],
        0.008,
        "-Y",
        0.003,
        1,
    )
    serge.append(move(collar, (0.0, -0.09, 0.0)))
    mesh(owner, "Serge", join(*serge), 40.0)
    return owner


def woven(point, along, canes, wrap=False):
    """A sheet of basketwork: point(a, b) gives its middle and its outward way over 0 to 1, its canes
    one over another, each before a stake and behind the next, its two faces and its edges closed."""
    sheets = []
    for hand in (1.0, -1.0):
        rows = []
        for row in range(2 * canes + 1):
            line = []
            for column in range(along + (0 if wrap else 1)):
                place, out = point(column / along, row / (2 * canes))
                over = hand if (column // 2 + row // 2) % 2 else -hand
                proud = 0.0085 + 0.0032 * over if row % 2 else 0.0035
                line.append(Vector(place) + Vector(out) * hand * proud)
            rows.append(line)
        sheets.append(rows)
    outer, inner = sheets
    return loft([*outer, *reversed(inner), outer[0]], first=False, last=False, closed=wrap)


def wicker_chair(at):
    """A basket chair of woven cane: a drum to its seat, a back curving round into its arms, plaited
    hoops at its foot and its seat, a rolled rim, a buttoned cushion."""
    owner = part("wicker_chair", at)

    def drum(a, b):
        turn_ = 2 * math.pi * a
        r = 0.336 + 0.05 * b**0.8 - 0.012 * math.sin(math.pi * b)
        return (r * math.cos(turn_), r * math.sin(turn_), 0.012 + 0.388 * b), (
            math.cos(turn_),
            math.sin(turn_),
            0.0,
        )

    def around(a):
        turn_ = math.radians(-38.0 + 256.0 * a)
        behind = 0.5 + 0.5 * math.sin(turn_)
        return turn_, 0.625 + 0.275 * behind**1.5, 1.0 + 0.055 * behind

    def wall(a, b):
        turn_, head, lean = around(a)
        r = 0.372 + (0.386 * lean - 0.372) * b + 0.008 * math.sin(math.pi * b)
        return (r * math.cos(turn_), r * math.sin(turn_), 0.385 + (head - 0.385) * b), (
            math.cos(turn_),
            math.sin(turn_),
            0.0,
        )

    cane = [woven(drum, 56, 10, wrap=True), woven(wall, 56, 12)]
    cane.append(lathe([(0.0, 0.385), (0.36, 0.385), (0.36, 0.4), (0.0, 0.4)], 32))
    rim = [
        Vector((0.386 * lean * math.cos(t), 0.386 * lean * math.sin(t), head))
        for t, head, lean in (around(k / 40) for k in range(41))
    ]
    ends = [(rim[0], -1.0), (rim[-1], 1.0)]
    cane.append(strand(rim, 0.0215, 9.0, 6))
    for end, _ in ends:
        # The arm's end, the rim brought down to the seat before it.
        cane.append(
            strand(
                [end, end + Vector((0.0, -0.002, -0.09)), Vector((end.x * 0.985, end.y, 0.392))],
                0.0195,
                9.0,
                6,
            )
        )
        cane.append(
            move(
                lathe(
                    [(0.0, -0.022), (0.016, -0.016), (0.0235, 0.0), (0.016, 0.016), (0.0, 0.022)],
                    12,
                ),
                end,
            )
        )
    mesh(owner, "Canvas", join(*cane[:2]), 60.0)
    hoops = []
    for z, r in ((0.02, 0.345), (0.2, 0.37), (0.39, 0.3925)):
        for lift in (-0.0065, 0.0065):
            ring_ = [
                (r * math.cos(a), r * math.sin(a), z + lift)
                for a in (2 * math.pi * k / 48 for k in range(48))
            ]
            hoops.append(tube(ring_, 0.0075, 6, closed=True))
    mesh(owner, "Hemp", join(*cane[2:], *hoops), 60.0)
    pad = [
        (0.0, 0.4),
        (0.31, 0.4),
        (0.335, 0.409),
        (0.345, 0.424),
        (0.341, 0.441),
        (0.32, 0.456),
        (0.25, 0.466),
        (0.15, 0.4685),
        (0.06, 0.464),
        (0.018, 0.456),
        (0.0, 0.455),
    ]
    baize = [
        lathe(pad, 40),
        move(lathe([(0.0125, 0.0), (0.0105, 0.004), (0.0, 0.0055)], 12), (0.0, 0.0, 0.4555)),
    ]
    piping = [
        (0.343 * math.cos(a), 0.343 * math.sin(a), 0.428)
        for a in (2 * math.pi * k / 48 for k in range(48))
    ]
    baize.append(tube(piping, 0.0042, 6, closed=True))
    mesh(owner, "Baize", join(*baize), 55.0)
    return owner


# The trellis's lattice: its laths' pitch across, and the box they are cut to.
LATH_PITCH = 0.24
LATTICE = (-0.48, 0.48, 0.12, 2.08)


def lath(low, high, rising):
    """A lath from x = low to high, climbing at 45 degrees or falling, through (low, its z there)."""
    (xa, za), (xb, zb) = low, high
    length = math.hypot(xb - xa, zb - za)
    # Halved where they cross, one way a hair behind the other.
    out = -0.009 if rising else -0.0078
    made = slab(-length / 2, length / 2, out, -0.002, -0.0125, 0.0125)
    turned = -math.pi / 4 if rising else math.pi / 4
    bmesh.ops.rotate(
        made, cent=(0.0, 0.0, 0.0), matrix=Matrix.Rotation(turned, 3, "Y"), verts=made.verts
    )
    return move(made, ((xa + xb) / 2, 0.0, (za + zb) / 2))


def lattice():
    """Laths crossing at right angles, cut to the box: a whole number of them across a panel."""
    x0, x1, z0, z1 = LATTICE
    laths = []
    steps = int((x1 - x0 + z1 - z0) / LATH_PITCH) + 2
    for step in range(-steps, steps + 1):
        cut = (step + 0.5) * LATH_PITCH
        # Rising: z = x - cut. Falling: z = cut - x.
        low, high = max(x0, z0 + cut), min(x1, z1 + cut)
        if high - low > 0.03:
            laths.append(lath((low, low - cut), (high, high - cut), True))
        low, high = max(x0, cut - z1), min(x1, cut - z0)
        if high - low > 0.03:
            laths.append(lath((low, cut - low), (high, cut - high), False))
    return laths


def ivy_leaf(at, size, turned, tipped):
    """An ivy leaf lying nearly flat on the lattice, five-lobed and folded along its veins: its stalk at
    `at`, its tip `turned` round from up."""
    edge = [
        (0.0, 0.02),
        (0.2, -0.06),
        (0.42, 0.06),
        (0.36, 0.3),
        (0.52, 0.5),
        (0.27, 0.58),
        (0.17, 0.76),
        (0.0, 1.0),
        (-0.17, 0.76),
        (-0.27, 0.58),
        (-0.52, 0.5),
        (-0.36, 0.3),
        (-0.42, 0.06),
        (-0.2, -0.06),
    ]
    veins = (2, 4, 7, 10, 12)
    made = bmesh.new()
    front, back = [], []
    for index, (a, b) in enumerate(edge):
        lift = 0.09 if index in veins else -0.02
        front.append(made.verts.new((a * size, -0.003 - lift * size, b * size)))
        back.append(made.verts.new((a * size, -0.0014 - lift * size, b * size)))
    heart = made.verts.new((0.0, -0.0036 - 0.03 * size, 0.27 * size))
    under = made.verts.new((0.0, -0.001 - 0.03 * size, 0.27 * size))
    for k in range(len(edge)):
        after = (k + 1) % len(edge)
        made.faces.new((front[k], front[after], heart))
        made.faces.new((back[after], back[k], under))
        made.faces.new((front[after], front[k], back[k], back[after]))
    bmesh.ops.recalc_face_normals(made, faces=made.faces)
    place = (
        Matrix.Translation(at) @ Matrix.Rotation(turned, 4, "Y") @ Matrix.Rotation(tipped, 4, "X")
    )
    return move(made, matrix=place)


def trellis(at):
    """A café's wall panel: green laths crossed in a beaded frame, two stems of ivy climbing it in leaf."""
    owner = part("trellis", at)
    rim = ringed(
        [
            (0.0, 0.0),
            (0.0, 0.011),
            (0.003, 0.014),
            (0.012, 0.0145),
            (0.016, 0.0175),
            (0.021, 0.0175),
        ],
        [(0.026, 0.0125), (0.03, 0.011), (0.03, 0.0)],
    )
    mesh(owner, "Celadon", join(moulded(-0.5, 0.5, 0.1, 2.1, rim), *lattice()), 40.0)
    # The same leaves every time: a seed of its own.
    chance = random.Random(11)
    stems, leaves = [], []
    for climb, (foot, sway, phase, high, count) in enumerate(
        ((0.0, 0.24, 0.5, 1.9, 44), (-0.26, 0.13, 2.4, 1.15, 24))
    ):
        line = []
        for step in range(17):
            along = step / 16.0
            x = foot + sway * math.sin(2.3 * math.pi * along * high / 1.9 + phase) - 0.06 * along
            line.append((x, -0.0165 - 0.007 * math.sin(9.0 * along + climb), 0.1 + high * along))
        line = spline(line, 2)
        stems.append(swept(line, [0.0078 - 0.0052 * k / len(line) for k in range(len(line))], 7))
        for index in range(count):
            along = (index + chance.random() * 0.6) / count
            spot = line[min(int(along * (len(line) - 1)), len(line) - 1)]
            side = 1.0 if index % 2 else -1.0
            reach = 0.022 + 0.085 * chance.random()
            place = Vector(
                (
                    spot[0] + side * reach,
                    -0.024 - 0.016 * chance.random(),
                    spot[2] + 0.07 * (chance.random() - 0.2),
                )
            )
            place.x, place.z = max(-0.42, min(0.42, place.x)), max(0.19, place.z)
            stems.append(
                tube(
                    [spot, (Vector(spot) + place) / 2 + Vector((0.0, -0.006, 0.012)), place],
                    0.002,
                    4,
                )
            )
            size = (0.068 + 0.04 * chance.random()) * (1.0 - 0.35 * along)
            leaves.append(
                ivy_leaf(
                    place, size, side * (0.5 + 1.5 * chance.random()), 0.3 * (chance.random() - 0.6)
                )
            )
    mesh(owner, "Tread", join(*stems), 45.0)
    mesh(owner, "Baize", join(*leaves), 18.0)
    return owner


def brine_coil(at):
    """Five brine pipes one over another, furred with frost, on an iron bracket and its saddles, a bolted
    flange in every other one."""
    owner = part("brine_coil", at)
    pipes = []
    channel = [(0.0, 0.0), (-0.05, 0.0), (-0.05, 0.5), (0.0, 0.5)]
    iron = [side_prism(channel, 0.012, x, 0.0015) for x in (-0.022, 0.022)]
    iron += [
        slab(-0.028, 0.028, -0.052, -0.044, 0.0, 0.5, 0.0015),
        slab(-0.034, 0.034, -0.13, -0.044, 0.0, 0.012, 0.003),
    ]
    iron.append(
        side_prism(
            [(-0.05, 0.03), (-0.056, 0.055), (-0.115, 0.012), (-0.05, 0.012)], 0.01, 0.0, 0.0015
        )
    )
    for row in range(5):
        z = 0.08 + 0.09 * row
        rows = []
        for step in range(17):
            # Rime grown thick and thin along it, true at its ends, where the next runs on.
            x, share = -0.5 + step / 16.0, min(1.0, min(step, 16 - step) / 2.0)
            r = 0.0235 + share * (
                0.0012 * math.sin(31.0 * x + row * 2.0) + 0.0011 * math.sin(67.0 * x + row)
            )
            rows.append(
                [
                    (
                        x,
                        -0.085 + r * math.cos(a),
                        z + (r + share * 0.0016 * max(0.0, -math.sin(a))) * math.sin(a),
                    )
                    for a in (2 * math.pi * k / 12 for k in range(12))
                ]
            )
        pipes.append(loft(rows))
        saddle = [
            (-0.085 + 0.0272 * math.cos(a), z + 0.0272 * math.sin(a))
            for a in (math.radians(200 + 20 * k) for k in range(8))
        ]
        outer = [
            (-0.085 + 0.0325 * math.cos(a), z + 0.0325 * math.sin(a))
            for a in (math.radians(340 - 20 * k) for k in range(8))
        ]
        iron.append(side_prism([*saddle, *outer], 0.036, 0.0, 0.0))
        iron.append(slab(-0.018, 0.018, -0.0585, -0.046, z - 0.034, z - 0.026, 0.001))
        joint = -0.27 if row % 2 else 0.27
        flange = [
            (0.024, -0.018),
            (0.029, -0.0115),
            (0.0405, -0.0105),
            (0.042, -0.009),
            (0.042, -0.0012),
            (0.039, 0.0),
            (0.042, 0.0012),
            (0.042, 0.009),
            (0.0405, 0.0105),
            (0.029, 0.0115),
            (0.024, 0.018),
        ]
        pipes.append(move(lathe(flange, 18, "X"), (joint, -0.085, z)))
        for bolt_ in range(4):
            a = math.pi / 4 + math.pi / 2 * bolt_
            for side in (-1, 1):
                iron.append(
                    move(
                        hexagon(0.0105, 0.005, "X", -0.0025, 0.0008),
                        (
                            joint + side * 0.0135,
                            -0.085 + 0.0345 * math.cos(a),
                            z + 0.0345 * math.sin(a),
                        ),
                    )
                )
    mesh(owner, "White", join(*pipes), 50.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def hung_carcass(at):
    """A carcass in muslin hung by its hind legs: a hook, a gambrel, two shanks and the body, its cloth
    drawn in folds to a knot at its foot."""
    owner = part("hung_carcass", at)
    sides, rows = 36, []
    for r, z, fold in (
        (0.03, -0.375, 0.0),
        (0.085, -0.4, 0.02),
        (0.128, -0.455, 0.03),
        (0.153, -0.54, 0.025),
        (0.168, -0.65, 0.02),
        (0.174, -0.78, 0.02),
        (0.173, -0.9, 0.025),
        (0.16, -1.01, 0.04),
        (0.132, -1.1, 0.07),
        (0.092, -1.17, 0.12),
        (0.05, -1.212, 0.18),
        (0.027, -1.227, 0.14),
        (0.024, -1.234, 0.1),
        (0.03, -1.243, 0.2),
        (0.04, -1.257, 0.26),
        (0.018, -1.26, 0.2),
    ):
        line = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            crease = math.cos(9 * a + 7.0 * z) * 0.6 + math.cos(5 * a - 4.0 * z) * 0.4
            # Flat of flank, its spine a ridge behind, hollow between the ribs before.
            hollow = 1.0 - 0.13 * max(0.0, -math.sin(a)) ** 3 * math.sin(
                math.pi * min(1.0, max(0.0, (-z - 0.42) / 0.7))
            )
            out = r * (1.0 + fold * crease * 1.3) * hollow
            line.append((max(-0.175, min(0.175, out * math.cos(a))), 0.62 * out * math.sin(a), z))
        rows.append(line)
    cloth_ = [loft(rows)]
    for side in (-1.0, 1.0):
        shank = [
            (0.013, 0.0, 0.0),
            (0.0225, -0.008, 0.0),
            (0.0235, -0.03, 0.02),
            (0.02, -0.062, 0.05),
            (0.0255, -0.085, 0.06),
            (0.034, -0.15, 0.03),
            (0.047, -0.23, 0.025),
            (0.062, -0.3, 0.02),
            (0.07, -0.36, 0.0),
        ]
        limb = []
        for r, z, fold in shank:
            limb.append(
                [
                    (
                        r * (1.0 + fold * math.cos(7 * a + 30.0 * z)) * math.cos(a),
                        0.72 * r * math.sin(a),
                        z,
                    )
                    for a in (2 * math.pi * k / 20 for k in range(20))
                ]
            )
        lean = Matrix.Translation((side * 0.125, 0.0, -0.148)) @ Matrix.Rotation(
            side * math.radians(11.0), 4, "Y"
        )
        cloth_.append(move(loft(limb), matrix=lean))
    mesh(owner, "Linen", join(*cloth_), 60.0)
    ties = []
    for side in (-1.0, 1.0):
        for lift in (0.0, 0.0065):
            ring_ = [
                (side * 0.113 + 0.0225 * math.cos(a), 0.0165 * math.sin(a), -0.21 - lift)
                for a in (2 * math.pi * k / 16 for k in range(16))
            ]
            ties.append(tube(ring_, 0.0034, 6, closed=True))
    knot = [
        (0.026 * math.cos(a), 0.0165 * math.sin(a), -1.2305)
        for a in (2 * math.pi * k / 16 for k in range(16))
    ]
    ties.append(tube(knot, 0.0036, 6, closed=True))
    for z, r in ((-0.52, 0.153), (-0.7, 0.174), (-0.88, 0.176), (-1.04, 0.157)):
        band_ = [
            (
                min(0.175, max(-0.175, r * math.cos(a))),
                0.625 * r * (1.0 - 0.08 * max(0.0, -math.sin(a)) ** 3) * math.sin(a),
                z + 0.006 * math.sin(2 * a),
            )
            for a in (2 * math.pi * k / 24 for k in range(24))
        ]
        ties.append(tube(band_, 0.0026, 4, closed=True))
    mesh(owner, "Hemp", join(*ties), 45.0)
    hook = spline(
        [
            (0.0, 0.0285, -0.052),
            (0.0, 0.0285, -0.022),
            (0.0, 0.017, -0.002),
            (0.0, 0.0, 0.0),
            (0.0, -0.0185, -0.009),
            (0.0, -0.018, -0.032),
            (0.0, 0.0, -0.06),
            (0.0, 0.0, -0.1),
            (0.0, 0.0, -0.148),
        ],
        3,
    )
    iron = [swept(hook, [0.0025, 0.004, 0.0052] + [0.006] * (len(hook) - 3), 9)]
    gambrel = [
        (-0.156, 0.0, -0.139),
        (-0.13, 0.0, -0.153),
        (-0.05, 0.0, -0.151),
        (0.0, 0.0, -0.148),
        (0.05, 0.0, -0.151),
        (0.13, 0.0, -0.153),
        (0.156, 0.0, -0.139),
    ]
    iron.append(
        swept(
            spline(gambrel, 2),
            [
                0.0045,
                0.006,
                0.0075,
                0.0082,
                0.0085,
                0.009,
                0.0098,
                0.009,
                0.0085,
                0.0082,
                0.0075,
                0.006,
                0.0045,
            ],
            9,
        )
    )
    mesh(owner, "Iron", join(*iron), 45.0)
    return owner


def meat_rail(at):
    """A flat iron bar on edge, its top rounded for the hooks, hung from the deckhead by two forged
    hangers, bolted through."""
    owner = part("meat_rail", at)
    bar = [
        (-0.0045, 0.0),
        (-0.0055, 0.002),
        (-0.0055, 0.039),
        (-0.0035, 0.044),
        (0.0, 0.045),
        (0.0035, 0.044),
        (0.0055, 0.039),
        (0.0055, 0.002),
        (0.0045, 0.0),
    ]
    iron = [side_prism(bar, 1.0, 0.0, 0.0)]
    for x in (-0.3, 0.3):
        for side in (-1, 1):
            iron.append(
                side_prism(
                    [
                        (side * 0.0055, 0.012),
                        (side * 0.0105, 0.012),
                        (side * 0.0105, 0.05),
                        (side * 0.0045, 0.068),
                        (side * 0.0002, 0.068),
                        (side * 0.0002, 0.058),
                        (side * 0.0055, 0.046),
                    ],
                    0.034,
                    x,
                    0.0,
                )
            )
            iron.append(nut_on((x, side * 0.0105, 0.026), 0.016, 0.004, "Y" if side > 0 else "-Y"))
        neck = [
            (0.0105, 0.064),
            (0.0085, 0.08),
            (0.0075, 0.12),
            (0.0085, 0.16),
            (0.0125, 0.18),
            (0.0165, 0.19),
        ]
        iron.append(move(lathe(neck, 14), (x, 0.0, 0.0)))
        iron.append(
            move(
                prism(rounded(-0.045, -0.03, 0.045, 0.03, 0.012, 4), 0.009, "Z", 0.002, 1),
                (x, 0.0, 0.1955),
            )
        )
        for off in (-0.031, 0.031):
            iron.append(move(hexagon(0.0135, 0.006, "-Z", 0.0, 0.001), (x + off, 0.0, 0.191)))
    mesh(owner, "Iron", join(*iron), 42.0)
    return owner


def meter(x, z, front, lean):
    """A round meter standing out of a panel's face: its rim, its dial, its scale and its needle."""
    rim = move(
        lathe(
            [
                (0.082, 0.0),
                (0.1, 0.0),
                (0.1, 0.04),
                (0.094, 0.048),
                (0.082, 0.048),
                (0.082, 0.0),
            ],
            36,
            "-Y",
        ),
        (x, front, z),
    )
    hub = move(cylinder(0.008, 0.012, 8, "-Y"), (x, front - 0.026, z - 0.03))
    dial = move(cylinder(0.083, 0.026, 36, "-Y"), (x, front, z))
    scale = tube(arc((x, front - 0.027, z - 0.03), 0.07, 40.0, 140.0, 16), 0.0022, 5)
    needle = slab(-0.003, 0.003, -0.002, 0.002, 0.0, 0.074)
    bmesh.ops.rotate(
        needle, cent=(0.0, 0.0, 0.0), matrix=Matrix.Rotation(lean, 3, "Y"), verts=needle.verts
    )
    move(needle, (x, front - 0.031, z - 0.03))
    ticks = [scale, needle]
    for step in range(11):
        way = Matrix.Translation((x, front - 0.0272, z - 0.03)) @ Matrix.Rotation(
            math.radians(-50 + 10 * step), 4, "Y"
        )
        long = 0.013 if step % 5 == 0 else 0.007
        ticks.append(
            move(slab(-0.0012, 0.0012, -0.001, 0.0002, 0.0705, 0.0705 + long, 0.0), matrix=way)
        )
    return [rim, hub], [dial], ticks


def knife_switch(x, z, front):
    """A double-pole knife switch, shut: two blades in their clips, an ebonite bar and handle."""
    brass = []
    for pole in (-0.045, 0.045):
        at = x + pole
        brass.append(slab(at - 0.015, at + 0.015, front - 0.034, front, z - 0.11, z - 0.07))
        brass.append(slab(at - 0.015, at + 0.015, front - 0.034, front, z + 0.07, z + 0.11))
        brass.append(slab(at - 0.005, at + 0.005, front - 0.05, front - 0.02, z - 0.095, z + 0.135))
    bar = slab(x - 0.068, x + 0.068, front - 0.062, front - 0.036, z + 0.118, z + 0.142)
    handle = move(cylinder(0.013, 0.09, 18, "-Y", 0.003), (x, front - 0.058, z + 0.13))
    return brass, [bar, handle]


def switchboard(at):
    """A panel of her main switchboard: marble in an iron frame stood off its wall, two meters over
    three knife switches, a row of fuses and a rheostat's wheel; two bus bars run behind its foot."""
    owner = part("switchboard", at)
    front = -0.1
    face = front - 0.03
    iron = [
        slab(-0.5, -0.46, front, 0.0, 0.0, 2.0),
        slab(0.46, 0.5, front, 0.0, 0.0, 2.0),
        slab(-0.46, 0.46, front, 0.0, 1.96, 2.0),
        slab(-0.46, 0.46, front, 0.0, 0.4, 0.44),
        slab(-0.46, 0.46, front, 0.0, 0.0, 0.05),
    ]
    white = [slab(-0.46, 0.46, face, front + 0.005, 0.44, 1.96, 0.004, 1)]
    brass = []
    for x, lean in ((-0.23, 0.5), (0.23, -0.3)):
        rims, dials, marks = meter(x, 1.72, face, lean)
        brass += rims
        white += dials
        iron += marks
        brass.append(slab(x - 0.06, x + 0.06, face - 0.005, face, 1.555, 1.585))
    for x in (-0.29, 0.0, 0.29):
        blades, grips = knife_switch(x, 1.27, face)
        brass += blades
        iron += grips
    for x in (-0.33, -0.11, 0.11, 0.33):
        iron.append(slab(x - 0.035, x + 0.035, face - 0.03, face, 0.87, 1.01))
        for z in (0.885, 0.97):
            brass.append(slab(x - 0.02, x + 0.02, face - 0.04, face - 0.03, z, z + 0.025))
    wheel = (0.0, face - 0.06, 0.64)
    iron.append(move(cylinder(0.11, 0.008, 40, "-Y", 0.002), (0.0, face, 0.64)))
    brass.append(move(cylinder(0.02, 0.07, 18, "-Y", 0.003), (0.0, face, 0.64)))
    brass.append(tube(arc(wheel, 0.085, 0.0, 360.0, 36)[:-1], 0.008, 9, closed=True))
    for spoke in range(4):
        turned = math.radians(45.0 + 90.0 * spoke)
        rim = (0.085 * math.cos(turned), wheel[1], 0.64 + 0.085 * math.sin(turned))
        brass.append(tube([wheel, rim], 0.005, 8))
    for x in (-0.42, 0.42):
        for z in (0.5, 1.9):
            brass.append(move(hexagon(0.022, 0.012, "-Y"), (x, face, z)))
    for z in (0.16, 0.28):
        brass.append(tube([(-0.5, -0.05, z), (0.5, -0.05, z)], 0.012, 12))
        for x in (-0.3, 0.3):
            white.append(move(cylinder(0.02, 0.04, 16, "-Y", 0.004), (x, 0.0, z)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def build():
    clear()
    for index, make in enumerate(
        (
            water_closet,
            bathtub,
            wash_basin,
            linen_shelves,
            bake_oven,
            wall_shelf,
            gym_rower,
            gym_cycle,
            gym_horse,
            greatcoat,
            barber_chair,
            switchboard,
            trellis,
            wicker_chair,
            brine_coil,
            hung_carcass,
            meat_rail,
        )
    ):
        make((index * SPACING, 0.0, 0.0))
    stage()
    print("furnishings: triangles", triangles())


build()
if bpy.data.filepath != OUT:
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("furnishings: saved", OUT)
