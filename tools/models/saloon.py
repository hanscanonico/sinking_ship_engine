"""Her saloons laid for dinner and her pictures framed, built in Blender: exec this file in the live
Blender (it reads kit.py beside it), or run it headless, and it writes art/models/saloon/saloon.blend,
which tools/export_assets.py exports as assets/models/saloon.glb.

    blender -b --factory-startup -P tools/models/saloon.py

table_laid    - what stands on a dining table (props.glb's dining_table, in that part's own space, its
                cloth's top at 0.75): four covers of china, silver, a goblet and a mitred napkin
                each, a cruet, and a vase of carnations in the middle
picture_0..7  - a seascape in a gilt frame, 0.30 x 0.24 x 0.02 about its middle as cabins.glb's
                `picture` is, its back the wall's face at Y = 0: one to each cell of the atlas
                assets/textures/paintings (tools/paint_pictures.py)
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
    clear,
    faced,
    join,
    lathe,
    leaf,
    loft,
    mesh,
    moulded,
    move,
    part,
    prism,
    save,
    spline,
    stage,
    swept,
    triangles,
    tube,
)

# The cloth's top on the table, and how far from its middle a plate lies.
TOP = 0.751
PLATE_OFF = 0.36

PICTURES = 8
COLUMNS = 4
ROWS = 2
HALF_WIDE = 0.15
HALF_HIGH = 0.12
# The frame's own width, round the canvas.
FRAME = 0.024


def round_by(bm, degrees):
    return move(bm, matrix=Matrix.Rotation(math.radians(degrees), 4, "Z"))


def plate(radius, rise, segments=28):
    """A plate's section: its foot's ring, its well, its shoulder, its rim rolled at the edge."""
    outline = [
        (0.0, 0.0025),
        (radius * 0.5, 0.0025),
        (radius * 0.52, 0.0),
        (radius * 0.56, 0.0),
        (radius * 0.58, 0.003),
        (radius * 0.66, rise * 0.55),
        (radius * 0.72, rise * 0.72),
        (radius * 0.98, rise * 0.97),
        (radius, rise + 0.0008),
        (radius * 0.99, rise + 0.0026),
        (radius * 0.975, rise + 0.0026),
    ]
    return lathe(
        [
            *outline,
            (radius * 0.72, rise * 0.72 + 0.0028),
            (radius * 0.665, rise * 0.55 + 0.0026),
            (radius * 0.6, 0.0062),
            (0.0, 0.0056),
        ],
        segments,
    )


def bands(radius, rise, segments=28):
    """The gilt on a plate: a broad line at its rim, a fine one at its shoulder."""
    lift = 0.0005
    lines = []
    for r0, r1 in ((0.945, 0.985), (0.735, 0.752)):
        z0, z1 = (rise * (0.72 + (r - 0.72) / 0.255 * 0.25) + 0.0029 + lift for r in (r0, r1))
        lines.append(lathe([(radius * r0, z0), (radius * r1, z1)], segments))
    return join(*lines)


def goblet():
    """A crystal goblet: its stepped foot, its knopped stem, its bowl, hollow."""
    outline = [
        (0.0, 0.0),
        (0.033, 0.0),
        (0.0335, 0.002),
        (0.031, 0.0035),
        (0.02, 0.0055),
        (0.0085, 0.0105),
        (0.005, 0.02),
        (0.0042, 0.034),
        (0.0048, 0.044),
        (0.0088, 0.0475),
        (0.0095, 0.0515),
        (0.0088, 0.0555),
        (0.0048, 0.059),
        (0.0046, 0.068),
        (0.012, 0.0765),
        (0.0186, 0.0822),
        (0.0243, 0.089),
        (0.0288, 0.0968),
        (0.032, 0.1055),
        (0.0338, 0.1145),
        (0.0346, 0.1235),
        (0.0345, 0.1325),
        (0.0335, 0.1415),
        (0.0318, 0.15),
    ]
    return lathe(
        [
            *outline,
            (0.0305, 0.1504),
            (0.033, 0.135),
            (0.0331, 0.12),
            (0.0303, 0.104),
            (0.022, 0.09),
            (0.0, 0.0805),
        ],
        22,
    )


def napkin():
    """A napkin folded to a bishop's mitre: its two peaks stood back to back, its foot tucked round."""
    rows, sides = [], 28
    for z, across, deep, peak in (
        (0.0, 0.043, 0.032, 0.0),
        (0.012, 0.0445, 0.0335, 0.0),
        (0.03, 0.045, 0.031, 0.0),
        (0.05, 0.0425, 0.0265, 0.0),
        (0.072, 0.034, 0.02, 0.006),
        (0.094, 0.0215, 0.0125, 0.01),
        (0.112, 0.0085, 0.0055, 0.009),
        (0.12, 0.002, 0.0015, 0.0),
    ):
        row = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            crease = 0.0012 * math.cos(9 * a) * (1.0 - z / 0.12)
            row.append(
                (
                    (across + crease) * math.cos(a),
                    (deep + crease) * math.sin(a),
                    z - peak * (1.0 - abs(math.sin(a))),
                )
            )
        rows.append(row)
    folds = [loft(rows)]
    for side in (-1, 1):
        # The turned-up cuff, each end tucked in the other.
        cuff = [
            (0.047 * math.cos(a), side * 0.0355 * math.sin(a), 0.017 + 0.0125 * math.cos(a))
            for a in (math.pi * k / 10 for k in range(11))
        ]
        folds.append(swept(cuff, [0.004] + [0.0135] * 9 + [0.004], 6, 0.16))
    return join(*folds)


