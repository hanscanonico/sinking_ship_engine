"""The bonuses aboard, one model to each kind, built in Blender: exec this file in the live
Blender (it reads kit.py beside it), or run it headless, and it writes
art/models/bonuses/bonuses.blend, which tools/export_assets.py exports as assets/models/bonuses.glb.

    blender -b --factory-startup -P tools/models/bonuses.py

A part is named bonus_ICON for the icon of the kind it draws (data/bonuses/NAME.json's "icon"):
the client draws a kind by the part of its icon, fitted into the kind's size (its radius round,
its height up), and a kind whose icon has none as the plain cylinder it was. Each stands on its
pivot, the deck under the bonus's spot, about 30 cm each way. Its Glow pieces are painted at run
time in the kind's mark and lit by it, so the kinds still read by their colours across a deck.

bonus_heart  - Double life: a cork life jacket of 1912, its blocks in white canvas, its tapes red
bonus_jump   - High jump: a coiled steel spring between a wooden foot and a painted cap
bonus_anchor - Steady: an Admiralty anchor stood on its crown, its palms painted
bonus_arm    - Strong arms: a ball dumbbell lying on the deck, gold bands on its grip and bells
bonus_foot   - Sure footing: a laced leather boot on a dark sole, its laces green
bonus_flask  - Tireless: a round water flask in a serge cover, corked, its strap and rings yellow green
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    arc,
    clear,
    faced,
    join,
    lathe,
    loft,
    loop,
    mesh,
    move,
    nut_on,
    part,
    prism,
    save,
    slab,
    spline,
    stage,
    swept,
    triangles,
    tube,
)


def pillow(size, centre, soft=0.012, seam=True):
    """A block of cork sewn in canvas: swelled at its faces, drawn in at its corners, a seam round it."""
    half = [side / 2 for side in size]
    rows = []

    def line(share, z, swell):
        points = []
        for x, y in loop(
            -half[0] * share, half[0] * share, -half[1] * share, half[1] * share, soft, 4
        ):
            bow = 1.0 + swell * (1.0 - min(1.0, abs(x) / half[0]) ** 2) * (
                1.0 - min(1.0, abs(y) / half[1]) ** 2
            )
            points.append((x * (1.0 + swell), y * (1.0 + swell), z * bow))
        return points

    for share, z, swell in (
        (0.45, -1.0, 0.05),
        (0.78, -0.97, 0.02),
        (0.93, -0.84, 0.0),
        (0.99, -0.55, 0.0),
        (1.0, -0.12, 0.025),
        (1.0, 0.12, 0.025),
        (0.99, 0.55, 0.0),
        (0.93, 0.84, 0.0),
        (0.78, 0.97, 0.02),
        (0.45, 1.0, 0.05),
    ):
        rows.append(line(share, z * half[2], swell))
    bits = [loft(rows)]
    if seam:
        bits.append(tube(line(1.03, 0.0, 0.022), 0.0016, 5, closed=True))
    return move(join(*bits), centre)


def webbing(points, wide, thick=0.0022, across=None):
    """A flat tape along a line, its breadth along `across`."""
    points, rows = [Vector(p) for p in points], []
    across = Vector(across)
    for index, point in enumerate(points):
        ahead = (points[min(index + 1, len(points) - 1)] - points[max(index - 1, 0)]).normalized()
        side = (across - ahead * across.dot(ahead)).normalized()
        out = ahead.cross(side)
        rows.append(
            [
                point + side * a * wide / 2 + out * b * thick / 2
                for a, b in (
                    (-1.0, 0.4),
                    (-0.9, 1.0),
                    (0.9, 1.0),
                    (1.0, 0.4),
                    (1.0, -0.4),
                    (0.9, -1.0),
                    (-0.9, -1.0),
                    (-1.0, -0.4),
                )
            ]
        )
    return loft(rows)


def life_jacket(at):
    """Two panels of cork blocks sewn in canvas, a chest's depth apart, joined over the shoulders by
    broad tapes and tied about the waist: the jacket as it hangs on its wearer, nobody in it."""
    owner = part("bonus_heart", at)
    canvas = []
    for depth in (-0.065, 0.065):
        for x in (-0.058, 0.058):
            for z in (0.047, 0.126, 0.205):
                canvas.append(pillow((0.108, 0.05, 0.076), (x, depth, z)))
            # The canvas the blocks are sewn to, seen between them.
            canvas.append(
                slab(x - 0.05, x + 0.05, depth - 0.012, depth + 0.012, 0.02, 0.235, 0.004)
            )
        for x in (-0.07, 0.07):
            canvas.append(pillow((0.072, 0.046, 0.05), (x, depth, 0.268)))
        canvas.append(slab(-0.012, 0.012, depth - 0.004, depth + 0.004, 0.02, 0.236, 0.002))
    mesh(owner, "Linen", join(*canvas), 50.0)
    tapes = []
    for x in (-0.07, 0.07):
        # Over each shoulder and down both faces to the waist, stitched across at its ends.
        over = [(x, -0.0925, 0.15), (x, -0.0935, 0.21), (x, -0.0915, 0.262), (x, -0.086, 0.296)]
        over += [
            (x, 0.078 * math.cos(math.radians(a)), 0.297 + 0.066 * math.sin(math.radians(a)))
            for a in range(165, 10, -15)
        ]
        over += [(x, -y, z) for _, y, z in reversed(over[:4])]
        tapes.append(webbing(over, 0.026, 0.003, (1.0, 0.0, 0.0)))
        for face in (-1, 1):
            for z in (0.2, 0.27):
                tapes.append(
                    webbing(
                        [(x - 0.0175, face * 0.0955, z), (x + 0.0175, face * 0.0955, z)],
                        0.0045,
                        0.002,
                        (0.0, 0.0, 1.0),
                    )
                )
    waist = []
    for k in range(49):
        a = 2 * math.pi * k / 48
        c, s = math.cos(a), math.sin(a)
        waist.append(
            (
                0.119 * math.copysign(abs(c) ** 0.42, c),
                0.096 * math.copysign(abs(s) ** 0.42, s),
                0.165,
            )
        )
    tapes.append(webbing(waist, 0.021, 0.003, (0.0, 0.0, 1.0)))
    knot = Vector((0.0, -0.1015, 0.165))
    tapes.append(pillow((0.021, 0.012, 0.02), knot, 0.005, False))
    for side in (-1.0, 1.0):
        bow = spline(
            [
                knot,
                knot + Vector((side * 0.02, -0.0075, 0.013)),
                knot + Vector((side * 0.045, -0.005, 0.016)),
                knot + Vector((side * 0.052, -0.0015, 0.0)),
                knot + Vector((side * 0.04, -0.0035, -0.01)),
                knot + Vector((side * 0.016, -0.004, -0.004)),
                knot,
            ],
            3,
        )
        tapes.append(webbing(bow, 0.0125, 0.0026, (0.0, 1.0, 0.0)))
        tail = spline(
            [
                knot,
                knot + Vector((side * 0.012, -0.006, -0.018)),
                knot + Vector((side * 0.02, -0.003, -0.045)),
                knot + Vector((side * 0.027, -0.0045, -0.074)),
            ],
            3,
        )
        tapes.append(webbing(tail, 0.0135, 0.0026, (1.0, 0.0, 0.0)))
    mesh(owner, "Glow", join(*tapes), 45.0)
    return owner


def spring(at):
    """A compression spring of round bar, its ends closed and ground flat, stepped in a turned foot,
    a painted cap bolted over it, a rod up its middle."""
    owner = part("bonus_jump", at)
    foot = [
        (0.0, 0.0),
        (0.114, 0.0),
        (0.1185, 0.0025),
        (0.12, 0.007),
        (0.1185, 0.012),
        (0.1145, 0.0145),
        (0.1145, 0.0165),
        (0.1165, 0.0185),
        (0.115, 0.0255),
        (0.11, 0.029),
        (0.103, 0.03),
        (0.1, 0.0275),
        (0.0, 0.0275),
    ]
    mesh(owner, "Wood", lathe(foot, 48), 40.0)
    turns, low, high, coil, bar = 5.5, 0.0275 + 0.0125, 0.256 - 0.0125, 0.085, 0.0125
    steps = int(turns * 28)
    points = []
    for step in range(steps + 1):
        share = step / steps
        angle = 2.0 * math.pi * turns * share
        # The first and last three quarter turns lie close: a spring's closed ends.
        rise = min(max((share * turns - 0.6) / (turns - 1.2), 0.0), 1.0)
        rise = (
            0.03 * min(share * turns / 0.6, 1.0)
            + 0.94 * rise
            + 0.03 * min(max((share * turns - turns + 0.6) / 0.6, 0.0), 1.0)
        )
        points.append((coil * math.cos(angle), coil * math.sin(angle), low + (high - low) * rise))
    bright = [tube(points, bar, 12)]
    rod = [
        (0.0, 0.026),
        (0.03, 0.026),
        (0.03, 0.034),
        (0.021, 0.038),
        (0.021, 0.13),
        (0.0165, 0.134),
        (0.0165, 0.262),
        (0.0, 0.262),
    ]
    bright.append(lathe(rod, 24))
    bright += [
        nut_on((0.052 * math.cos(a), 0.052 * math.sin(a), 0.0275), 0.018, 0.006)
        for a in (math.pi / 4 + math.pi / 2 * k for k in range(4))
    ]
    mesh(owner, "Bright", join(*bright), 42.0)
    cap = [
        (0.0, 0.25),
        (0.07, 0.25),
        (0.072, 0.256),
        (0.099, 0.256),
        (0.1045, 0.259),
        (0.1055, 0.265),
        (0.1035, 0.27),
        (0.1035, 0.273),
        (0.1055, 0.2755),
        (0.103, 0.282),
        (0.096, 0.285),
        (0.088, 0.2845),
        (0.084, 0.2815),
        (0.0, 0.2815),
    ]
    glow = [lathe(cap, 48)]
    for lift in (-0.022, 0.018):
        # Two chevrons on the cap, up and up again.
        glow.append(
            move(
                prism(
                    [
                        (-0.044, lift - 0.03),
                        (0.0, lift + 0.01),
                        (0.044, lift - 0.03),
                        (0.044, lift - 0.012),
                        (0.0, lift + 0.028),
                        (-0.044, lift - 0.012),
                    ],
                    0.0036,
                    "Z",
                    0.001,
                    1,
                ),
                (0.0, 0.0, 0.2828),
            )
        )
    mesh(owner, "Glow", join(*glow), 40.0)
    return owner


def anchor(at):
    """An Admiralty anchor stood on its crown: its shank up to the ring, the stock through it keyed,
    the arms swept up either side to their palms and their bills, two links of its cable."""
    owner = part("bonus_anchor", at)
    centre, sweep = Vector((0.0, 0.0, 0.1195)), 0.1
    arms, girths = [], []
    for k in range(25):
        a = math.radians(196.0 + 148.0 * k / 24)
        out = abs(k - 12) / 12
        arms.append(centre + Vector((sweep * math.cos(a), 0.0, sweep * math.sin(a))))
        girths.append(0.0195 - 0.0085 * out**1.3)
    iron = [swept(arms, girths, 14, 0.8)]
    rows = []
    for z, across, deep in (
        (0.014, 0.0135, 0.0125),
        (0.018, 0.0225, 0.019),
        (0.035, 0.023, 0.0185),
        (0.055, 0.0185, 0.0155),
        (0.09, 0.0168, 0.0142),
        (0.18, 0.0142, 0.0122),
        (0.207, 0.0142, 0.0122),
        (0.211, 0.0168, 0.0148),
        (0.246, 0.0168, 0.0148),
        (0.25, 0.0135, 0.0115),
        (0.262, 0.0125, 0.0095),
        (0.268, 0.009, 0.007),
    ):
        # Eight-sided, as a forged shank is.
        rows.append(
            [
                (across * math.cos(a) * 1.05, deep * math.sin(a) * 1.05, z)
                for a in (math.pi / 8 + math.pi / 4 * k for k in range(8))
            ]
        )
    iron.append(loft(rows))
    stock = [
        (0.0, -0.127),
        (0.007, -0.1265),
        (0.0145, -0.1215),
        (0.017, -0.112),
        (0.0145, -0.1025),
        (0.0085, -0.0975),
        (0.0078, -0.094),
        (0.0092, -0.06),
        (0.0105, -0.026),
        (0.0145, -0.024),
        (0.0145, -0.017),
        (0.0108, -0.015),
        (0.0108, 0.015),
        (0.0092, 0.06),
        (0.0078, 0.094),
        (0.0085, 0.0975),
        (0.0145, 0.1025),
        (0.017, 0.112),
        (0.0145, 0.1215),
        (0.007, 0.1265),
        (0.0, 0.127),
    ]
    iron.append(move(lathe(stock, 18, "Y"), (0.0, 0.0, 0.2285)))
    iron.append(slab(-0.0025, 0.0025, 0.0155, 0.0205, 0.21, 0.248, 0.001))
    ring_ = arc((0.0, 0.0, 0.2825), 0.0205, 0.0, 360.0, 28, plane="XZ")[:-1]
    iron.append(tube(ring_, 0.0058, 10, closed=True))
    mesh(owner, "Iron", join(*iron), 40.0)
    palms = []
    for hand in (-1.0, 1.0):
        a = math.radians(270.0 + hand * 74.0)
        tip = centre + Vector((sweep * math.cos(a), 0.0, sweep * math.sin(a)))
        along = Vector((-math.sin(a), 0.0, math.cos(a))) * hand
        across = Vector((0.0, 1.0, 0.0))
        inward = (centre - tip).normalized()
        frame_ = Matrix((along, across, inward)).transposed().to_4x4()
        outline = [
            (-0.052, 0.0),
            (-0.046, 0.012),
            (-0.03, 0.03),
            (-0.008, 0.0415),
            (0.012, 0.0395),
            (0.032, 0.024),
            (0.05, 0.0085),
            (0.058, 0.0),
            (0.05, -0.0085),
            (0.032, -0.024),
            (0.012, -0.0395),
            (-0.008, -0.0415),
            (-0.03, -0.03),
            (-0.046, -0.012),
        ]
        rows = []
        for share, lift in (
            (0.86, -0.0055),
            (1.0, -0.0025),
            (1.0, 0.002),
            (0.9, 0.0055),
            (0.72, 0.0045),
            (0.05, 0.0025),
        ):
            # Its face hollowed a little, its rim proud of it.
            rows.append([(x * share, y * share, lift) for x, y in outline])
        rows.insert(0, [(x * 0.05, y * 0.05, -0.0065) for x, y in outline])
        palm = loft(rows)
        palms.append(
            move(palm, matrix=Matrix.Translation(tip - along * 0.012 + inward * 0.0125) @ frame_)
        )
    mesh(owner, "Glow", join(*palms), 40.0)
    return owner


def dumbbell(at):
    """A ball dumbbell lying on the deck: two cast bells on a steel bar in their collars, the wound grip
    and a band round each bell painted."""
    owner = part("bonus_arm", at)
    bell, reach, lift = 0.058, 0.1, 0.061
    iron, glow = [], []
    for side in (-1.0, 1.0):
        # Cast in halves: flattened a little at its end, its collar one with it.
        half = [(0.0, -bell * 1.0), (0.02, -bell * 0.985), (0.0225, -bell * 0.955)]
        half += [
            (bell * math.cos(math.radians(d)), bell * math.sin(math.radians(d)))
            for d in (-60, -48, -36, -24, -13, -6.5)
        ]
        half += [(bell * 0.962, -0.0052), (bell * 0.962, 0.0052)]
        half += [
            (bell * math.cos(math.radians(d)), bell * math.sin(math.radians(d)))
            for d in (6.5, 13, 24, 36, 48, 58)
        ]
        half += [
            (0.0262, bell * 0.915),
            (0.0245, bell * 0.96),
            (0.0245, bell * 1.05),
            (0.0225, bell * 1.08),
            (0.0205, bell * 1.09),
            (0.0205, bell * 1.14),
            (0.0, bell * 1.14),
        ]
        cast = lathe(half, 36, "X" if side < 0 else "-X")
        iron.append(move(cast, (side * reach, 0.0, lift)))
        band = [
            (bell * 0.955, -0.0054),
            (bell * 1.03, -0.0054),
            (bell * 1.052, -0.0036),
            (bell * 1.052, 0.0036),
            (bell * 1.03, 0.0054),
            (bell * 0.955, 0.0054),
            (bell * 0.955, -0.0054),
        ]
        glow.append(move(lathe(band, 40, "X"), (side * reach, 0.0, lift)))
    mesh(owner, "Iron", join(*iron), 40.0)
    bar = [(0.0, -0.05), (0.0125, -0.05), (0.0125, 0.05), (0.0, 0.05)]
    mesh(owner, "Bright", move(lathe(bar, 20, "X"), (0.0, 0.0, lift)), 40.0)
    grip = [(0.0126, -0.0325), (0.0165, -0.0318), (0.0172, -0.029)]
    for k in range(9):
        x = -0.0262 + 0.00655 * k
        grip += [(0.0172, x - 0.0024), (0.0186, x), (0.0172, x + 0.0024)]
    grip += [(0.0172, 0.029), (0.0165, 0.0318), (0.0126, 0.0325)]
    glow.append(move(lathe([(0.0, -0.0325), *grip, (0.0, 0.0325)], 24, "X"), (0.0, 0.0, lift)))
    mesh(owner, "Glow", join(*glow), 38.0)
    return owner


# A boot by its height: (z, its heel's end, its toe's end, half its width at the heel, at the ball).
LAST = (
    (0.02, -0.126, 0.147, 0.035, 0.0485),
    (0.028, -0.1285, 0.149, 0.037, 0.051),
    (0.04, -0.1285, 0.1435, 0.038, 0.0505),
    (0.05, -0.127, 0.133, 0.0385, 0.0495),
    (0.059, -0.1255, 0.114, 0.039, 0.0485),
    (0.067, -0.1245, 0.09, 0.0395, 0.047),
    (0.075, -0.1235, 0.066, 0.04, 0.0455),
    (0.085, -0.1225, 0.039, 0.0405, 0.0445),
    (0.096, -0.1215, 0.016, 0.0405, 0.0435),
    (0.11, -0.1205, -0.004, 0.0405, 0.0425),
    (0.128, -0.1205, -0.0195, 0.041, 0.042),
    (0.15, -0.1215, -0.0255, 0.042, 0.0425),
    (0.178, -0.1235, -0.0265, 0.043, 0.0435),
    (0.2, -0.1245, -0.0265, 0.0435, 0.044),
    (0.2125, -0.1245, -0.027, 0.0435, 0.044),
)


def last_at(z):
    """The boot's line at a height, between those given."""
    z = max(LAST[0][0], min(LAST[-1][0], z))
    for low, high in zip(LAST, LAST[1:]):
        if z <= high[0]:
            t = (z - low[0]) / (high[0] - low[0])
            return [a + (b - a) * t for a, b in zip(low, high)]
    return list(LAST[-1])


