"""Her anchors and the crane that handles them, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/anchors/anchors.blend, which tools/export_assets.py
exports as assets/models/anchors.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/anchors.py

stowed_anchor: a stockless anchor of 1912 housed in its hawse: the hawse pipe's bolster and lip round a
dark hole in her plating, and drawn up out of it the anchor's shank, lying against her side, its cast
crown and the two flukes either side of it at its foot, ribbed down their palms. Made for the steamer's
(SHANK 1.0 long, ARMS 0.75 across, the hawse HAWSE 0.16 round, the anchor OFF 0.06 off her plating); the
game sets it down scaled to her draft. Its pivot is the hawse's centre on her plating; it stands out of
her toward -Y, the way a part stands out of a wall, and hangs down -Z.

anchor_crane: the crane abaft a liner's stem, after her builders' profile: a tapered post POST tall on a bed
plate, a jib from its foot out to JIB (out, up) toward -Y, held up from the post's head, its purchase hanging
from it hook and all, and its guy down to the deck at GUY (across, out). A hand winch stands behind the post.
Its pivot is on the deck at the post's middle.

spare_anchor: her centre anchor in its well, after her builders' forecastle: a stockless anchor SPARE long and
ACROSS wide lying flat, its flukes and its shank toward -Y, the well's coaming about it.
Its pivot is on the deck under its crown's middle.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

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
    nut_on,
    part,
    prism,
    rivet,
    save,
    side_prism,
    slab,
    spline,
    stage,
    swept,
    triangles,
    tube,
)

SHANK = 1.0
ARMS = 0.75
HAWSE = 0.16
OFF = 0.06

POST = 4.10
HEEL = (0.42, 0.62)
JIB = (5.25, 5.35)
GUY = (0.70, 8.55)

SPARE = 3.75
ACROSS = 2.20
LIES = 0.13

ROUND = [2.0 * math.pi * k / 20 for k in range(20)]
OCTAGON = [(-1, -0.4), (-0.6, -1), (0.6, -1), (1, -0.4), (1, 0.4), (0.6, 1), (-0.6, 1), (-1, 0.4)]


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


def sheaves(wide, tall):
    """A purchase's block about its middle: iron cheeks, three sheaves between them, its strop's eye over it."""
    made = []
    for side in range(4):
        x = wide * (side / 3 - 0.5)
        cheek = [(-0.06, -tall / 2), (0.06, -tall / 2), (0.10, 0.0), (0.06, tall / 2)]
        made.append(side_prism([*cheek, (-0.06, tall / 2), (-0.10, 0.0)], 0.014, x, 0.004))
    for gap in range(3):
        x = wide * ((gap + 0.5) / 3 - 0.5)
        made.append(
            move(cylinder(0.088, wide / 3 - 0.02, 20, "X", 0.006), (x - wide / 6 + 0.01, 0.0, 0.0))
        )
    made.append(move(cylinder(0.018, wide + 0.05, 12, "X", 0.003), (-wide / 2 - 0.025, 0.0, 0.0)))
    return join(*made)


def reeved(top, foot, wide):
    """The parts of a purchase from one block to the other."""
    parts = []
    for part_ in range(6):
        across = wide * ((part_ // 2 + 0.5) / 3 - 0.5)
        lift = Vector((across, 0.075 if part_ % 2 else -0.075, 0.0))
        parts.append(tube([top + lift, foot + lift], 0.011, 6))
    return parts


def crane_post():
    """The post on its bed plate, the collar its jib turns on at its foot, the cap its stays hang from."""
    white = [
        slab(-0.46, 0.46, -0.46, 0.46, 0.0, 0.045, 0.008),
        lathe(
            [
                (0.0, 0.04),
                (0.40, 0.04),
                (0.40, 0.075),
                (0.33, 0.12),
                (0.30, 0.24),
                (0.295, 0.50),
                (0.345, 0.52),
                (0.345, 0.70),
                (0.288, 0.72),
                (0.262, 1.40),
                (0.175, POST - 0.14),
                (0.215, POST - 0.12),
                (0.215, POST - 0.03),
                (0.15, POST),
                (0.0, POST + 0.02),
            ],
            36,
        ),
    ]
    for side in (-1, 1):
        lug = [(-0.52, 0.52), (-0.28, 0.50), (-0.28, 0.72), (-0.46, 0.72), (-0.52, 0.66)]
        white.append(side_prism(lug, 0.035, side * 0.155, 0.005))
        eye = [(-0.32, POST - 0.13), (-0.14, POST - 0.15), (-0.14, POST), (-0.29, POST - 0.02)]
        white.append(side_prism(eye, 0.025, side * 0.085, 0.004))
    iron = [move(cylinder(0.032, 0.40, 16, "X", 0.005), (-0.20, -HEEL[0], HEEL[1]))]
    for x in (-0.37, 0.37):
        for y in (-0.37, 0.0, 0.37):
            iron.append(nut_on((x, y, 0.045), 0.055, 0.03))
    return white, iron


def hand_winch():
    """The winch behind the post its purchase is hauled by: a barrel turned with wire between two cheeks."""
    y, z = 0.50, 0.98
    white, iron = [], []
    for side in (-1, 1):
        cheek = [
            (0.20, 0.72),
            (0.30, 0.70),
            (y + 0.13, z - 0.10),
            (y + 0.13, z + 0.10),
            (0.20, z + 0.24),
        ]
        white.append(side_prism(cheek, 0.03, side * 0.27, 0.005))
    iron.append(move(cylinder(0.105, 0.50, 22, "X", 0.0), (-0.25, y, z)))
    for turn_ in range(15):
        ring = [
            (-0.225 + turn_ * 0.032, y + 0.115 * math.cos(a), z + 0.115 * math.sin(a))
            for a in ROUND
        ]
        iron.append(tube(ring, 0.0145, 6, closed=True))
    iron.append(move(cylinder(0.026, 0.84, 14, "X", 0.004), (-0.42, y, z)))
    # The gear on its barrel, the pinion that drives it, and a crank at either end of its shaft.
    wheel = [(0.0, 0.0), (0.27, 0.0), (0.27, 0.05), (0.235, 0.05), (0.225, 0.018), (0.06, 0.018)]
    wheel += [(0.05, 0.06), (0.0, 0.06)]
    iron.append(move(lathe(wheel, 40, "X"), (0.30, y, z)))
    for tooth in range(40):
        a = 2 * math.pi * tooth / 40
        cog = move(
            slab(0.0, 0.05, -0.011, 0.011, 0.262, 0.288, 0.003), matrix=Matrix.Rotation(a, 4, "X")
        )
        iron.append(move(cog, (0.30, y, z)))
    shaft = (y - 0.05, z + 0.335)
    iron.append(move(cylinder(0.062, 0.055, 16, "X", 0.004), (0.298, *shaft)))
    iron.append(move(cylinder(0.019, 0.92, 12, "X", 0.003), (-0.46, *shaft)))
    for side in (-1, 1):
        x = side * 0.46
        iron.append(
            slab(
                x - 0.012,
                x + 0.012,
                shaft[0] - 0.02,
                shaft[0] + 0.02,
                shaft[1] - 0.33,
                shaft[1] + 0.03,
            )
        )
        grip = (x if side > 0 else x - 0.24, shaft[0], shaft[1] - 0.31)
        iron.append(move(cylinder(0.017, 0.24, 12, "X", 0.004), grip))
        white.append(
            slab(
                side * 0.27 - 0.015,
                side * 0.27 + 0.015,
                y - 0.12,
                y + 0.02,
                z + 0.20,
                z + 0.40,
                0.005,
            )
        )
    return white, iron


def anchor_crane(at):
    owner = part("anchor_crane", at)
    white, iron = crane_post()
    for made, more in zip((white, iron), hand_winch()):
        made.extend(more)
    heel, head = Vector((0.0, -HEEL[0], HEEL[1])), Vector((0.0, -JIB[0], JIB[1]))
    way = (head - heel).normalized()
    shares = (0.0, 0.05, 0.25, 0.5, 0.75, 0.95, 1.0)
    girths = (0.085, 0.10, 0.128, 0.140, 0.120, 0.092, 0.085)
    white.append(swept([heel.lerp(head, share) for share in shares], girths, 20))
    for share in (0.06, 0.94):
        band = heel.lerp(head, share)
        iron.append(tube([band - way * 0.04, band + way * 0.04], 0.112, 20))
    # Its head: the sheave the purchase's hauling part runs over, and the shackle its block hangs by.
    nose = head + way * 0.16
    for side in (-1, 1):
        x = side * 0.062
        white.append(
            tube([head - way * 0.18 + Vector((x, 0, 0)), nose + Vector((x, 0, 0))], 0.022, 8)
        )
    iron.append(move(cylinder(0.125, 0.07, 24, "X", 0.008), nose - Vector((0.035, 0.0, 0.0))))
    iron.append(move(cylinder(0.022, 0.22, 12, "X", 0.003), nose - Vector((0.11, 0.0, 0.0))))
    for side in (-1, 1):
        x = side * 0.085
        iron.append(tube([(x, -0.27, POST - 0.07), nose + Vector((x, 0.0, 0.02))], 0.017, 8))
    hauled = nose + Vector((0.0, 0.02, 0.135))
    iron.append(
        tube(
            [hauled, (0.0, -0.22, POST + 0.10), (0.0, 0.14, POST + 0.06), (0.0, 0.42, 1.09)],
            0.011,
            6,
        )
    )
    iron.append(
        tube(
            [
                (-0.05, 0.0, POST),
                (-0.05, 0.0, POST + 0.13),
                (0.05, 0.0, POST + 0.13),
                (0.05, 0.0, POST),
            ],
            0.016,
            8,
        )
    )
    # The purchase, its hook a hand's height over a man's head.
    upper = Vector((0.0, nose.y - 0.03, nose.z - 0.46))
    lower = Vector((0.0, upper.y, 2.95))
    iron.append(move(sheaves(0.24, 0.30), upper))
    iron.append(move(sheaves(0.24, 0.30), lower))
    iron.append(
        tube([upper + Vector((0.0, 0.0, 0.14)), nose + Vector((0.0, -0.03, -0.10))], 0.022, 8)
    )
    iron.extend(reeved(upper, lower, 0.24))
    eye = lower - Vector((0.0, 0.0, 0.15))
    line = [(0.0, 0.0), (0.0, -0.16), (0.10, -0.29), (0.02, -0.44), (-0.12, -0.42), (-0.17, -0.27)]
    girth = (0.034, 0.034, 0.044, 0.050, 0.038, 0.014)
    hook = spline([eye + Vector((0.0, y, z)) for y, z in line], 4)
    grown = [
        girth[min(k // 4, 5)] + (girth[min(k // 4 + 1, 5)] - girth[min(k // 4, 5)]) * (k % 4) / 4
        for k in range(len(hook))
    ]
    iron.append(swept(hook, grown, 10))
    # Its guy to an eye in the deck, a purchase at its foot.
    foot, tip = Vector((GUY[0], -GUY[1], 0.05)), nose + Vector((0.09, -0.02, 0.0))
    along = (tip - foot).normalized()
    low, high = foot + along * 0.30, foot + along * 2.20
    iron.append(tube([high, tip], 0.012, 6))
    aside = along.cross(Vector((0.0, 1.0, 0.0))).normalized()
    for shift in (-0.03, 0.0, 0.03):
        iron.append(tube([low + aside * shift, high + aside * shift], 0.009, 6))
    for end in (low, high):
        turned = move(
            sheaves(0.10, 0.20),
            matrix=Vector((0.0, 0.0, 1.0)).rotation_difference(along).to_matrix().to_4x4(),
        )
        iron.append(move(turned, end))
    iron.append(tube([foot, low], 0.014, 8))
    iron.append(slab(foot.x - 0.10, foot.x + 0.10, foot.y - 0.10, foot.y + 0.10, 0.0, 0.02, 0.004))
    iron.append(
        tube(
            [foot + Vector((0.045 * math.cos(a), 0.0, 0.045 * math.sin(a))) for a in ROUND],
            0.013,
            8,
            closed=True,
        )
    )
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def spare_fluke(side):
    """A fluke lying flat: out of the crown's end, broad at its palm, drawn to its bill."""
    rows = []
    for along, half, thick in (
        (-0.05, 0.17, 0.12),
        (0.20, 0.215, 0.115),
        (0.50, 0.235, 0.10),
        (0.90, 0.215, 0.085),
        (1.25, 0.165, 0.07),
        (1.52, 0.10, 0.055),
        (1.68, 0.045, 0.04),
        (1.72, 0.015, 0.025),
    ):
        x = side * (ACROSS / 2 - 0.27 - 0.03 * along)
        rows.append([(x + a * half, -along, LIES + b * thick) for a, b in OCTAGON])
    return loft(rows)