def piece(line, wides, high, up=(0.0, 0.0, 1.0)):
    """A bit of flat silver along a line in Y and Z: half as wide at each place as given."""
    rows = []
    for (y, z), wide in zip(line, wides):
        rows.append(
            [
                (-wide, y, z),
                (-wide * 0.55, y, z + high),
                (wide * 0.55, y, z + high),
                (wide, y, z),
                (wide * 0.5, y, z - high * 0.4),
                (-wide * 0.5, y, z - high * 0.4),
            ]
        )
    return loft(rows)


HANDLE = (
    (-0.092, 0.0022),
    (-0.089, 0.0024),
    (-0.078, 0.0028),
    (-0.06, 0.0034),
    (-0.03, 0.005),
    (0.0, 0.0072),
)
HANDLE_WIDE = (0.0025, 0.0062, 0.0068, 0.0052, 0.0034, 0.003)


def fork(x):
    """A table fork: its fiddle handle arched to its shoulders, its four tines curved to the cloth."""
    whole = [
        piece(
            [*HANDLE, (0.018, 0.0062), (0.032, 0.0044), (0.05, 0.0034)],
            [*HANDLE_WIDE, 0.0042, 0.0098, 0.0104],
            0.0014,
        )
    ]
    for k in range(4):
        a = -0.0086 + 0.00573 * k
        whole.append(
            tube(
                [
                    (a, 0.048, 0.0038),
                    (a, 0.066, 0.0036),
                    (a, 0.084, 0.0054),
                    (a * 0.96, 0.092, 0.0068),
                ],
                0.0013,
                5,
            )
        )
    return move(join(*whole), (x, 0.0, 0.0))


def spoon(x):
    """A soup spoon, its bowl up."""
    handle = piece(
        [*HANDLE, (0.02, 0.0066), (0.034, 0.0044)], [*HANDLE_WIDE, 0.0034, 0.005], 0.0014
    )
    rows = []
    for share, lift in (
        (1.0, 0.0062),
        (1.03, 0.0066),
        (0.98, 0.0074),
        (0.8, 0.0044),
        (0.45, 0.0024),
        (0.02, 0.0018),
    ):
        rows.append(
            [
                (0.0165 * share * math.cos(a), 0.058 + 0.0255 * share * math.sin(a), lift)
                for a in (2 * math.pi * k / 18 for k in range(14))
            ]
        )
    under = [
        [
            (0.0165 * share * math.cos(a), 0.058 + 0.0255 * share * math.sin(a), lift)
            for a in (2 * math.pi * k / 18 for k in range(14))
        ]
        for share, lift in ((0.02, 0.0004), (0.5, 0.001), (0.85, 0.0034))
    ]
    return move(join(handle, loft([*under, *rows])), (x, 0.0, 0.0))