def boot_ring(z, out=0.0, sides=36):
    """The boot's outline at a height: rounder at its heel, fuller at its ball."""
    _, heel, toe, narrow, full = last_at(z)
    heel, toe = heel - out, toe + out
    line = []
    for k in range(sides):
        a = 2 * math.pi * k / sides
        c, s = math.cos(a), math.sin(a)
        x = (heel + toe) / 2 + (toe - heel) / 2 * math.copysign(abs(c) ** 0.86, c)
        t = (x - heel) / (toe - heel)
        waist = 1.0 - 0.09 * math.sin(math.pi * min(1.0, t / 0.62)) * min(
            1.0, max(0.0, (toe - heel - 0.13) / 0.1)
        )
        wide = (narrow + (full - narrow) * min(1.0, t / 0.68) + out) * waist
        line.append((x, wide * math.copysign(abs(s) ** 0.8, s), z))
    return line


def boot_front(z, y):
    """The place on the boot's front at a height, so far to a side."""
    best = None
    ring_ = boot_ring(z, 0.0, 180)
    for point in ring_:
        if point[0] > -0.075 and point[1] * y >= 0.0:
            off = abs(abs(point[1]) - abs(y))
            if best is None or off < best[0]:
                best = (off, point)
    return Vector((best[1][0], y, z))


