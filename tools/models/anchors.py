"""Her bower anchors, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/anchors/anchors.blend, which tools/export_assets.py
exports as assets/models/anchors.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/anchors.py

stowed_anchor: a stockless anchor of 1912 housed in its hawse: the hawse pipe's bolster and lip round a
dark hole in her plating, and drawn up out of it the anchor's shank, lying against her side, its cast
crown and the two flukes either side of it at its foot, ribbed down their palms. Made for the steamer's
(SHANK 1.0 long, ARMS 0.75 across, the hawse HAWSE 0.16 round, the anchor OFF 0.06 off her plating); the
game sets it down scaled to her draft. Its pivot is the hawse's centre on her plating; it stands out of
her toward -Y, the way a part stands out of a wall, and hangs down -Z.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    clear,
    cylinder,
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
    triangles,
    tube,
)

SHANK = 1.0
ARMS = 0.75
HAWSE = 0.16
OFF = 0.06


def fluke(side):
    """A fluke: a broad palm drawn to its bill, dished, a rib down its back, rising from the crown."""
    across = (-1.0, -0.72, -0.36, 0.0, 0.36, 0.72, 1.0)
    rows = []
    for height, half, thick in (
        (-0.02, 0.05, 0.05),
        (0.05, 0.078, 0.042),
        (0.09, 0.096, 0.037),
        (0.14, 0.104, 0.032),
        (0.2, 0.1, 0.028),
        (0.25, 0.085, 0.024),
        (0.295, 0.061, 0.021),
        (0.33, 0.035, 0.018),
        (0.352, 0.016, 0.014),
        (0.362, 0.005, 0.01),
    ):
        front = [(half * a, -thick * (0.55 + 0.45 * abs(a) ** 2), height) for a in across]
        back = [
            (
                half * a,
                thick * (0.5 + 0.9 * max(0.0, 1.0 - abs(a) * 2.4)) * (1.0 - 0.45 * abs(a)),
                height,
            )
            for a in reversed(across)
        ]
        rows.append(front + back)
    palm = loft(rows)
    place = Matrix.Translation((side * ARMS * 0.36, -OFF, -SHANK - 0.02))
    lean = Matrix.Rotation(-side * 0.22, 4, "Y") @ Matrix.Rotation(-0.12, 4, "X")
    return move(palm, matrix=place @ lean)


def stowed_anchor(at):
    owner = part("stowed_anchor", at)
    iron = []
    # The bolster riveted to her plating, the pipe's mouth rolled out of it.
    mouth = [
        (HAWSE + 0.078, 0.0),
        (HAWSE + 0.076, 0.009),
        (HAWSE + 0.05, 0.013),
        (HAWSE + 0.042, 0.02),
        (HAWSE + 0.036, 0.036),
        (HAWSE + 0.022, 0.046),
        (HAWSE + 0.002, 0.046),
        (HAWSE - 0.018, 0.034),
        (HAWSE - 0.028, 0.014),
        (HAWSE - 0.03, -0.004),
    ]
    iron.append(lathe(mouth, 48, "-Y"))
    for k in range(16):
        angle = 2 * math.pi * k / 16
        iron.append(
            rivet(
                ((HAWSE + 0.061) * math.cos(angle), -0.0105, (HAWSE + 0.061) * math.sin(angle)),
                0.0095,
            )
        )
    hole = lathe([(0.0, 0.003), (HAWSE, 0.003)], 36, "-Y")
    # The shank: from in the hawse down along her side to the crown, chamfered, waisted.
    rows = []
    for z, wide, deep in (
        (0.02, 0.046, 0.05),
        (-0.06, 0.05, 0.05),
        (-SHANK * 0.45, 0.042, 0.043),
        (-SHANK * 0.8, 0.05, 0.047),
        (-SHANK * 0.92, 0.064, 0.052),
        (-SHANK, 0.066, 0.052),
    ):
        c = 0.3
        rows.append(
            [
                (wide * a, -OFF + deep * b, z)
                for a, b in (
                    (-1, -1 + c),
                    (-1 + c, -1),
                    (1 - c, -1),
                    (1, -1 + c),
                    (1, 1 - c),
                    (1 - c, 1),
                    (-1 + c, 1),
                    (-1, 1 - c),
                )
            ]
        )
    iron.append(loft(rows))
    # The crown: cast round the shank's foot, swelling to its middle, a tripping palm at each end.
    rows = []
    for share in (-1.0, -0.96, -0.72, -0.42, -0.2, 0.0, 0.2, 0.42, 0.72, 0.96, 1.0):
        swell = 1.0 - 0.26 * abs(share) ** 1.6 - (0.16 if abs(share) == 1.0 else 0.0)
        x = share * ARMS * 0.425
        rows.append(
            [
                (
                    x,
                    -OFF + 0.066 * swell * math.cos(a),
                    -SHANK - 0.022 + 0.082 * swell * math.sin(a),
                )
                for a in (2 * math.pi * k / 16 for k in range(16))
            ]
        )
    iron.append(loft(rows))
    for side in (-1.0, 1.0):
        iron.append(
            slab(
                *sorted((side * 0.066, side * 0.094)),
                -OFF - 0.078,
                -OFF + 0.05,
                -SHANK - 0.1,
                -SHANK + 0.05,
                0.008,
            )
        )
        iron.append(fluke(side))
        iron.append(
            move(
                cylinder(0.024, 0.03, 14, "X", 0.004),
                (0.094 if side > 0 else -0.124, -OFF, -SHANK - 0.02),
            )
        )
    # The shackle over the shank's head and its pin, just showing out of the hawse.
    bow = spline(
        [
            (-0.058, -OFF, -0.03),
            (-0.062, -OFF, 0.02),
            (-0.044, -OFF, 0.062),
            (0.0, -OFF, 0.078),
            (0.044, -OFF, 0.062),
            (0.062, -OFF, 0.02),
            (0.058, -OFF, -0.03),
        ],
        3,
    )
    iron.append(tube(bow, 0.0165, 10))
    iron.append(move(cylinder(0.015, 0.16, 12, "X", 0.003), (-0.08, -OFF, -0.03)))
    mesh(owner, "Iron", join(*iron), 45.0)
    mesh(owner, "Dark", hole, 35.0)
    return owner


clear()
stage()
places = ((stowed_anchor, (0.0, 0.0, 1.5)),)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("anchors")