def knife(x):
    """A table knife: a swelled handle, its bolster, its blade rounded at the point."""
    handle = piece(
        [
            (-0.095, 0.004),
            (-0.092, 0.004),
            (-0.07, 0.0042),
            (-0.03, 0.0042),
            (-0.008, 0.004),
            (-0.004, 0.004),
            (0.002, 0.004),
        ],
        [0.003, 0.0066, 0.0068, 0.0056, 0.0052, 0.0072, 0.0068],
        0.0036,
    )
    edge = [
        (-0.0062, 0.0),
        (0.0066, 0.0),
        (0.0078, 0.03),
        (0.0078, 0.07),
        (0.0062, 0.09),
        (0.002, 0.0995),
        (-0.003, 0.101),
        (-0.0056, 0.097),
        (-0.0062, 0.08),
    ]
    return move(
        join(handle, move(prism(edge, 0.0014, "Z", 0.0004, 1), (0.0, 0.0, 0.0044))), (x, 0.0, 0.0)
    )


def carnation(place, size, turn_, lean):
    """A carnation's head: its calyx is the stem's; four ruffs of petals, each frilled at its edge."""
    bits = []
    for tier, (r, z, dish) in enumerate(
        (
            (0.021, 0.0, -0.002),
            (0.0185, 0.004, 0.003),
            (0.0135, 0.0075, 0.0065),
            (0.0075, 0.0105, 0.0085),
        )
    ):
        points = 20 - 3 * tier
        inner = [
            (0.0025 * math.cos(a), 0.0025 * math.sin(a), z - 0.002)
            for a in (2 * math.pi * k / points for k in range(points))
        ]
        middle, edge = [], []
        for k in range(points):
            a = 2 * math.pi * (k + 0.4 * tier) / points
            frill = 1.0 + (0.1 if k % 2 else -0.06)
            middle.append((r * 0.62 * math.cos(a), r * 0.62 * math.sin(a), z + dish * 0.45))
            edge.append(
                (
                    r * frill * math.cos(a),
                    r * frill * math.sin(a),
                    z + dish + (0.0022 if k % 2 else -0.0016),
                )
            )
        low = [(x, y, zz - 0.0008) for x, y, zz in edge]
        bits.append(
            loft(
                [
                    [(x, y, zz - 0.0016) for x, y, zz in inner],
                    [(x, y, zz - 0.0014) for x, y, zz in middle],
                    low,
                    edge,
                    middle,
                    inner,
                ]
            )
        )
    head = move(join(*bits), matrix=Matrix.Diagonal((size, size, size, 1.0)))
    return move(
        head,
        matrix=Matrix.Translation(place)
        @ Matrix.Rotation(turn_, 4, "Z")
        @ Matrix.Rotation(lean, 4, "Y"),
    )


