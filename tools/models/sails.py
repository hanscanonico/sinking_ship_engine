"""What a ship under sail carries aloft, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/sails/sails.blend, which tools/export_assets.py
exports as assets/models/sails.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/sails.py

The game sets each down from her data (`sail_rig`): her masts are her data's cylinders, drawn with her
body; these dress them as a barque's. A part laid along a spar or a line has its pivot at one end and runs
along +X a metre, set down drawn out to its length and across to its thickness, so what is on it is made
narrow along X; its up (+Z) is kept up.

  yard         a square yard, steel painted black, YARD_RADIUS round at its slings and tapered to its
               yardarms, a hoop at each arm, its jackstay along its top, its footrope slung under it on
               stirrups
  furled_sail  a square sail furled on its yard: a bunt of canvas FURL_RADIUS round at its middle, thinning
               to its ends, rolled in folds that run along it, its gaskets passed round it at even spaces;
               centred on its axis, which the game lays on top of the yard
  mast_top     the top at a lower masthead: a platform of boards round the mast, rounded forward and square
               aft, on its trestle and cross trees, an iron rim round it, a rail along its after edge. Its
               pivot is on the mast's axis at the trestle trees' foot; forward is -Y, athwart X; made for a
               mast MAST_RADIUS round
  deadeyes     a shroud's foot: a pair of deadeyes rove with their lanyard, DEADEYE_SPAN long along +X from
               the channel up the shroud, the chain plate's eye under the lower one, the shroud turned in
               round the upper and seized
  channel      the channel a mast's shrouds spread from: a plank on her side on its brackets, a metre along
               +X, CHANNEL_OUT out of it toward -Y, its top at the pivot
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
    save,
    side_prism,
    slab,
    spline,
    stage,
    strand,
    swept,
    timber,
    triangles,
    tube,
)

YARD_RADIUS = 0.1
FURL_RADIUS = 0.16
MAST_RADIUS = 0.2
TOP_HALF = 1.25
TOP_FORE = 1.0
TOP_AFT = 0.7
TOP_FOOT = 0.16
DEADEYE_SPAN = 0.5
CHANNEL_OUT = 0.35

GASKETS = 12


def yard_round(share):
    """The yard's radius at a share of its length: parallel about its slings, fine at its arms."""
    return YARD_RADIUS * (0.55 + 0.45 * math.sin(math.pi * share) ** 0.8)


def yard(at):
    owner = part("yard", at)
    profile = [(0.0, 0.0), (YARD_RADIUS * 0.48, 0.0)]
    profile += [(yard_round(step / 24), 0.0008 + 0.9984 * step / 24) for step in range(25)]
    iron = [lathe([*profile, (YARD_RADIUS * 0.48, 1.0), (0.0, 1.0)], 24, "X")]
    for share in (0.012, 0.055, 0.485, 0.505, 0.935, 0.978):
        r = yard_round(share)
        iron.append(
            lathe(
                [
                    (r - 0.004, share),
                    (r + 0.006, share),
                    (r + 0.0075, share + 0.001),
                    (r + 0.0075, share + 0.009),
                    (r + 0.006, share + 0.01),
                    (r - 0.004, share + 0.01),
                ],
                24,
                "X",
            )
        )
    # The jackstay the sail is bent to, on its studs along the yard's top, a little forward.
    rail = []
    for step in range(25):
        share = 0.03 + 0.94 * step / 24
        out = yard_round(share) + 0.012
        rail.append((share, -out * 0.5, out * 0.866))
        if step % 2 == 0:
            iron.append(
                move(
                    slab(-0.0012, 0.0012, -0.004, 0.004, yard_round(share) - 0.006, out, 0.0),
                    matrix=Matrix.Translation((share, 0.0, 0.0))
                    @ Matrix.Rotation(math.radians(30.0), 4, "X"),
                )
            )
    iron.append(tube(rail, 0.0065, 6))
    # The footrope, slung from near each arm, held up by its stirrups.
    foot, spans, steps = [], 4, 8
    for step in range(spans * steps + 1):
        share = 0.04 + 0.92 * step / (spans * steps)
        dip = (
            0.25
            + 0.36 * math.sin(math.pi * (share - 0.04) / 0.92) ** 0.5
            + 0.09 * math.sin(math.pi * (step % steps) / steps)
        )
        foot.append((share, 0.05, -YARD_RADIUS - (dip if 0 < step < spans * steps else -0.02)))
    iron.append(tube(foot, 0.0115, 7))
    for span in range(1, spans):
        x, y, z = foot[span * steps]
        iron.append(
            slab(
                x - 0.0007, x + 0.0007, y - 0.0085, y + 0.0085, z - 0.004, -yard_round(x) * 0.7, 0.0
            )
        )
    mesh(owner, "Iron", join(*iron), 42.0)
    return owner


