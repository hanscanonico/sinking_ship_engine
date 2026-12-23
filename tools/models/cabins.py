"""The fittings of her cabins' walls, built in Blender: exec this file in the live Blender (it reads
kit.py beside it), or run it headless, and it writes art/models/cabins/cabins.blend, which
tools/export_assets.py exports as assets/models/cabins.glb. Carried over from the Unity repo and made
again here (ADR 0328).

    blender -b --factory-startup -P tools/models/cabins.py

Each part stands flat on a wall of a room people sleep in, or hangs over a head's height there
(`cabin_fittings` says where). A part on a wall has the wall's face as Y = 0 and stands out of it
toward -Y, its pivot on the floor under its middle unless said; under a head's height nothing stands
more than FLAT out of the wall, so a body is never held off a wall by what hangs on it. Sizes: W
across X, H up Z, D out of the wall.

  washstand      a tip-up lavatory: a mahogany cabinet, its marble top and its basin folded up behind
                 a fielded front, a glass shelf and a mirror over it in a moulded frame and a towel on
                 a brass rail at +X (0.8 wide from -0.3 to 0.5, 0.25 to 1.78 high, 0.1 out)
  locker         a tall wardrobe of two panelled doors, louvred at the top, a cornice over them, brass
                 knobs (0.62 wide, 1.9 high, 0.12 out)
  curtains       curtains drawn back either side of a porthole on rings along a brass rod, its pivot at
                 the glass's middle: made for a port GLASS across (0.76 wide, 0.05 out)
  door_curtain   a curtain on rings along a brass rod under a doorway's head, drawn to the jamb at X = 0
                 and tied back; it hangs in the wall's thickness, seen from both sides, its pivot on the
                 sill at that jamb: made for a doorway DOOR wide and DOOR_HIGH high
  coat           a greatcoat on a brass hook (0.5 wide, 0.98 to 1.78 high, 0.1 out); the game hangs the
                 furnishings' `greatcoat` in its place (ADR 0239)
  luggage_rack   a shelf on brass brackets over a head's height, a strapped suitcase and a rolled
                 rug on it (1.1 wide, 1.88 to 2.26 high, 0.28 out)
  picture        a framed seascape, a steamer on its horizon, its pivot at its middle (0.3 wide, 0.23
                 high, 0.02 out); the game hangs the saloon kit's pictures in its place (ADR 0173)
  folded_berth   a berth folded up flat against its wall: its varnished underside in two panels on
                 brass hinges, its bedding showing over its top, two straps, a chain at each end to
                 the wall (1.9 wide, 0.41 to 1.66 high, 0.1 out)
  berth_chain    a chain a hung berth hangs by, from its pivot up 1 m along Z; drawn out to its
                 deckhead
  berth_post     a post an upper berth stands on at its outer corners, square POST, from its pivot up
                 1 m; drawn out to the berth over it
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
    cushion,
    cylinder,
    fielded,
    join,
    knob,
    lathe,
    loft,
    loop,
    mesh,
    moulded,
    move,
    part,
    prism,
    ringed,
    save,
    slab,
    stage,
    suitcase,
    triangles,
    tube,
)

GLASS = 0.32
FLAT = 0.12
POST = 0.05
# The doorway a door curtain is made for (door_fittings).
DOOR, DOOR_HIGH = 1.1, 2.1


def framed_door(x0, x1, z0, z1, back, face, stile, lights):
    """A framed door from depth back out to face: stiles, a rail either side of each light, and a
    fielded panel in each light of (z0, z1)."""
    made = [slab(x0, x0 + stile, face, back, z0, z1), slab(x1 - stile, x1, face, back, z0, z1)]
    edges = [z0, *[z for light in lights for z in light], z1]
    for low, high in zip(edges[::2], edges[1::2]):
        made.append(slab(x0 + stile, x1 - stile, face, back, low, high))
    for low, high in lights:
        made.append(fielded(x0 + stile - 0.001, x1 - stile + 0.001, low, high, back + 0.001))
    return made


def washstand(at):
    owner = part("washstand", at)
    wood = [slab(-0.29, 0.29, -0.08, 0.0, 0.29, 1.06)]
    # A plinth and a moulding under the marble, stiles at its corners.
    wood.append(slab(-0.3, 0.3, -0.09, 0.0, 0.25, 0.3, 0.005))
    wood.append(slab(-0.3, 0.3, -0.092, 0.0, 1.035, 1.061, 0.006))
    for sign in (-1, 1):
        wood.append(slab(sign * 0.297, sign * 0.262, -0.088, 0.0, 0.29, 1.04))
    wood += framed_door(-0.255, 0.255, 0.31, 0.76, -0.08, -0.092, 0.04, ((0.36, 0.715),))
    wood += framed_door(-0.255, 0.255, 0.775, 1.025, -0.08, -0.092, 0.035, ((0.81, 0.99),))
    # The marble top, its front edge rounded, a splashback with a moulded head.
    white = [
        slab(-0.31, 0.31, -0.1, 0.0, 1.06, 1.086, 0.009, 2),
        slab(-0.31, 0.31, -0.018, 0.0, 1.084, 1.19, 0.004),
        slab(-0.31, 0.31, -0.023, 0.0, 1.184, 1.2, 0.006),
    ]
    brass = [move(knob(0.011), (x, -0.092, 1.008)) for x in (-0.21, 0.21)]
    pull = [(-0.05, -0.09, 0.9), (-0.047, -0.106, 0.9), (0.047, -0.106, 0.9), (0.05, -0.09, 0.9)]
    brass.append(tube(pull, 0.0048, 7))
    for x in (-0.05, 0.05):
        brass.append(move(cylinder(0.011, 0.003, 12, "-Y"), (x, -0.0895, 0.9)))
    brass.append(move(knob(0.009), (0.215, -0.092, 0.54)))
    # A tumbler's shelf on its brackets, and a soap dish.
    brass.append(tube([(-0.2, -0.068, 1.226), (0.2, -0.068, 1.226)], 0.0035, 6))
    for x in (-0.19, 0.19):
        brass.append(slab(x - 0.004, x + 0.004, -0.068, 0.0, 1.208, 1.213, 0.001))
        brass.append(slab(x - 0.007, x + 0.007, -0.004, 0.0, 1.2, 1.23, 0.001))
        brass.append(tube([(x, -0.068, 1.211), (x, -0.068, 1.226)], 0.003, 6))
    white.append(slab(-0.205, 0.205, -0.07, -0.002, 1.213, 1.218, 0.0015))
    tumbler = [
        (0.0, 0.0),
        (0.024, 0.0),
        (0.028, 0.003),
        (0.031, 0.075),
        (0.0285, 0.075),
        (0.0, 0.01),
    ]
    white.append(move(lathe(tumbler, 14), (-0.14, -0.036, 1.218)))
    dish = [(0.0, 0.0), (0.03, 0.0), (0.042, 0.016), (0.039, 0.017), (0.0, 0.006)]
    white.append(move(lathe(dish, 14), (0.13, -0.036, 1.218)))
    # The mirror in its moulded frame, a pediment's rail over it.
    rim = ringed(
        [(0.0, 0.0), (0.0, 0.016), (0.006, 0.026), (0.016, 0.029)],
        [(0.026, 0.024), (0.034, 0.024), (0.04, 0.013), (0.04, 0.0)],
    )
    wood.append(moulded(-0.25, 0.25, 1.31, 1.765, rim))
    wood.append(slab(-0.258, 0.258, -0.03, 0.0, 1.762, 1.78, 0.007))
    wood.append(slab(-0.22, 0.22, -0.01, 0.0, 1.34, 1.74, 0.0))
    mirror = slab(-0.212, 0.212, -0.0135, -0.0095, 1.348, 1.727, 0.0)
    # The towel rail beside it, a towel over it.
    brass.append(
        tube(
            [
                (0.33, 0.0, 0.98),
                (0.33, -0.062, 0.98),
                (0.336, -0.07, 0.98),
                (0.474, -0.07, 0.98),
                (0.48, -0.062, 0.98),
                (0.48, 0.0, 0.98),
            ],
            0.0065,
            8,
        )
    )
    for x in (0.33, 0.48):
        brass.append(move(cylinder(0.016, 0.004, 12, "-Y", 0.001), (x, 0.0, 0.98)))
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "White", join(*white))
    mesh(owner, "Brass", join(*brass))
    mesh(owner, "Mirror", mirror)
    mesh(owner, "Linen", towel(0.35, 0.46, -0.07, 0.98, 0.66, 0.79), 60.0)
    return owner


def towel(x0, x1, y, rail, front, back):
    """A towel over a rail along X at (y, rail): down to front before it, to back behind it."""
    round_ = 0.0105
    line = [
        (y - round_ - 0.004, front),
        (y - round_ - 0.003, (front + rail) / 2),
        (y - round_, rail - 0.01),
    ]
    for step in range(1, 6):
        angle = math.pi - math.pi * step / 6
        line.append((y + round_ * math.cos(angle), rail + round_ * math.sin(angle)))
    line += [(y + round_, rail - 0.01), (y + round_ + 0.002, back)]
    rows = []
    across = 12
    for y0, z in line:
        near, far = [], []
        for step in range(across + 1):
            t = step / across
            hang = min(1.0, max(0.0, (rail - z) / 0.12))
            fold = 0.0035 * hang * math.sin(t * math.pi * 3.0)
            near.append((x0 + (x1 - x0) * t, y0 + fold, z))
            far.append((x0 + (x1 - x0) * t, y0 + fold, z))
        rows.append(near)
    bm = bmesh.new()
    grid = [[bm.verts.new(point) for point in row] for row in rows]
    for lower, upper in zip(grid, grid[1:]):
        for step in range(across):
            bm.faces.new((lower[step], lower[step + 1], upper[step + 1], upper[step]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=0.0035)
    # Its woven borders.
    hems = [
        slab(
            x0 - 0.0005,
            x1 + 0.0005,
            y - round_ - 0.0095,
            y - round_ - 0.0005,
            front + 0.03 + k * 0.014,
            front + 0.036 + k * 0.014,
            0.001,
        )
        for k in range(2)
    ]
    return join(bm, *hems)


def locker(at):
    owner = part("locker", at)
    wood = [
        slab(-0.3, 0.3, -0.078, 0.0, 0.07, 1.86),
        slab(-0.31, 0.31, -0.094, 0.0, 0.0, 0.075, 0.004),
        slab(-0.305, 0.305, -0.09, 0.0, 0.073, 0.088, 0.006),
    ]
    # A cornice stepped out over its doors.
    for z0, z1, half, out in (
        (1.838, 1.856, 0.305, 0.088),
        (1.854, 1.874, 0.313, 0.096),
        (1.872, 1.9, 0.32, 0.1),
    ):
        wood.append(slab(-half, half, -out, 0.0, z0, z1, 0.006))
    for x0, x1 in ((-0.297, -0.0015), (0.0015, 0.297)):
        lights = ((0.145, 0.62), (0.665, 1.36))
        wood += framed_door(x0, x1, 0.092, 1.834, -0.078, -0.093, 0.045, (*lights, (1.405, 1.79)))
        # The louvred light at the top of each door.
        for step in range(9):
            z = 1.425 + step * 0.041
            slat = slab(x0 + 0.046, x1 - 0.046, -0.004, 0.004, -0.021, 0.021, 0.0015)
            move(slat, matrix=Matrix.Translation((0.0, -0.0855, z)) @ Matrix.Rotation(0.42, 4, "X"))
            wood.append(slat)
    wood.append(slab(-0.006, 0.006, -0.0965, -0.09, 0.095, 1.832, 0.002))
    brass = []
    for x in (-0.024, 0.024):
        plate = ((0.0, 0.0), (0.0, 0.0015), (0.002, 0.0025))
        brass.append(
            moulded(x - 0.01, x + 0.01, 0.93, 1.03, plate, -0.093, radius=0.006, filled=True)
        )
        brass.append(move(knob(0.0115), (x, -0.095, 0.995)))
    for x in (-0.297, 0.297):
        for z in (0.24, 0.98, 1.68):
            brass.append(move(cylinder(0.0052, 0.075, 8, "Z", 0.0015, -0.0375), (x, -0.093, z)))
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "Brass", join(*brass))
    return owner


def drape(x_in, x_out, top, bottom, folds, depth, tie):
    """A gathered curtain from a rod at top to bottom, its folds waving out of the wall between x_in
    and x_out, drawn in to the wall's side at its tie."""
    bm = bmesh.new()
    count = folds * 8
    rows = []
    steps = 14
    for step in range(steps + 1):
        z = top + (bottom - top) * step / steps
        near = math.exp(-(((z - tie) / 0.1) ** 2))
        fall = min(1.0, max(0.0, (top - z) / (top - tie)))
        squeeze = 1.0 - 0.5 * near - 0.32 * fall * (1.0 - near)
        row = []
        for k in range(count + 1):
            share = k / count
            x = x_out + (x_in - x_out) * (1.0 - share) * squeeze
            wave = 0.5 * (
                1.0
                - math.cos(2 * math.pi * (folds * share + 0.12 * math.sin(z * 9.0 + share * 5.0)))
            )
            row.append(bm.verts.new((x, -0.011 - depth * (1.0 - 0.4 * near) * wave, z)))
        rows.append(row)
    for upper, lower in zip(rows, rows[1:]):
        for k in range(count):
            bm.faces.new((upper[k], lower[k], lower[k + 1], upper[k + 1]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=0.004)
    return bm


def curtains(at):
    owner = part("curtains", at)
    rod, out = 0.3, -0.037
    brass = [tube([(-0.38, out, rod), (0.38, out, rod)], 0.0085, 10)]
    finial = [
        (0.0085, 0.0),
        (0.012, 0.002),
        (0.0095, 0.005),
        (0.0155, 0.014),
        (0.0145, 0.022),
        (0.006, 0.028),
        (0.0, 0.03),
    ]
    for side in (-1, 1):
        ball = lathe(finial, 12, "X")
        if side < 0:
            move(ball, matrix=Matrix.Rotation(math.pi, 4, "Z"))
        brass.append(move(ball, (side * 0.38, out, rod)))
        brass.append(
            tube(
                [
                    (side * 0.355, 0.0, rod - 0.012),
                    (side * 0.355, out * 0.7, rod - 0.013),
                    (side * 0.355, out, rod - 0.007),
                ],
                0.0045,
                7,
            )
        )
        brass.append(
            move(cylinder(0.014, 0.004, 12, "-Y", 0.001), (side * 0.355, 0.0, rod - 0.012))
        )
        # Its rings, crowded where it is drawn back.
        for k in range(6):
            x = side * (0.212 + k * 0.026)
            ring = [
                (
                    x,
                    out + 0.0135 * math.cos(a * math.pi / 5),
                    rod - 0.003 + 0.0135 * math.sin(a * math.pi / 5),
                )
                for a in range(10)
            ]
            brass.append(tube(ring, 0.0018, 5, closed=True))
    cloth = []
    for side in (-1, 1):
        cloth.append(drape(side * 0.2, side * 0.37, rod - 0.013, -0.3, 4, 0.032, -0.08))
        # A corded tie round it, looped to a hook in the wall.
        band = [
            (side * 0.275, -0.016),
            (side * 0.283, -0.04),
            (side * 0.325, -0.045),
            (side * 0.365, -0.036),
            (side * 0.373, -0.012),
        ]
        cloth.append(
            tube(
                [
                    (x, y, -0.075 - 0.012 * math.cos((index - 2) * 0.8))
                    for index, (x, y) in enumerate(band)
                ],
                0.0055,
                6,
            )
        )
        brass.append(
            tube(
                [
                    (side * 0.375, 0.0, -0.075),
                    (side * 0.375, -0.014, -0.075),
                    (side * 0.375, -0.018, -0.066),
                ],
                0.003,
                6,
            )
        )
    mesh(owner, "Brass", join(*brass))
    mesh(owner, "Upholstery", join(*cloth), 65.0)
    return owner


def door_curtain(at):
    owner = part("door_curtain", at)
    rod = DOOR_HIGH - 0.075
    brass = [tube([(0.0, 0.0, rod), (DOOR, 0.0, rod)], 0.01, 10)]
    for x, way in ((0.0, 1), (DOOR, -1)):
        socket = [(0.026, 0.0), (0.026, 0.004), (0.017, 0.007), (0.0155, 0.018), (0.01, 0.02)]
        cup = lathe(socket, 14, "X")
        if way < 0:
            move(cup, matrix=Matrix.Rotation(math.pi, 4, "Z"))
        brass.append(move(cup, (x, 0.0, rod)))
    # Its rings, crowded where it is drawn back, the last left behind.
    for x in [0.034 + k * 0.024 for k in range(9)] + [0.285]:
        ring = [
            (
                x,
                0.0165 * math.cos(a * math.pi / 5),
                rod - 0.0035 + 0.0165 * math.sin(a * math.pi / 5),
            )
            for a in range(10)
        ]
        brass.append(tube(ring, 0.002, 5, closed=True))
    folds, steps, tie = 5, 26, 1.02
    top, hem = rod - 0.018, 0.045
    count = folds * 10
    bm = bmesh.new()
    rows = []
    for step in range(steps + 1):
        z = top + (hem - top) * step / steps
        near = math.exp(-(((z - tie) / 0.16) ** 2))
        # Slack from the rod down to its tie, and falling open again under it.
        fall = min(1.0, (top - z) / (top - tie))
        wide = 0.262 - 0.07 * fall**1.5 - 0.055 * near + 0.05 * max(0.0, (tie - z) / tie)
        row = []
        for k in range(count + 1):
            share = k / count
            sway = 0.16 * math.sin(z * 3.1 + share * 6.0) * min(1.0, (top - z) * 4.0)
            wave = math.sin(2 * math.pi * (folds * share + sway))
            deep = 0.034 * (1.0 - 0.45 * near) * (0.75 + 0.25 * math.sin(share * 17.0 + z * 2.0))
            row.append(bm.verts.new((0.012 + wide * share, deep * wave, z)))
        rows.append(row)
    for upper, lower in zip(rows, rows[1:]):
        for k in range(count):
            bm.faces.new((upper[k], lower[k], lower[k + 1], upper[k + 1]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=0.004)
    cloth = [bm]
    # The band that ties it back, round it and to a hook in the jamb.
    around = [(0.0, 0.0)]
    for a in range(9):
        turn = -math.pi * 0.5 + math.pi * a / 8
        around.append((0.1 + 0.1 * math.cos(turn), 0.037 * math.sin(turn)))
    around = [(0.004, -0.012), *around[1:], (0.004, 0.012)]
    for lift in (-0.012, 0.0, 0.012):
        cloth.append(
            tube(
                [(x, y, tie - 0.03 * min(1.0, x / 0.15) + lift) for x, y in around],
                0.0065,
                6,
            )
        )
    brass.append(
        tube([(0.0, 0.0, tie + 0.02), (0.02, 0.0, tie + 0.018), (0.024, 0.0, tie)], 0.0035, 6)
    )
    mesh(owner, "Brass", join(*brass))
    mesh(owner, "Upholstery", join(*cloth), 65.0)
    return owner


def coat(at):
    owner = part("coat", at)
    brass = [
        tube([(0.0, -0.002, 1.76), (0.0, -0.04, 1.755), (0.0, -0.055, 1.78)], 0.005, 8),
        slab(-0.015, 0.015, -0.005, 0.0, 1.735, 1.79, 0.0015),
    ]
    levels = (
        (1.755, 0.06, 0.02),
        (1.72, 0.13, 0.03),
        (1.68, 0.19, 0.036),
        (1.6, 0.215, 0.04),
        (1.4, 0.2, 0.038),
        (1.2, 0.215, 0.036),
        (0.98, 0.245, 0.034),
    )
    rows = []
    for z, half, deep in levels:
        row = []
        for step in range(28):
            angle = 2 * math.pi * step / 28
            fold = 1.0 + 0.13 * (1.755 - z) * math.sin(angle * 7.0)
            row.append(
                (
                    half * math.copysign(abs(math.cos(angle)) ** 0.7, math.cos(angle)),
                    -0.05 + deep * fold * math.sin(angle),
                    z,
                )
            )
        rows.append(row)
    serge = [loft(rows)]
    for side in (-1, 1):
        serge.append(
            tube(
                [
                    (side * 0.19, -0.05, 1.67),
                    (side * 0.222, -0.05, 1.55),
                    (side * 0.236, -0.05, 1.32),
                    (side * 0.232, -0.055, 1.1),
                ],
                0.042,
                10,
            )
        )
        lapel = prism(
            [(side * 0.004, 1.5), (side * 0.095, 1.66), (side * 0.06, 1.75), (side * 0.02, 1.72)],
            0.008,
            "-Y",
            0.002,
            1,
        )
        serge.append(move(lapel, (0.0, -0.088, 0.0)))
    buttons = [move(knob(0.009), (0.03, -0.086, 1.46 - k * 0.12)) for k in range(4)]
    mesh(owner, "Brass", join(*brass, *buttons))
    mesh(owner, "Serge", join(*serge), 60.0)
    return owner


def luggage_rack(at):
    owner = part("luggage_rack", at)
    # A slatted shelf, so what lies on it is seen from under.
    wood = [
        slab(-0.55, 0.55, y - 0.024, y + 0.024, 1.986, 2.01, 0.004)
        for y in (-0.252, -0.196, -0.14, -0.084, -0.028)
    ]
    for x in (-0.5, 0.0, 0.5):
        wood.append(slab(x - 0.018, x + 0.018, -0.272, -0.005, 1.97, 1.987))
    brass = []
    for x in (-0.42, 0.42):
        # A scrolled bracket: a strut curling from the wall to the shelf's front.
        brass.append(slab(x - 0.012, x + 0.012, -0.004, 0.0, 1.88, 1.975, 0.001))
        brass.append(slab(x - 0.008, x + 0.008, -0.25, 0.0, 1.962, 1.97, 0.001))
        brass.append(
            tube(
                [
                    (x, -0.004, 1.888),
                    (x, -0.05, 1.892),
                    (x, -0.12, 1.92),
                    (x, -0.2, 1.95),
                    (x, -0.245, 1.963),
                ],
                0.006,
                7,
            )
        )
    brass.append(tube([(-0.54, -0.27, 2.06), (0.54, -0.27, 2.06)], 0.0065, 8))
    for x in (-0.54, -0.18, 0.18, 0.54):
        brass.append(tube([(x, -0.27, 2.008), (x, -0.27, 2.06)], 0.005, 6))
        brass.append(move(cylinder(0.0095, 0.012, 10, "X", 0.002, -0.006), (x, -0.27, 2.06)))
    leather, belts, buckles = suitcase(-0.47, 0.07, -0.235, -0.03, 2.012, 2.241)
    # A rug rolled in a strap, its end showing the turns.
    rows = []
    for x, radius in (
        (0.115, 0.055),
        (0.118, 0.078),
        (0.14, 0.086),
        (0.22, 0.083),
        (0.31, 0.088),
        (0.4, 0.083),
        (0.48, 0.086),
        (0.502, 0.078),
        (0.505, 0.055),
    ):
        rows.append(
            [
                (
                    x,
                    -0.13 + radius * math.cos(k * math.pi / 10),
                    2.098 + radius * math.sin(k * math.pi / 10),
                )
                for k in range(20)
            ]
        )
    rug = [loft(rows)]
    for x in (0.107, 0.513):
        turns = [
            (x, -0.13 + 0.0024 * k * math.cos(k * 0.55), 2.098 + 0.0024 * k * math.sin(k * 0.55))
            for k in range(30)
        ]
        rug.append(tube(turns, 0.006, 5))
    for x in (0.2, 0.42):
        belts.append(move(cylinder(0.0895, 0.022, 20, "X", 0.002, -0.011), (x, -0.13, 2.098)))
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "Brass", join(*brass, *buckles))
    mesh(owner, "Leather", join(*leather, *belts), 55.0)
    mesh(owner, "Canvas", join(*rug), 60.0)
    return owner


def picture(at):
    owner = part("picture", at)
    rim = ringed(
        [(0.0, 0.0), (0.0, 0.012), (0.005, 0.018), (0.011, 0.02)],
        [(0.019, 0.015), (0.025, 0.015), (0.029, 0.008), (0.029, 0.0)],
    )
    mesh(owner, "Wood", moulded(-0.15, 0.15, -0.115, 0.115, rim))
    mesh(owner, "Linen", slab(-0.125, 0.125, -0.008, 0.0, -0.02, 0.09, 0.0))
    mesh(owner, "Serge", slab(-0.125, 0.125, -0.008, 0.0, -0.09, -0.02, 0.0))
    hull = [
        (-0.065, -0.013),
        (-0.055, -0.03),
        (0.02, -0.03),
        (0.032, -0.011),
        (0.012, -0.015),
        (-0.05, -0.015),
    ]
    mesh(owner, "Iron", move(prism(hull, 0.003, "-Y"), (0.0, -0.0095, 0.0)))
    top = join(
        slab(-0.04, 0.004, -0.011, -0.008, -0.0155, -0.006, 0.0),
        slab(-0.024, -0.014, -0.011, -0.008, -0.006, 0.012, 0.0),
    )
    mesh(owner, "Canvas", top)
    return owner


def folded_berth(at):
    owner = part("folded_berth", at)
    wood = [slab(-0.94, 0.94, -0.03, 0.0, 0.42, 1.595, 0.0)]
    for z0, z1 in ((0.41, 0.475), (1.535, 1.6)):
        wood.append(slab(-0.95, 0.95, -0.074, 0.0, z0, z1, 0.005))
    for x0, x1 in ((-0.95, -0.885), (-0.035, 0.035), (0.885, 0.95)):
        wood.append(slab(x0, x1, -0.074, -0.002, 0.47, 1.54, 0.004))
    for x0, x1 in ((-0.885, -0.035), (0.035, 0.885)):
        wood.append(fielded(x0 - 0.001, x1 + 0.001, 0.474, 1.536, -0.034, out=1.8, margin=0.07))
    brass, iron = [], []
    for x in (-0.6, 0.6):
        brass.append(slab(x - 0.06, x + 0.06, -0.078, -0.07, 0.436, 0.47, 0.0015))
        for k in range(5):
            brass.append(
                move(
                    cylinder(0.0085, 0.0225, 10, "X", 0.0015),
                    (x - 0.0575 + k * 0.0232, -0.078, 0.43),
                )
            )
        for k in (-0.04, 0.0, 0.04):
            brass.append(move(cylinder(0.0042, 0.0018, 8, "-Y"), (x + k, -0.0775, 0.457)))
    linen = [
        cushion(-0.9, 0.9, -0.07, -0.004, 1.592, 1.64, 0.004, 0.015, 0.02),
        cushion(0.5, 0.88, -0.066, -0.006, 1.625, 1.662, 0.008, 0.02, 0.025),
    ]
    rows = []
    for step in range(25):
        x = -0.89 + 1.34 * step / 24
        lift = 0.0022 * math.sin(x * 21.0) + 0.0015 * math.sin(x * 47.0)
        rows.append(
            [
                (x, y, z + lift)
                for y, z in (
                    (-0.079, 1.585),
                    (-0.08, 1.625),
                    (-0.072, 1.644),
                    (-0.05, 1.651),
                    (-0.025, 1.65),
                    (-0.005, 1.638),
                    (-0.004, 1.585),
                )
            ]
        )
    blanket = loft(rows)
    straps = []
    for x in (-0.5, 0.5):
        line = [
            (-0.08, 0.6),
            (-0.0835, 0.75),
            (-0.0835, 1.5),
            (-0.0865, 1.6),
            (-0.0835, 1.648),
            (-0.06, 1.6585),
            (-0.004, 1.6585),
        ]
        rows = [
            [
                (x - 0.022, y - 0.0015, z),
                (x + 0.022, y - 0.0015, z),
                (x + 0.022, y + 0.0015, z),
                (x - 0.022, y + 0.0015, z),
            ]
            for y, z in line
        ]
        straps.append(loft(rows))
        buckle = ((0.0, 0.0), (0.0, 0.005), (0.007, 0.005), (0.007, 0.0))
        brass.append(moulded(x - 0.03, x + 0.03, 1.0, 1.05, buckle, -0.083, radius=0.006))
        brass.append(tube([(x, -0.088, 1.004), (x, -0.09, 1.046)], 0.0022, 5))
    for side in (-1, 1):
        iron.append(
            slab(side * 0.93 - 0.014, side * 0.93 + 0.014, -0.004, 0.0, 1.665, 1.705, 0.001)
        )
        for k in range(5):
            # Links from the frame's eye up to the wall's.
            at_ = Vector((side * 0.93, -0.054 + 0.0115 * k, 1.598 + 0.0195 * k))
            iron.append(link(at_, 0.0125, 0.0026, k % 2 == 0, 0.55))
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "Brass", join(*brass))
    mesh(owner, "Linen", join(*linen), 60.0)
    mesh(owner, "Serge", blanket, 60.0)
    mesh(owner, "Canvas", join(*straps))
    mesh(owner, "Iron", join(*iron), 65.0)
    return owner