def spare_anchor(at):
    owner = part("spare_anchor", at)
    iron = [spare_fluke(side) for side in (-1, 1)]
    # The crown, a cast bar swelling to its middle, a tripping palm at each end of it.
    crown = []
    for share in (-1.0, -0.94, -0.6, -0.3, -0.14, 0.0, 0.14, 0.3, 0.6, 0.94, 1.0):
        swell = 0.235 - 0.055 * abs(share) - (0.05 if abs(share) == 1.0 else 0.0)
        ring = [2 * math.pi * k / 18 for k in range(18)]
        crown.append(
            [
                (share * ACROSS / 2, 0.04 + swell * math.cos(a), LIES + swell * 0.92 * math.sin(a))
                for a in ring
            ]
        )
    iron.append(loft(crown))
    for side in (-1, 1):
        x = side * (ACROSS / 2 - 0.04)
        iron.append(slab(x - 0.05, x + 0.05, -0.20, 0.30, LIES - 0.12, LIES + 0.20, 0.02))
        iron.append(
            move(cylinder(0.075, 0.07, 16, "X", 0.008), (side * 0.30 - 0.035, 0.04, LIES + 0.18))
        )
    shank = []
    for along, wide, deep in (
        (0.0, 0.23, 0.17),
        (0.25, 0.20, 0.155),
        (1.6, 0.16, 0.135),
        (3.2, 0.145, 0.125),
        (3.45, 0.165, 0.13),
    ):
        shank.append([(a * wide, -along, LIES + b * deep) for a, b in OCTAGON])
    iron.append(loft(shank))
    # The shackle at its head, lying over toward the stem.
    bow = [
        (-0.20, -3.32, LIES),
        (-0.215, -3.52, LIES),
        (-0.14, -3.72, LIES),
        (0.0, -SPARE - 0.05, LIES),
    ]
    bow += [(-x, y, z) for x, y, z in bow[-2::-1]]
    iron.append(tube(spline(bow, 4), 0.045, 12))
    iron.append(move(cylinder(0.05, 0.50, 16, "X", 0.006), (-0.25, -3.32, LIES)))
    # The well: its coaming's outline about the anchor, drawing in toward the stem.
    line = [(1.32, 0.42), (1.32, -1.35), (0.40, -SPARE - 0.28)]
    rim = [Vector((x, y, 0.0)) for x, y in line] + [Vector((-x, y, 0.0)) for x, y in line[::-1]]
    rows, up = [], Vector((0.0, 0.0, 0.09))
    for index in [*range(len(rim)), 0]:
        ways = [rim[index] - rim[index - 1], rim[(index + 1) % len(rim)] - rim[index]]
        before, after = [Vector((-way.y, way.x, 0.0)).normalized() for way in ways]
        aside = (before + after) * (0.035 / (1.0 + before.dot(after)))
        corner = rim[index]
        rows.append([corner - aside, corner + aside, corner + aside + up, corner - aside + up])
    iron.append(loft(rows, first=False, last=False))
    # Its floor, a step under the coaming: a body stands on it.
    iron.append(move(prism([(p.x, p.y) for p in rim], 0.004, "Z"), (0.0, 0.0, 0.0605)))
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


clear()
stage()
places = (
    (stowed_anchor, (0.0, 0.0, 1.5)),
    (anchor_crane, (4.0, 4.0, 0.0)),
    (spare_anchor, (8.0, 3.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("anchors")