def furled_sail(at):
    owner = part("furled_sail", at)
    around, each_bay, rows, bands = 26, 8, [], []
    count = GASKETS * each_bay

    def girth(share):
        swell = 0.33 + 0.67 * math.sin(math.pi * min(1.0, max(0.0, share))) ** 0.6
        return FURL_RADIUS * swell

    for step in range(count + 1):
        share = step / count
        bay = step / each_bay
        held = abs(math.cos(math.pi * bay)) ** 5
        seed = math.floor(bay + 0.5)
        row = []
        for k in range(around):
            angle = 2.0 * math.pi * k / around
            # Rolled folds running along it, wandering from bay to bay, pressed flat under a gasket.
            fold = 0.075 * math.cos(4.0 * angle + 1.3 * math.sin(bay * 1.7) + 0.6 * bay)
            fold += 0.05 * math.cos(7.0 * angle - 0.9 * bay + math.sin(bay * 2.9))
            fold += 0.025 * math.cos(11.0 * angle + 2.1 * math.sin(bay * 1.1))
            slack = 0.05 * math.sin(math.pi * (bay % 1.0)) * math.sin(seed * 2.4 + angle)
            out = girth(share) * (0.94 - 0.13 * held + fold * (1.0 - 0.72 * held) + slack)
            row.append((share, out * 1.1 * math.cos(angle), out * 0.82 * math.sin(angle)))
        rows.append(row)
    canvas = [loft(rows)]
    for index in range(GASKETS + 1):
        share = min(0.992, max(0.008, index / GASKETS))
        for off in (-0.0015, 0.0015):
            r = girth(share) * 0.845
            ring = [
                (
                    share + off + 0.0007 * math.sin(2 * a + index),
                    (r * 1.1 + 0.004) * math.cos(a),
                    (r * 0.82 + 0.004) * math.sin(a),
                )
                for a in (2 * math.pi * k / 16 for k in range(16))
            ]
            loops = []
            for x, y, z in ring:
                far = math.hypot(y, z)
                n = (y / far, z / far)
                loops.append(
                    [
                        (x - 0.0009, y, z),
                        (x - 0.0006, y + n[0] * 0.007, z + n[1] * 0.007),
                        (x + 0.0006, y + n[0] * 0.007, z + n[1] * 0.007),
                        (x + 0.0009, y, z),
                    ]
                )
            bands.append(loft([*loops, loops[0]], first=False, last=False))
    mesh(owner, "Canvas", join(*canvas, *bands), 60.0)
    return owner


def fore_edge(x):
    """How far forward the top's boards reach at x: an ellipse from corner to corner."""
    return -TOP_FORE * math.sqrt(max(0.0, 1.0 - (x / TOP_HALF) ** 2))