def boot(at):
    """A deckhand's laced boot: its sole welted and stitched, a stacked heel, a capped toe, its facings
    eyeletted, a loop to pull it on by."""
    owner = part("bonus_foot", at)
    coal = [
        loft(
            [
                boot_ring(0.021, 0.0035),
                boot_ring(0.021, 0.006),
                [(x, y, 0.017) for x, y, _ in boot_ring(0.021, 0.0065)],
                [(x, y, 0.0095) for x, y, _ in boot_ring(0.021, 0.0055)],
            ][::-1]
        )
    ]
    heel = [
        (-0.1325, 0.0),
        *[
            (-0.0915 + 0.0405 * math.cos(math.radians(d)), 0.0425 * math.sin(math.radians(d)))
            for d in range(170, 90, -16)
        ],
        (-0.05, 0.0425),
        (-0.043, 0.036),
        (-0.043, -0.036),
        (-0.05, -0.0425),
        *[
            (-0.0915 + 0.0405 * math.cos(math.radians(d)), 0.0425 * math.sin(math.radians(d)))
            for d in range(-90, -171, -16)
        ],
    ]
    coal.append(move(prism(heel, 0.0125, "Z", 0.0015, 1), (0.0, 0.0, 0.00625)))
    tread = [(x * 0.96 + 0.002, y * 0.94) for x, y, _ in boot_ring(0.021, 0.0) if x > 0.012]
    coal.append(move(prism(tread, 0.0125, "Z", 0.0015, 1), (0.0, 0.0, 0.00625)))
    mesh(owner, "Coal", join(*coal), 40.0)
    rows = [boot_ring(z) for z, *_ in LAST]
    rows += [
        boot_ring(0.215, -0.0012),
        [(x, y, 0.2155) for x, y, _ in boot_ring(0.2125, -0.003)],
        [(x, y, 0.21) for x, y, _ in boot_ring(0.2125, -0.0045)],
        [(x, y, 0.13) for x, y, _ in boot_ring(0.2, -0.006)],
    ]
    hide = [loft(rows)]
    for z0, z1, out in ((0.2, 0.2105, 0.0016),):
        band_ = [
            boot_ring(z0, 0.0),
            boot_ring(z0 + 0.001, out),
            boot_ring(z1 - 0.001, out),
            boot_ring(z1, 0.0),
        ]
        hide.append(loft(band_, first=False, last=False))
    # Its toe's cap: a second skin over the vamp's end, its edge stitched twice.
    cap = []
    for z in (0.021, 0.028, 0.04, 0.05, 0.059, 0.067, 0.0735):
        line = [p for p in boot_ring(z, 0.0016, 72) if p[0] > 0.088]
        line.sort(key=lambda p: math.atan2(p[1], p[0] - 0.02))
        if len(line) >= 5:
            cap.append(line)
    count = 17
    skin = []
    for line in cap:
        total = [0.0]
        for p, q in zip(line, line[1:]):
            total.append(total[-1] + (Vector(q) - Vector(p)).length)
        row = []
        for k in range(count):
            want, index = total[-1] * k / (count - 1), 0
            while index < len(line) - 2 and total[index + 1] < want:
                index += 1
            t = (want - total[index]) / max(1e-6, total[index + 1] - total[index])
            row.append(Vector(line[index]).lerp(Vector(line[index + 1]), t))
        skin.append(row)
    hide.append(
        faced(
            loft(skin, first=False, last=True, closed=False),
            lambda face: face.calc_center_median() - Vector((0.03, 0.0, 0.01)),
        )
    )
    stitch = []
    for row in skin:
        stitch.append(row[0])
    for row in reversed(skin):
        stitch.append(row[-1])
    hide.append(tube(stitch, 0.0014, 5))
    for side in (-1, 1):
        # The facings the laces draw together, from the instep to its top.
        edge = [
            boot_front(0.0805 + 0.0131 * k, side * 0.0135) + Vector((0.0012, 0.0, 0.0004))
            for k in range(11)
        ]
        hide.append(swept(edge, [0.004] + [0.0062] * 9 + [0.005], 8, 0.32))
    strap = spline(
        [
            (-0.1235, 0.0, 0.186),
            (-0.1295, 0.0, 0.2),
            (-0.1305, 0.0, 0.219),
            (-0.126, 0.0, 0.2275),
            (-0.121, 0.0, 0.22),
            (-0.1185, 0.0, 0.2),
        ],
        3,
    )
    hide.append(webbing(strap, 0.018, 0.0028, (0.0, 1.0, 0.0)))
    mesh(owner, "Leather", join(*hide), 45.0)
    eyes, laces, brass = [], [], []
    for k in range(6):
        eyes.append(
            [
                boot_front(0.088 + 0.0212 * k, side * 0.0135) + Vector((0.0042, 0.0, 0.0012))
                for side in (-1, 1)
            ]
        )
    for index, pair in enumerate(eyes):
        for place in pair:
            slope = math.radians(35.0 + 11.0 * index)
            eyelet = lathe(
                [
                    (0.0014, 0.0),
                    (0.0036, 0.0),
                    (0.0034, 0.0011),
                    (0.0022, 0.0015),
                    (0.0014, 0.0004),
                ],
                12,
            )
            brass.append(
                move(
                    eyelet,
                    matrix=Matrix.Translation(place - Vector((0.0014, 0.0, 0.0002)))
                    @ Matrix.Rotation(slope, 4, "Y"),
                )
            )
    for low, high in zip(eyes, eyes[1:]):
        for a, b in ((0, 1), (1, 0)):
            middle = (low[a] + high[b]) / 2 + Vector((0.0035 + 0.0016 * a, 0.0, 0.001))
            laces.append(tube(spline([low[a], middle, high[b]], 3), 0.0023, 6))
    laces.append(
        tube(
            [eyes[0][0], (eyes[0][0] + eyes[0][1]) / 2 + Vector((0.003, 0.0, 0.001)), eyes[0][1]],
            0.0023,
            6,
        )
    )
    top = (eyes[-1][0] + eyes[-1][1]) / 2 + Vector((0.0055, 0.0, 0.002))
    laces += [tube([eyes[-1][side], top], 0.0023, 6) for side in (0, 1)]
    laces.append(
        move(lathe([(0.0, -0.0042), (0.0044, -0.0024), (0.0044, 0.0024), (0.0, 0.0042)], 10), top)
    )
    for side in (-1.0, 1.0):
        bow = spline(
            [
                top,
                top + Vector((0.009, side * 0.014, 0.0085)),
                top + Vector((0.0125, side * 0.0315, 0.0045)),
                top + Vector((0.011, side * 0.0345, -0.0065)),
                top + Vector((0.0075, side * 0.018, -0.0055)),
                top,
            ],
            3,
        )
        laces.append(tube(bow, 0.0023, 6))
        end = spline(
            [
                top,
                top + Vector((0.0085, side * 0.009, -0.0135)),
                top + Vector((0.01, side * 0.0155, -0.0345)),
                top + Vector((0.0215, side * 0.0195, -0.054)),
            ],
            3,
        )
        laces.append(tube(end, 0.0021, 6))
    mesh(owner, "Glow", join(*laces), 60.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def flask(at):
    """A water flask stood on its edge: two pressed halves in a serge cover, a tin neck corked and the
    cork chained to it, a webbing strap round its rim and over it, a painted ring on each face."""
    owner = part("bonus_flask", at)
    centre, wide = Vector((0.0, 0.0, 0.1035)), 0.1
    half = [
        (0.0, 0.0285),
        (0.02, 0.0295),
        (0.043, 0.0325),
        (0.062, 0.0325),
        (0.078, 0.029),
        (0.09, 0.022),
        (0.0965, 0.0135),
        (0.0985, 0.005),
        # The seam the two halves of its cover are sewn along.
        (wide, 0.0025),
    ]
    cover = [(r, -y) for r, y in half] + [(r, y) for r, y in reversed(half)]
    mesh(owner, "Serge", move(lathe(cover, 56, "Y"), centre), 50.0)
    glow = []
    for side in (-1.0, 1.0):
        ring = [
            (0.0435, 0.0315),
            (0.0445, 0.0352),
            (0.0475, 0.0366),
            (0.0565, 0.0366),
            (0.0595, 0.0352),
            (0.0605, 0.0315),
            (0.0435, 0.0315),
        ]
        glow.append(move(lathe([(r, side * y) for r, y in ring], 48, "Y"), centre))

    def rim(degrees, out=0.0018):
        a = math.radians(degrees)
        return centre + Vector(((wide + out) * math.cos(a), 0.0, (wide + out) * math.sin(a)))

    across = (0.0, 1.0, 0.0)
    glow.append(webbing([rim(128.0 + 284.0 * k / 60) for k in range(61)], 0.027, 0.0032, across))
    over = [
        rim(128.0, 0.0045),
        Vector((-0.076, -0.002, 0.209)),
        Vector((-0.075, -0.004, 0.24)),
        Vector((-0.052, -0.006, 0.279)),
        Vector((0.0, -0.007, 0.2965)),
        Vector((0.052, -0.006, 0.279)),
        Vector((0.075, -0.004, 0.24)),
        Vector((0.076, -0.002, 0.209)),
        rim(52.0, 0.0045),
    ]
    glow.append(webbing(spline(over, 5), 0.023, 0.003, across))
    mesh(owner, "Glow", join(*glow), 45.0)
    bright = []
    for degrees in (128.0, 52.0):
        # The buckle the strap is made fast by, square to the rim.
        a = math.radians(degrees)
        out = Vector((math.cos(a), 0.0, math.sin(a)))
        along = Vector((-math.sin(a), 0.0, math.cos(a)))
        middle = rim(degrees, 0.0065)
        corners = [
            middle + along * x * 0.0105 + Vector((0.0, y * 0.0175, 0.0)) + out * 0.001
            for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))
        ]
        line = [
            corners[k].lerp(corners[(k + 1) % 4], t) for k in range(4) for t in (0.08, 0.5, 0.92)
        ]
        bright.append(tube(line, 0.0021, 8, closed=True))
    neck = [
        (0.0, 0.196),
        (0.024, 0.196),
        (0.0235, 0.203),
        (0.0165, 0.208),
        (0.0152, 0.213),
        (0.0152, 0.2255),
        (0.0178, 0.2275),
        (0.0184, 0.2305),
        (0.0174, 0.2335),
        (0.0135, 0.2345),
        (0.0, 0.2345),
    ]
    bright.append(lathe(neck, 28))
    eye = Vector((0.0, 0.0, 0.2585))
    bright.append(tube(arc(eye, 0.0052, 0.0, 360.0, 16, plane="XZ")[:-1], 0.0013, 6, closed=True))
    chain = spline(
        [
            eye + Vector((0.004, -0.002, -0.003)),
            Vector((0.0185, -0.0095, 0.2475)),
            Vector((0.0265, -0.0125, 0.2275)),
            Vector((0.0225, -0.009, 0.211)),
            Vector((0.0155, -0.004, 0.2115)),
        ],
        6,
    )
    bright.append(tube(chain, 0.0014, 6))
    mesh(owner, "Bright", join(*bright), 42.0)
    cork = [
        (0.0, 0.232),
        (0.0128, 0.232),
        (0.0138, 0.2435),
        (0.0152, 0.245),
        (0.0156, 0.2505),
        (0.0138, 0.2535),
        (0.0, 0.2542),
    ]
    mesh(owner, "Wood", lathe(cork, 24), 45.0)
    return owner


clear()
stage()
places = (
    (life_jacket, (0.0, 0.0, 0.0)),
    (spring, (0.45, 0.0, 0.0)),
    (anchor, (0.9, 0.0, 0.0)),
    (dumbbell, (1.35, 0.0, 0.0)),
    (boot, (1.8, 0.0, 0.0)),
    (flask, (2.25, 0.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("bonuses")