def link(at, half, thick, flat, lean=0.0):
    """A chain's oval link standing on its end about a point, face on or edge on, leant to the wall."""
    points = []
    for step in range(10):
        angle = 2 * math.pi * step / 10
        a, b = half * 0.56 * math.cos(angle), half * 1.15 * math.sin(angle)
        points.append((a, 0.0, b) if flat else (0.0, a, b))
    ring = tube(points, thick, 5, closed=True)
    return move(ring, matrix=Matrix.Translation(at) @ Matrix.Rotation(-lean, 4, "X"))


def berth_chain(at):
    owner = part("berth_chain", at)
    links, count, end = [], 22, 0.033
    for k in range(count):
        z = end + (1.0 - 2.0 * end) * k / (count - 1)
        links.append(link(Vector((0.0, 0.0, z)), 0.0255, 0.0036, k % 2 == 0))
    mesh(owner, "Iron", join(*links), 75.0)
    return owner


def berth_post(at):
    owner = part("berth_post", at)
    # Stop-chamfered at its middle, square where the berths' rails are let into it.
    half = POST / 2
    rows = []
    for z, ease in (
        (0.0, 0.003),
        (0.1, 0.003),
        (0.13, 0.011),
        (0.87, 0.011),
        (0.9, 0.003),
        (1.0, 0.003),
    ):
        rows.append([(a, b, z) for a, b in loop(-half, half, -half, half, ease, 1)])
    mesh(owner, "Wood", loft(rows), 30.0)
    return owner


clear()
stage()
washstand((0.0, 0.0, 0.0))
locker((1.0, 0.0, 0.0))
curtains((1.9, 0.0, 1.4))
door_curtain((8.2, 0.0, 0.0))
coat((2.6, 0.0, 0.0))
luggage_rack((3.6, 0.0, 0.0))
picture((3.6, 0.0, 1.45))
folded_berth((5.5, 0.0, 0.0))
berth_chain((7.0, -0.3, 0.0))
berth_post((7.5, -0.3, 0.0))
print(triangles())
if bpy.app.background:
    save("cabins")