def mast_top(at):
    owner = part("mast_top", at)
    wood, iron = [], []
    deck, thick, hole = TOP_FOOT + 0.08, 0.045, MAST_RADIUS + 0.12
    # Its boards laid fore and aft, each cut to the rounded edge, parted about the lubber's hole.
    count = 20
    for index in range(count):
        x0 = -TOP_HALF + 2 * TOP_HALF * index / count + 0.004
        x1 = -TOP_HALF + 2 * TOP_HALF * (index + 1) / count - 0.004
        front = [(x0 + (x1 - x0) * k / 3, fore_edge(x0 + (x1 - x0) * k / 3)) for k in range(4)]
        inside = max(abs(x0), abs(x1)) < hole + 0.02
        spans = (
            [
                [*front, (x1, -hole), (x0, -hole)],
                [(x0, hole), (x1, hole), (x1, TOP_AFT), (x0, TOP_AFT)],
            ]
            if inside
            else [[*front, (x1, TOP_AFT), (x0, TOP_AFT)]]
        )
        for outline in spans:
            board = move(prism(outline, thick, "Z", 0.004, 1), (0.0, 0.0, deck - thick / 2))
            wood.append(timber(board, "Wood", length=1))
    for y in (-hole - 0.02, hole + 0.02):
        wood.append(
            slab(-hole - 0.05, hole + 0.05, y - 0.03, y + 0.03, deck - 0.004, deck + 0.022, 0.005)
        )
    for x in (-hole - 0.02, hole + 0.02):
        wood.append(
            slab(x - 0.03, x + 0.03, -hole + 0.012, hole - 0.012, deck - 0.004, deck + 0.022, 0.005)
        )
    # The rim round its edge, a flat bar standing over the boards.
    edge = (
        [(-TOP_HALF, TOP_AFT)]
        + [
            (TOP_HALF * math.cos(a), TOP_FORE * math.sin(a))
            for a in (math.radians(180.0 + 180.0 * k / 36) for k in range(37))
        ]
        + [(TOP_HALF, TOP_AFT)]
    )
    rows = []
    for index, (x, y) in enumerate(edge):
        before, after = Vector(edge[index - 1]), Vector(edge[(index + 1) % len(edge)])
        ahead = (after - before).normalized()
        out = Vector((ahead.y, -ahead.x))
        if index in (0, len(edge) - 1):
            out = Vector((x, y)).normalized() * 1.15
        rows.append(
            [
                (x + out.x * o, y + out.y * o, z)
                for o, z in (
                    (0.002, deck - 0.056),
                    (0.016, deck - 0.056),
                    (0.019, deck - 0.05),
                    (0.019, deck + 0.018),
                    (0.016, deck + 0.024),
                    (0.002, deck + 0.024),
                )
            ]
        )
    iron.append(loft([*rows, rows[0]], first=False, last=False))
    # Trestle trees fore and aft either side of the mast, cross trees athwart under the boards.
    for side in (-1.0, 1.0):
        x = side * (MAST_RADIUS + 0.05)
        tree = [
            (-TOP_FORE + 0.02, TOP_FOOT),
            (-TOP_FORE + 0.02, 0.1),
            (-TOP_FORE + 0.2, 0.0),
            (TOP_AFT - 0.1, 0.0),
            (TOP_AFT - 0.01, 0.09),
            (TOP_AFT - 0.01, TOP_FOOT),
        ]
        wood.append(side_prism(tree, 0.1, x, 0.008))
        for y in (-0.65, -0.2, 0.35):
            iron.append(nut_on((x + side * 0.05, y, 0.07), 0.034, 0.012, "X" if side > 0 else "-X"))
    for y in (-0.65, -0.2, 0.35):
        half = TOP_HALF * (0.74 if y < -0.5 else 0.97)
        beam = [
            (-half, 0.194),
            (-half, 0.15),
            (-half + 0.28, 0.09),
            (half - 0.28, 0.09),
            (half, 0.15),
            (half, 0.194),
        ]
        wood.append(move(prism(beam, 0.09, "-Y", 0.006, 1), (0.0, y, 0.0)))
    # The futtock plates through its edges, an eye under each for the shrouds beneath it.
    for side in (-1.0, 1.0):
        for y in (0.08, 0.3, 0.52):
            x = side * (TOP_HALF - 0.05)
            iron.append(
                slab(x - 0.007, x + 0.007, y - 0.022, y + 0.022, deck - 0.13, deck + 0.075, 0.003)
            )
            for z in (deck - 0.142, deck + 0.088):
                eye = [
                    (x, y + 0.022 * math.cos(a), z + 0.022 * math.sin(a))
                    for a in (2 * math.pi * k / 12 for k in range(12))
                ]
                iron.append(tube(eye, 0.0075, 6, closed=True))
    # A rail along its after edge on four stanchions, a lower bar between them.
    y = TOP_AFT - 0.04
    for x in (-TOP_HALF + 0.05, -0.4, 0.4, TOP_HALF - 0.05):
        iron.append(
            move(
                lathe(
                    [
                        (0.042, 0.0),
                        (0.042, 0.009),
                        (0.024, 0.016),
                        (0.0175, 0.03),
                        (0.0165, 0.29),
                        (0.024, 0.302),
                        (0.0255, 0.312),
                        (0.024, 0.322),
                        (0.0165, 0.334),
                        (0.0155, 0.6),
                        (0.026, 0.614),
                        (0.0, 0.64),
                    ],
                    16,
                ),
                (x, y, deck),
            )
        )
    iron.append(
        move(
            cylinder(0.022, 2 * TOP_HALF - 0.07, 14, "X", 0.005),
            (-TOP_HALF + 0.035, y, deck + 0.62),
        )
    )
    iron.append(
        move(cylinder(0.011, 2 * TOP_HALF - 0.1, 10, "X", 0.0), (-TOP_HALF + 0.05, y, deck + 0.312))
    )
    r = MAST_RADIUS
    iron.append(
        lathe(
            [
                (r - 0.005, -0.12),
                (r + 0.018, -0.12),
                (r + 0.024, -0.114),
                (r + 0.024, -0.006),
                (r + 0.018, 0.0),
                (r - 0.005, 0.0),
            ],
            40,
        )
    )
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Iron", join(*iron), 42.0)
    return owner


