"""What a mast of hers carries, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/masts/masts.blend, which tools/export_assets.py
exports as assets/models/masts.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/masts.py

The mast itself is her data's cylinder, drawn from it; these dress it, each made for a mast RADIUS round
and set down for any other mast scaled across to its radius.

mast_crosstree: near the head: two trestle trees bolted either side on their cheeks, two crosstrees laid
athwart over them fore and aft of the mast, an iron strap over each pair of ends with its shrouds' eyes,
an iron brace up to each arm from under it, and the mast's hoops over and under it all. Its pivot is on
the mast's axis at the trestle trees' foot; its arms lie along X (athwart), REACH past the mast's side;
nothing of it rises more than RISE over its pivot or drops more than DROP.

masthead_light: the steaming light on the mast's fore face under the crosstree: a shelf on two knees, a
brass lantern round its ribbed lens, caged, under a hood and its chimney. Its pivot is on the mast's face
at its shelf's foot; it stands out of the mast toward -Y, its lens's middle LENS_OUT out and LENS_UP up.

mast_cleat: a belaying cleat on the mast's face over its foot, a halyard made fast on it. Its pivot is on
the face, standing out toward -Y, its horns along Z.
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
    join,
    lathe,
    loft,
    mesh,
    move,
    nut_on,
    part,
    prism,
    rounded,
    save,
    side_prism,
    slab,
    spline,
    stage,
    strand,
    swept,
    triangles,
    tube,
)

RADIUS = 0.2
REACH = 1.1
RISE = 0.36
DROP = 0.6

LENS_OUT = 0.15
LENS_UP = 0.13
LENS_RADIUS = 0.1


def hoop(z, tall, thick):
    """An iron hoop shrunk on the mast, its edges eased."""
    r = RADIUS
    line = [
        (r - 0.005, z),
        (r + thick * 0.7, z),
        (r + thick, z + 0.006),
        (r + thick, z + tall - 0.006),
        (r + thick * 0.7, z + tall),
        (r - 0.005, z + tall),
    ]
    return lathe(line, 40)


def mast_crosstree(at):
    owner = part("mast_crosstree", at)
    wood, iron = [], []
    long, deep, thick = RADIUS + 0.28, 0.14, 0.08
    for side in (-1.0, 1.0):
        # A trestle tree, its ends cut away under, and the cheek that carries it down the mast's side.
        x = side * (RADIUS - 0.01 + thick * 0.5)
        ends = [
            (-long, deep),
            (-long, 0.06),
            (-long + 0.09, 0.0),
            (long - 0.09, 0.0),
            (long, 0.06),
            (long, deep),
        ]
        wood.append(side_prism(ends, thick, x, 0.007))
        cheek = [
            (-0.11, 0.005),
            (-0.095, -0.16),
            (-0.04, -0.3),
            (0.04, -0.3),
            (0.095, -0.16),
            (0.11, 0.005),
        ]
        wood.append(side_prism(cheek, 0.05, side * (RADIUS + 0.013), 0.006))
        for y in (-long + 0.08, -0.07, 0.07, long - 0.08):
            iron.append(
                nut_on(
                    (x + side * thick * 0.5, y, deep * 0.55),
                    0.034,
                    0.012,
                    "X" if side > 0 else "-X",
                )
            )
        for z in (-0.09, -0.21):
            iron.append(
                nut_on((side * (RADIUS + 0.038), 0.0, z), 0.034, 0.012, "X" if side > 0 else "-X")
            )
    # The crosstrees over them, thinning to their ends.
    spar, half, off = 0.11, RADIUS + REACH - 0.03, RADIUS + 0.12
    for y in (-off, off):
        rows = []
        for x, wide, low in (
            (-half, 0.036, 0.034),
            (-half * 0.55, 0.05, 0.01),
            (-0.32, 0.055, 0.0),
            (0.32, 0.055, 0.0),
            (half * 0.55, 0.05, 0.01),
            (half, 0.036, 0.034),
        ):
            c, top, foot = 0.009, deep + spar, deep + low
            rows.append(
                [
                    (x, y - wide + c, foot),
                    (x, y + wide - c, foot),
                    (x, y + wide, foot + c),
                    (x, y + wide, top - c),
                    (x, y + wide - c, top),
                    (x, y - wide + c, top),
                    (x, y - wide, top - c),
                    (x, y - wide, foot + c),
                ]
            )
        wood.append(loft(rows))
        for side in (-1.0, 1.0):
            iron.append(nut_on((side * (RADIUS + 0.03), y, deep + spar), 0.036, 0.013))
    end = RADIUS + REACH
    for side in (-1.0, 1.0):
        # The strap that ties each pair of ends, an eye bolt through it at either.
        x = side * (end - 0.03)
        iron.append(
            slab(
                x - 0.03,
                x + 0.03,
                -off - 0.05,
                off + 0.05,
                deep + spar - 0.004,
                deep + spar + 0.01,
                0.003,
            )
        )
        iron.append(
            slab(x - 0.03, x + 0.03, -off - 0.05, off + 0.05, deep + 0.018, deep + 0.032, 0.003)
        )
        for y in (-off, off):
            for edge in (-0.046, 0.046):
                iron.append(
                    slab(
                        x - 0.03,
                        x + 0.03,
                        y + edge - 0.006,
                        y + edge + 0.006,
                        deep + 0.02,
                        deep + spar + 0.004,
                        0.002,
                    )
                )
            iron.append(nut_on((x, y, deep + spar + 0.01), 0.03, 0.01))
            ring = [
                (x, y + 0.026 * math.cos(a), deep - 0.02 + 0.026 * math.sin(a))
                for a in (2 * math.pi * k / 14 for k in range(14))
            ]
            iron.append(tube(ring, 0.0085, 6, closed=True))
        # The brace up to the arms' tie, forged flat at each end where it is bolted.
        foot, head = (
            Vector((side * (RADIUS + 0.03), 0.0, -DROP + 0.035)),
            Vector((side * (end - 0.25), 0.0, deep - 0.012)),
        )
        line = [foot, foot.lerp(head, 0.06), foot.lerp(head, 0.5), foot.lerp(head, 0.94), head]
        iron.append(swept(line, [0.027, 0.017, 0.0195, 0.017, 0.027], 12))
        iron.append(
            slab(
                *sorted((side * (end - 0.29), side * (end - 0.21))),
                -off,
                off,
                deep - 0.012,
                deep + 0.004,
                0.003,
            )
        )
        iron.append(
            slab(
                *sorted((side * RADIUS, side * (RADIUS + 0.056))),
                -0.012,
                0.012,
                -DROP + 0.004,
                -DROP + 0.066,
                0.004,
            )
        )
    iron.append(hoop(0.29, 0.07, 0.022))
    iron.append(hoop(-DROP, 0.07, 0.02))
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Iron", join(*iron), 42.0)
    return owner


def masthead_light(at):
    owner = part("masthead_light", at)
    iron, brass = [], []
    iron.append(
        move(
            prism(rounded(-0.12, -0.26, 0.12, 0.0, 0.05, 5), 0.02, "Z", 0.004, 1), (0.0, 0.0, 0.01)
        )
    )
    iron.append(slab(-0.1, 0.1, -0.012, 0.0, -0.14, 0.24, 0.004))
    for x in (-0.075, 0.075):
        knee = [
            (0.0, 0.0),
            (0.0, -0.12),
            (-0.03, -0.114),
            (-0.09, -0.07),
            (-0.17, -0.022),
            (-0.2, 0.0),
        ]
        iron.append(side_prism(knee, 0.012, x, 0.002))
    for x in (-0.07, 0.07):
        for z in (-0.105, 0.205):
            iron.append(nut_on((x, -0.012, z), 0.024, 0.008, "-Y"))
    y, r = -LENS_OUT, LENS_RADIUS
    foot = [
        (r + 0.006, 0.02),
        (r + 0.016, 0.024),
        (r + 0.018, 0.034),
        (r + 0.012, 0.042),
        (r + 0.012, 0.052),
        (r + 0.004, 0.058),
        (0.0, 0.058),
    ]
    hood = [
        (0.0, 0.199),
        (r + 0.002, 0.198),
        (r + 0.021, 0.198),
        (r + 0.024, 0.204),
        (r + 0.02, 0.211),
        (r + 0.004, 0.218),
        (0.082, 0.236),
        (0.056, 0.257),
        (0.041, 0.266),
        (0.036, 0.27),
        (0.036, 0.286),
        (0.05, 0.288),
        (0.052, 0.294),
        (0.043, 0.304),
        (0.026, 0.314),
        (0.01, 0.319),
        (0.0, 0.32),
    ]
    brass += [move(lathe(foot, 32), (0.0, y, 0.0)), move(lathe(hood, 32), (0.0, y, 0.0))]
    for k in range(6):
        angle = 2 * math.pi * k / 6
        spot = (math.cos(angle) * (r + 0.011), y + math.sin(angle) * (r + 0.011))
        brass.append(tube([(*spot, 0.04), (*spot, 0.206)], 0.0042, 8))
    ring = [
        ((r + 0.012) * math.cos(a), y + (r + 0.012) * math.sin(a), LENS_UP - 0.002)
        for a in (2 * math.pi * k / 32 for k in range(32))
    ]
    brass.append(tube(ring, 0.0042, 6, closed=True))
    # The bail it is carried up by, laid back over its hood.
    bail = spline(
        [
            (-0.07, y, 0.246),
            (-0.066, y + 0.012, 0.29),
            (-0.034, y + 0.024, 0.326),
            (0.0, y + 0.028, 0.335),
            (0.034, y + 0.024, 0.326),
            (0.066, y + 0.012, 0.29),
            (0.07, y, 0.246),
        ],
        3,
    )
    brass.append(tube(bail, 0.0035, 6))
    # The lens, a drum cut in rings about its bull's eye.
    lens = [(r * 0.8, LENS_UP - 0.074)]
    for k in range(7):
        z = LENS_UP - 0.07 + 0.02 * k
        belly = 0.004 if k == 3 else 0.0
        lens += [
            (r * 0.93, z),
            (r * 0.985 + belly, z + 0.006),
            (r * 0.985 + belly, z + 0.014),
            (r * 0.93, z + 0.0195),
        ]
    lens.append((r * 0.8, LENS_UP + 0.074))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 42.0)
    mesh(owner, "Glow", move(lathe(lens, 32), (0.0, y, 0.0)), 60.0)
    return owner


def mast_cleat(at):
    owner = part("mast_cleat", at)
    horn, out = 0.15, 0.075
    iron = [
        move(
            prism(rounded(-0.032, -0.062, 0.032, 0.062, 0.012, 4), 0.012, "Y", 0.003, 1),
            (0.0, -0.004, 0.0),
        )
    ]
    rows = []
    for y, wide, tall in (
        (-0.004, 0.024, 0.047),
        (-0.018, 0.018, 0.034),
        (-0.04, 0.0155, 0.031),
        (-out + 0.008, 0.017, 0.042),
    ):
        rows.append(
            [
                (wide * math.cos(a), y, tall * math.sin(a))
                for a in (2 * math.pi * k / 16 for k in range(16))
            ]
        )
    iron.append(loft(rows))
    line = [
        (0.0, -out + 0.016, -horn),
        (0.0, -out + 0.004, -horn * 0.86),
        (0.0, -out - 0.006, -horn * 0.5),
        (0.0, -out - 0.009, 0.0),
        (0.0, -out - 0.006, horn * 0.5),
        (0.0, -out + 0.004, horn * 0.86),
        (0.0, -out + 0.016, horn),
    ]
    iron.append(swept(line, [0.0045, 0.0095, 0.013, 0.0148, 0.013, 0.0095, 0.0045], 12))
    for z in (-0.052, 0.052):
        iron.append(nut_on((0.0, -0.01, z), 0.017, 0.006, "-Y"))
    # The halyard made fast: a round turn at its foot, crossed about the horns, its fall led down.
    rope = 0.007
    bed = [
        (0.026 * math.cos(a), -0.03 - 0.004 * math.sin(a), 0.044 * math.sin(a))
        for a in (2 * math.pi * k / 16 for k in range(16))
    ]
    lines = [strand([*bed, bed[0]], rope, 9.0, 12)]
    for lean in (-1.0, 1.0):
        points = []
        for k in range(21):
            a = 2 * math.pi * k / 20
            # A long loop leant across the cleat, before its horns one way and behind them the other.
            before = lean * math.sin(a)
            y = -out + 0.012 - (0.041 if before > 0.0 else -0.012) * abs(before) ** 0.7
            points.append(
                (lean * (0.026 * math.sin(a) + 0.016 * math.cos(a)), y, 0.088 * math.cos(a))
            )
        lines.append(strand(points, rope, 9.0, 12))
    fall = spline(
        [
            (-0.022, -0.05, 0.08),
            (-0.03, -0.045, 0.02),
            (-0.034, -0.032, -0.06),
            (-0.03, -0.022, -0.15),
        ],
        4,
    )
    lines.append(strand(fall, rope, 9.0, 12))
    mesh(owner, "Iron", join(*iron), 45.0)
    mesh(owner, "Canvas", join(*lines), 65.0)
    return owner


clear()
stage()
places = (
    (mast_crosstree, (0.0, 0.0, 0.0)),
    (masthead_light, (1.0, 0.0, 0.0)),
    (mast_cleat, (2.0, 0.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("masts")