def table_laid(at):
    """Four covers, a cruet and a vase of carnations on a dining table's cloth."""
    owner = part("table_laid", at)
    china, gilt, silver, linen, crystal = [], [], [], [], []
    for side in range(4):
        turn_ = side * 90

        def put(bm, x, y, bag, turn_=turn_):
            bag.append(round_by(move(bm, (x, y, TOP)), turn_))

        put(plate(0.12, 0.018), 0.0, -PLATE_OFF, china)
        put(bands(0.12, 0.018), 0.0, -PLATE_OFF, gilt)
        put(plate(0.065, 0.01, 20), -0.205, -PLATE_OFF + 0.065, china)
        put(bands(0.065, 0.01, 20), -0.205, -PLATE_OFF + 0.065, gilt)
        put(move(napkin(), (0.0, 0.0, 0.0062)), 0.0, -PLATE_OFF, linen)
        put(fork(-0.143), 0.0, -PLATE_OFF, silver)
        put(knife(0.139), 0.0, -PLATE_OFF, silver)
        put(spoon(0.166), 0.0, -PLATE_OFF, silver)
        put(goblet(), 0.15, -PLATE_OFF + 0.16, crystal)
    vase = [
        (0.0, 0.0),
        (0.0345, 0.0),
        (0.035, 0.0025),
        (0.032, 0.005),
        (0.0225, 0.0095),
        (0.0125, 0.018),
        (0.0105, 0.025),
        (0.014, 0.036),
        (0.02, 0.055),
        (0.021, 0.072),
        (0.017, 0.092),
        (0.0135, 0.11),
        (0.0145, 0.122),
        (0.021, 0.134),
        (0.0255, 0.1385),
        (0.025, 0.14),
        (0.0195, 0.1355),
        (0.013, 0.122),
        (0.0, 0.118),
    ]
    silver.append(move(lathe(vase, 20), (0.0, 0.0, TOP)))
    for x, y in ((0.085, 0.052), (0.108, 0.012)):
        # The cruet: a salt and a pepper caster beside the vase.
        caster = [
            (0.0, 0.0),
            (0.0135, 0.0),
            (0.014, 0.002),
            (0.0095, 0.006),
            (0.009, 0.01),
            (0.0135, 0.018),
            (0.0145, 0.03),
            (0.0115, 0.042),
            (0.0095, 0.046),
            (0.0105, 0.048),
            (0.0105, 0.051),
            (0.0085, 0.056),
            (0.0045, 0.0605),
            (0.0028, 0.0615),
            (0.0036, 0.0645),
            (0.0, 0.0665),
        ]
        silver.append(move(lathe(caster, 12), (x, y, TOP)))
    stems, reds, whites = [], [], []
    for index in range(11):
        around = index * 2.39996
        out = 0.016 + 0.0165 * math.sqrt(index)
        high = 0.236 - out * 0.95 + 0.01 * (index % 3) - (0.004 if index % 3 == 2 else 0.0)
        c, s = math.cos(around), math.sin(around)
        head = Vector((c * out, s * out, TOP + high - 0.006))
        line = spline(
            [
                (c * 0.004, s * 0.004, TOP + 0.12),
                (c * out * 0.45, s * out * 0.45, TOP + 0.12 + (high - 0.12) * 0.55),
                head - Vector((c * 0.004, s * 0.004, 0.014)),
                head,
            ],
            2,
        )
        stems.append(swept(line, [0.0014, 0.0014, 0.0014, 0.0016, 0.0044, 0.005, 0.0036], 6))
        (whites if index % 3 == 1 else reds).append(
            carnation(head, 1.0 - 0.06 * (index % 3), around, 0.45 * out / 0.06)
        )
    for index in range(9):
        around = index * 0.7 + 0.4
        c, s = math.cos(around), math.sin(around)
        reach = 0.066 + 0.012 * (index % 3)
        blade = spline(
            [
                (c * 0.006, s * 0.006, TOP + 0.125),
                (c * reach * 0.45, s * reach * 0.45, TOP + 0.168 + 0.008 * (index % 2)),
                (c * reach * 0.8, s * reach * 0.8, TOP + 0.176),
                (c * reach, s * reach, TOP + 0.158),
            ],
            2,
        )
        stems.append(
            leaf(
                blade,
                [0.0012, 0.003, 0.0042, 0.0044, 0.0036, 0.0022, 0.0004],
                (c * 0.2, s * 0.2, 1.0),
                0.0008,
            )
        )
    mesh(owner, "White", join(*china), 42.0)
    mesh(owner, "Brass", join(*gilt), 40.0)
    mesh(owner, "Silver", join(*silver), 42.0)
    mesh(owner, "Clear", join(*crystal), 42.0)
    mesh(owner, "Linen", join(*linen, *whites), 40.0)
    mesh(owner, "Baize", join(*stems), 45.0)
    mesh(owner, "Upholstery", join(*reds), 40.0)
    return owner