def deadeyes(at):
    owner = part("deadeyes", at)
    wood, iron, rope = [], [], []
    radius, low, high = 0.085, 0.1, 0.38
    block = [
        (0.0, -0.036),
        (0.05, -0.034),
        (0.07, -0.028),
        (0.081, -0.018),
        (0.0805, -0.01),
        (0.0775, 0.0),
        (0.0805, 0.01),
        (0.081, 0.018),
        (0.07, 0.028),
        (0.05, 0.034),
        (0.0, 0.036),
    ]
    for x in (low, high):
        wood.append(move(lathe(block, 28, "Y"), (x, 0.0, 0.0)))
        for angle in (90.0, 210.0, 330.0):
            a = math.radians(angle if x == low else angle + 180.0)
            spot = (x + 0.036 * math.sin(a), 0.0, 0.043 * math.cos(a))
            iron.append(move(cylinder(0.0125, 0.0715, 10, "Y", 0.0, -0.03575), spot))
    # The iron strop round the lower one, down to its chain plate; the shroud turned in round the upper.
    ends = [(low - radius - 0.004, 0.0, 0.0), (0.0, 0.0, 0.0)]
    iron.append(
        tube(
            [
                (low + 0.0885 * math.cos(a), 0.0, 0.0885 * math.sin(a))
                for a in (2 * math.pi * k / 28 for k in range(28))
            ],
            0.0105,
            8,
            closed=True,
        )
    )
    iron.append(swept(ends, [0.017, 0.015], 10))
    turn_in = [
        (high + 0.092 * math.cos(a), 0.0, 0.092 * math.sin(a))
        for a in (math.radians(32.0 + 296.0 * k / 26) for k in range(27))
    ]
    lead = [
        (DEADEYE_SPAN - 0.0045, 0.0, 0.0),
        (high + 0.105, 0.0, 0.012),
        *turn_in,
        (high + 0.098, 0.0, -0.022),
        (DEADEYE_SPAN - 0.012, 0.0, -0.021),
    ]
    iron.append(tube(lead, 0.0095, 8))
    for x in (0.475, 0.482, 0.489):
        band = [
            (x, 0.0145 * math.cos(a), -0.009 + 0.024 * math.sin(a))
            for a in (2 * math.pi * k / 14 for k in range(14))
        ]
        rope.append(tube(band, 0.0038, 5, closed=True))
    # The lanyard rove through their holes, a part from each to each, before and behind.
    for z in (-0.0372, 0.0, 0.0372):
        for face in (-1.0, 1.0):
            near = low + (0.036 if z == 0.0 else -0.018)
            far = high - (0.036 if z == 0.0 else -0.018)
            points = [
                (near, face * 0.02, z),
                (near + 0.022, face * 0.0415, z),
                (low + 0.09, face * 0.03, z * 0.98),
                (high - 0.09, face * 0.03, z * 0.98),
                (far - 0.022, face * 0.0415, z),
                (far, face * 0.02, z),
            ]
            rope.append(strand(spline(points, 2), 0.0085, 10.0, 9))
    mesh(owner, "Wood", join(*wood), 45.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    mesh(owner, "Canvas", join(*rope), 60.0)
    return owner


def channel(at):
    owner = part("channel", at)
    # Two planks and an iron-bound lip, drawn out along her side: nothing on it is made wide along X.
    iron = []
    for y0, y1 in ((-0.165, 0.0), (-0.334, -0.169)):
        iron.append(slab(0.0, 1.0, y0, y1, -0.075, 0.0, 0.004))
    lip = [
        (-0.332, -0.088),
        (-0.345, -0.088),
        (-CHANNEL_OUT, -0.08),
        (-CHANNEL_OUT, -0.008),
        (-0.345, 0.0),
        (-0.332, 0.0),
    ]
    iron.append(side_prism(lip, 1.0, 0.5, 0.0))
    for x in (0.125, 0.375, 0.625, 0.875):
        knee = [
            (0.0, -0.07),
            (-0.31, -0.07),
            (-0.31, -0.09),
            (-0.2, -0.115),
            (-0.07, -0.18),
            (-0.02, -0.27),
            (0.0, -0.28),
        ]
        iron.append(side_prism(knee, 0.012, x, 0.0))
        for y in (-0.28, -0.1):
            iron.append(slab(x - 0.004, x + 0.004, y - 0.013, y + 0.013, -0.001, 0.008, 0.001))
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


clear()
stage()
places = (
    (yard, (0.0, 0.0, 3.0)),
    (furled_sail, (0.0, 0.0, 3.212)),
    (mast_top, (2.5, 0.0, 0.0)),
    (deadeyes, (5.0, 0.0, 0.0)),
    (channel, (5.0, 1.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("sails")