def frame():
    """A gilt frame, mitred: its section (in from the edge, out from the wall) run round, a row of beads
    along its sight edge, a carved leaf over each corner."""
    section = [
        (0.0, 0.0),
        (0.0, 0.009),
        (0.0012, 0.0115),
        (0.0032, 0.0128),
        (0.0045, 0.0158),
        (0.007, 0.0186),
        (0.01, 0.0196),
        (0.0125, 0.0184),
        (0.0142, 0.0152),
        (0.0165, 0.013),
        (0.0195, 0.0122),
        (0.0208, 0.0098),
        (0.0232, 0.0092),
        (FRAME, 0.0078),
        (FRAME, 0.004),
    ]
    bits = [moulded(-HALF_WIDE, HALF_WIDE, -HALF_HIGH, HALF_HIGH, section)]
    into = 0.0181
    for x0, z0, x1, z1, count in (
        (-1, -1, 1, -1, 22),
        (1, -1, 1, 1, 17),
        (1, 1, -1, 1, 22),
        (-1, 1, -1, -1, 17),
    ):
        a = Vector((x0 * (HALF_WIDE - into), -0.0126, z0 * (HALF_HIGH - into)))
        b = Vector((x1 * (HALF_WIDE - into), -0.0126, z1 * (HALF_HIGH - into)))
        for k in range(count):
            bits.append(
                move(
                    lathe([(0.0022, 0.0), (0.0016, 0.0014), (0.0, 0.002)], 6, "-Y"),
                    a.lerp(b, (k + 0.5) / count),
                )
            )
    for sx in (-1, 1):
        for sz in (-1, 1):
            corner = Vector((sx * (HALF_WIDE - 0.0095), -0.0172, sz * (HALF_HIGH - 0.0095)))
            for way, long in (
                ((-sx, 0.0), 0.036),
                ((0.0, -sz), 0.036),
                ((-sx * 0.7, -sz * 0.7), 0.019),
            ):
                ahead = Vector((way[0], 0.0, way[1]))
                line = [
                    corner - ahead * 0.004,
                    corner + ahead * long * 0.35 + Vector((0.0, -0.002, 0.0)),
                    corner + ahead * long * 0.75 + Vector((0.0, -0.0018, 0.0)),
                    corner + ahead * long + Vector((0.0, 0.0004, 0.0)),
                ]
                bits.append(leaf(line, [0.003, 0.0075, 0.0055, 0.0006], (0.0, -1.0, 0.0), 0.0016))
            bits.append(
                move(lathe([(0.005, 0.0), (0.0042, 0.0018), (0.0, 0.0028)], 10, "-Y"), corner)
            )
    return join(*bits)


def picture(index, at):
    """A seascape in its frame: the atlas's cell of its number."""
    owner = part("picture_%d" % index, at)
    mesh(owner, "Brass", frame(), 35.0)
    wide, high = HALF_WIDE - FRAME + 0.001, HALF_HIGH - FRAME + 0.001
    bm = bmesh.new()
    layer = bm.loops.layers.uv.verify()
    corners = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    face = bm.faces.new([bm.verts.new((x * wide, -0.005, z * high)) for x, z in corners])
    column, row = index % COLUMNS, index // COLUMNS
    for loop_, (x, z) in zip(face.loops, corners):
        # A hair inside its cell, so a smaller copy takes nothing of its neighbour.
        u, v = 0.5 + x * 0.485, 0.5 + z * 0.485
        loop_[layer].uv = ((column + u) / COLUMNS, 1.0 - (row + 1.0 - v) / ROWS)
    mesh(owner, "Painting", faced(bm, lambda _: Vector((0.0, -1.0, 0.0))), 40.0, uv=False)
    return owner


def picture_of(index):
    return lambda at: picture(index, at)


clear()
stage()
places = (
    (table_laid, (0.0, 0.0, 0.0)),
    (picture_of(0), (1.5, 0.0, 0.0)),
    (picture_of(1), (2.0, 0.0, 0.0)),
    (picture_of(2), (2.5, 0.0, 0.0)),
    (picture_of(3), (3.0, 0.0, 0.0)),
    (picture_of(4), (3.5, 0.0, 0.0)),
    (picture_of(5), (4.0, 0.0, 0.0)),
    (picture_of(6), (4.5, 0.0, 0.0)),
    (picture_of(7), (5.0, 0.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("saloon")
