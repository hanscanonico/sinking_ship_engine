"""Her loose props, built in Blender: exec this file in the live Blender (it reads kit.py beside it),
or run it headless, and it writes art/models/props/props.blend, which tools/export_assets.py exports
as assets/models/props.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/props.py

Each part is one prop of her data, drawn where the match has it (`loose_view`): its pivot is the
middle of the prop's underside, its front toward -Y (the way the prop faces), and it is made to the
size of its kind's box and drawn scaled to the box of the prop it stands for. Sizes: W across X, D
along Y, H up Z.

  cargo_crate   a crate of cargo: boards nailed on corner posts, battens round its foot and its lid, a
                brace across each side, a laid rope lashed over it and a stencilled mark (0.765 by
                0.765, 0.8)
  dining_table  a saloon's table for four under a white cloth hanging over its edges, on a turned
                pedestal with four claw feet (0.935 by 0.935, 0.75)
  dining_chair  a saloon's oak dining chair: turned front legs, raked back posts, its seat and its
                back upholstered in leather under a carved top rail (0.425 by 0.425, 0.9)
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
    cushion,
    join,
    lathe,
    loft,
    mesh,
    move,
    part,
    prism,
    save,
    slab,
    spline,
    stage,
    strand,
    timber,
    triangles,
    tube,
    turned,
)

CRATE = (0.765, 0.8)
TABLE = (0.935, 0.75)
CHAIR = (0.425, 0.9)


def cargo_crate(at):
    owner = part("cargo_crate", at)
    half, high = CRATE[0] / 2, CRATE[1]
    wood = [slab(-half + 0.022, half - 0.022, -half + 0.022, half - 0.022, 0.02, high - 0.022, 0.0)]
    nails = []
    head = [(0.0, 0.0), (0.0048, 0.0), (0.0038, 0.0014), (0.0, 0.002)]
    count, gap = 6, 0.005
    wide = (high - gap * (count - 1)) / count
    for side in range(4):
        turn = Matrix.Rotation(math.pi / 2 * side, 4, "Z")
        face = []
        for k in range(count):
            z0 = k * (wide + gap)
            # Sawn boards, none quite as proud as the next.
            proud = 0.0015 * ((k * 5 + side * 3) % 4)
            face.append(
                slab(-half + 0.008, half - 0.008, -half + proud, -half + 0.02, z0, z0 + wide, 0.003)
            )
        for z0, z1 in ((0.0, 0.07), (high - 0.07, high)):
            face.append(
                slab(-half - 0.012, half - 0.0, -half - 0.012, -half + 0.004, z0, z1, 0.004)
            )
        for x0, x1 in ((-half - 0.012, -half + 0.055), (half - 0.055, half)):
            face.append(slab(x0, x1, -half - 0.012, -half + 0.004, 0.0725, high - 0.0725, 0.004))
        rise, run = high - 0.145, CRATE[0] - 0.115
        length = math.hypot(rise, run) - 0.075
        brace = slab(-0.034, 0.034, -half - 0.0095, -half + 0.004, -length / 2, length / 2, 0.004)
        timber(brace, "Tread")
        way = math.atan2(run, rise) * (1 if side % 2 else -1)
        face.append(
            move(
                brace,
                matrix=Matrix.Translation((0.0, 0.0, high / 2)) @ Matrix.Rotation(way, 4, "Y"),
            )
        )
        wood.append(move(join(*face), matrix=turn))
        for x in (-half + 0.022, half - 0.03):
            for z in (0.022, 0.05, 0.2, 0.33, 0.47, 0.6, high - 0.05, high - 0.022):
                spot = turn @ Matrix.Translation((x, -half - 0.012, z))
                nails.append(move(lathe(head, 5, "-Y"), matrix=spot))
    lid = 6
    each = (CRATE[0] - 0.004 * (lid - 1)) / lid
    for k in range(lid):
        x0 = -half + k * (each + 0.004)
        wood.append(
            slab(
                x0,
                x0 + each,
                -half + 0.004,
                half - 0.004,
                high - 0.022,
                high - 0.0012 * (k % 3),
                0.003,
            )
        )
    # Lashed twice round, each turn sinking a little into the lid's edge.
    rope = []
    for y in (-0.18, 0.185):
        out, top = half + 0.0175, high + 0.0085
        line = [
            (-out, y, 0.012),
            (-out, y + 0.004, 0.4),
            (-out, y, high - 0.02),
            (-out + 0.006, y, top - 0.006),
        ]
        line += [
            (-out + 0.02, y, top),
            (0.0, y - 0.005, top),
            (out - 0.02, y, top),
            (out - 0.006, y, top - 0.006),
        ]
        line += [(out, y, high - 0.02), (out, y - 0.004, 0.4), (out, y, 0.012)]
        rope.append(strand(line, 0.0098))
    knot = [
        (
            half + 0.02 + 0.012 * math.sin(k * 1.9),
            0.185 + 0.02 * math.cos(k * 1.26),
            0.42 + 0.013 * math.sin(k * 1.26),
        )
        for k in range(11)
    ]
    rope.append(tube(knot, 0.0085, 6))
    # Stencilled: a wine glass for "this way up", drawn by its bars.
    marks = []
    for x in (-0.17, 0.17):
        for a0, a1, b0, b1 in (
            (-0.008, 0.008, -0.03, 0.03),
            (-0.03, 0.03, -0.045, -0.032),
            (-0.034, -0.02, 0.03, 0.075),
            (0.02, 0.034, 0.03, 0.075),
            (-0.034, 0.034, 0.026, 0.04),
        ):
            marks.append(
                slab(
                    x + a0,
                    x + a1,
                    -half - 0.0004,
                    -half + 0.002,
                    high * 0.72 + b0,
                    high * 0.72 + b1,
                    0.0,
                )
            )
    mesh(owner, "Tread", join(*wood))
    mesh(owner, "Canvas", join(*rope), 65.0)
    mesh(owner, "Iron", join(*nails, *marks), 45.0)
    return owner


def table_plan(half, corner, out, depth, folds, steps=6):
    """The plan of a cloth's fall: the table's square with the corners rounded, waving in folds that
    are fullest at the corners, where a square cloth hangs in a cone."""
    points = []
    straight = 2.0 * (half - corner)
    for side in range(4):
        turn = side * math.pi / 2.0
        cos_t, sin_t = math.cos(turn), math.sin(turn)
        count = folds * 5
        for k in range(count):
            t = k / count
            near = abs(2.0 * t - 1.0)
            wave = depth * (0.35 + 0.65 * near) * math.sin(2.0 * math.pi * folds * t + side * 0.7)
            x, y = -straight / 2.0 + straight * t, -half - out * (0.55 + 0.45 * near) + wave
            points.append((x * cos_t - y * sin_t, x * sin_t + y * cos_t))
        for k in range(steps):
            angle = -math.pi / 2.0 + (math.pi / 2.0) * k / steps
            peak = math.sin(math.pi * k / steps)
            reach = corner + out * (1.0 + 0.75 * peak * peak)
            x, y = (
                (half - corner) + reach * math.cos(angle),
                -(half - corner) + reach * math.sin(angle),
            )
            points.append((x * cos_t - y * sin_t, x * sin_t + y * cos_t))
    return points


def dining_table(at):
    owner = part("dining_table", at)
    half, top = TABLE[0] / 2 - 0.002, TABLE[1]
    # The cloth: flat over the top, its edge turned over it, falling in folds; a square cloth's
    # corners hang lowest.
    levels = (
        (top + 0.004, -0.012, 0.0),
        (top + 0.0032, -0.004, 0.0),
        (top - 0.002, 0.003, 0.0),
        (top - 0.012, 0.007, 0.001),
        (top - 0.05, 0.012, 0.004),
        (top - 0.12, 0.019, 0.008),
        (top - 0.2, 0.026, 0.012),
        (top - 0.27, 0.031, 0.0145),
        (0.445, 0.034, 0.0155),
    )
    outer, inner = [], []
    for z, out, depth in levels:
        plan = table_plan(half, 0.02, out, depth, 3)
        hem = max(0.0, (top - z) / (top - 0.445))
        ring = []
        for x, y in plan:
            corner = (min(abs(x), abs(y)) / max(abs(x), abs(y), 1e-6)) ** 6
            ring.append((x, y, z - 0.03 * corner * hem))
        outer.append(ring)
    for ring in reversed(outer[3:]):
        inner.append([(x * 0.992, y * 0.992, z) for x, y, z in ring])
    mesh(owner, "Linen", loft([*outer, *inner]), 65.0)
    wood = [
        slab(-half + 0.03, half - 0.03, -half + 0.03, half - 0.03, top - 0.032, top - 0.006, 0.004)
    ]
    column = [
        (0.055, 0.1),
        (0.066, 0.115),
        (0.062, 0.14),
        (0.045, 0.155),
        (0.05, 0.17),
        (0.066, 0.23),
        (0.06, 0.29),
        (0.036, 0.36),
        (0.03, 0.42),
        (0.034, 0.5),
        (0.046, 0.55),
        (0.042, 0.565),
        (0.055, 0.58),
    ]
    wood.append(turned(column, 20, 2))
    wood.append(slab(-0.16, 0.16, -0.16, 0.16, 0.575, 0.6, 0.006))
    for sign in (-1, 1):
        wood.append(slab(-0.4, 0.4, sign * 0.1, sign * 0.13, 0.598, top - 0.03, 0.003))
    for k in range(4):
        angle = math.pi / 4 + k * math.pi / 2
        # A cabriole foot: over the knee, down the ankle to a claw on its ball.
        line = spline(
            [
                (0.04, 0.0, 0.17),
                (0.11, 0.0, 0.165),
                (0.19, 0.0, 0.105),
                (0.255, 0.0, 0.052),
                (0.3, 0.0, 0.04),
            ],
            4,
        )
        rows = []
        for index, point in enumerate(line):
            share = index / (len(line) - 1)
            wide, deep = 0.026 - 0.009 * share, 0.036 - 0.018 * share
            ahead = line[min(index + 1, len(line) - 1)] - line[max(index - 1, 0)]
            up = ahead.normalized().cross((0.0, 1.0, 0.0)) * -1
            row = []
            for step in range(10):
                turn = 2 * math.pi * step / 10
                row.append(
                    point
                    + up * deep * math.sin(turn)
                    + type(point)((0.0, wide * math.cos(turn), 0.0))
                )
            rows.append(row)
        ball = lathe(
            [
                (0.0, 0.0),
                (0.018, 0.002),
                (0.03, 0.014),
                (0.032, 0.026),
                (0.024, 0.04),
                (0.0, 0.047),
            ],
            12,
        )
        toes = [
            tube([(0.285, y * 0.6, 0.05), (0.318, y, 0.043), (0.334, y * 0.9, 0.014)], 0.008, 6)
            for y in (-0.017, 0.0, 0.017)
        ]
        foot = join(loft(rows), move(ball, (0.306, 0.0, 0.0)), *toes)
        wood.append(move(foot, matrix=Matrix.Rotation(angle, 4, "Z")))
    mesh(owner, "Wood", join(*wood), 55.0)
    return owner


def dining_chair(at):
    owner = part("dining_chair", at)
    half, seat = CHAIR[0] / 2, 0.46
    wood, brass = [], []
    leg = [
        (0.011, 0.0),
        (0.0165, 0.012),
        (0.0165, 0.03),
        (0.0105, 0.042),
        (0.013, 0.06),
        (0.019, 0.16),
        (0.0195, 0.235),
        (0.0125, 0.268),
        (0.019, 0.28),
        (0.019, 0.294),
        (0.014, 0.302),
    ]
    for x in (-half + 0.028, half - 0.028):
        front = (x, -half + 0.028, 0.0)
        wood.append(move(turned(leg, 14, 2), front))
        # The block its rails are tenoned into, and one the stretcher is.
        wood.append(
            slab(x - 0.021, x + 0.021, -half + 0.007, -half + 0.049, 0.3, seat - 0.036, 0.003)
        )
        # A back post in one sweep: straight to the seat, raked back above it.
        rows = []
        for y, z, a, b in (
            (half - 0.018, 0.0, 0.014, 0.014),
            (half - 0.03, 0.14, 0.016, 0.016),
            (half - 0.036, 0.3, 0.018, 0.019),
            (half - 0.036, 0.46, 0.018, 0.02),
            (half - 0.03, 0.56, 0.0165, 0.017),
            (half - 0.018, 0.7, 0.0155, 0.0145),
            (half - 0.002, 0.84, 0.0145, 0.0125),
        ):
            rows.append(
                [
                    (x - a, y - b + 0.004, z),
                    (x - a + 0.004, y - b, z),
                    (x + a - 0.004, y - b, z),
                    (x + a, y - b + 0.004, z),
                    (x + a, y + b, z),
                    (x - a, y + b, z),
                ]
            )
        wood.append(loft(rows))
        finial = [
            (0.0125, 0.0),
            (0.016, 0.006),
            (0.008, 0.014),
            (0.0145, 0.026),
            (0.0135, 0.038),
            (0.005, 0.048),
            (0.002, 0.054),
        ]
        wood.append(move(turned(finial, 10, 2), (x, half - 0.0005, 0.838)))
    # The seat's rails, moulded at their foot, over H stretchers.
    for y0, y1 in ((-half + 0.012, -half + 0.034), (half - 0.052, half - 0.03)):
        wood.append(slab(-half + 0.045, half - 0.045, y0, y1, 0.36, seat - 0.036, 0.003))
        wood.append(slab(-half + 0.045, half - 0.045, y0 - 0.003, y1 + 0.003, 0.355, 0.366, 0.003))
    for sign in (-1, 1):
        x0, x1 = sign * (half - 0.012), sign * (half - 0.034)
        wood.append(slab(x0, x1, -half + 0.045, half - 0.05, 0.36, seat - 0.036, 0.003))
        side = [
            (sign * (half - 0.028), -half + 0.03, 0.135),
            (sign * (half - 0.028), half - 0.04, 0.135),
        ]
        wood.append(tube(side, 0.0085, 8))
    across = [
        (0.007, 0.0),
        (0.0095, 0.06),
        (0.013, 0.14),
        (0.009, 0.165),
        (0.0145, 0.1845),
        (0.009, 0.204),
        (0.013, 0.229),
        (0.0095, 0.309),
        (0.007, 0.369),
    ]
    wood.append(move(turned(across, 10, 1, "X"), (-0.1845, -0.02, 0.135)))
    # The back: a carved cresting over a moulded rail, a lower rail, the leather between them.
    lean = math.radians(-6.5)
    back = Matrix.Translation((0.0, half - 0.03, 0.56)) @ Matrix.Rotation(lean, 4, "X")
    crest = [
        (-0.176, 0.235),
        (0.176, 0.235),
        (0.176, 0.285),
        (0.15, 0.295),
        (0.11, 0.292),
        (0.08, 0.31),
        (0.045, 0.332),
        (0.0, 0.34),
        (-0.045, 0.332),
        (-0.08, 0.31),
        (-0.11, 0.292),
        (-0.15, 0.295),
        (-0.176, 0.285),
    ]
    wood.append(move(prism(crest, 0.024, "-Y", 0.004, 1), matrix=back))
    shell = []
    for k in range(7):
        angle = math.radians(24 + k * 22)
        shell.append(
            tube(
                [
                    (0.008 * math.cos(angle), -0.012, 0.274),
                    (0.024 * math.cos(angle), -0.0165, 0.274 + 0.024 * math.sin(angle)),
                    (0.04 * math.cos(angle), -0.012, 0.274 + 0.04 * math.sin(angle)),
                ],
                0.0052,
                5,
            )
        )
    for sign in (-1, 1):
        curl = [
            (
                sign * (0.062 + 0.026 * (1 - k / 14) * math.cos(k * 0.62)),
                -0.0125,
                0.274 + 0.02 * (1 - k / 14) * math.sin(k * 0.62),
            )
            for k in range(13)
        ]
        shell.append(tube(curl, 0.0042, 5))
    wood.append(move(join(*shell), matrix=back))
    wood.append(move(slab(-0.176, 0.176, -0.012, 0.012, 0.222, 0.238, 0.005), matrix=back))
    wood.append(move(slab(-0.176, 0.176, -0.012, 0.012, -0.02, 0.012, 0.004), matrix=back))
    leather = [
        cushion(
            -half + 0.004,
            half - 0.004,
            -half + 0.004,
            half - 0.05,
            seat - 0.044,
            seat + 0.002,
            0.014,
            0.02,
            0.025,
            0.0032,
        )
    ]
    for face in (-1, 1):
        pad = cushion(-0.171, 0.171, 0.014, 0.22, -0.004, 0.015, 0.008, 0.014, 0.016)
        # Stood up from lying: its top the face that looks out.
        up = Matrix.Rotation(math.pi / 2, 4, "X")
        if face > 0:
            up = Matrix.Rotation(math.pi, 4, "Z") @ up
        leather.append(move(pad, matrix=back @ up))
    nail = [(0.0, 0.0), (0.0042, 0.0), (0.0034, 0.0021), (0.0, 0.003)]
    for k in range(13):
        x = -half + 0.028 + k * (CHAIR[0] - 0.056) / 12
        brass.append(move(lathe(nail, 6, "-Y"), (x, -half + 0.0035, seat - 0.034)))
        y = -half + 0.034 + k * (CHAIR[0] - 0.11) / 12
        for sign in (-1, 1):
            axis = Matrix.Rotation(math.pi / 2 * sign, 4, "Z")
            brass.append(
                move(
                    lathe(nail, 6, "-Y"),
                    matrix=Matrix.Translation((sign * (half - 0.0035), y, seat - 0.034)) @ axis,
                )
            )
    for k in range(9):
        z = 0.022 + k * 0.0235
        for x in (-0.166, 0.166):
            brass.append(
                move(lathe(nail, 6, "-Y"), matrix=back @ Matrix.Translation((x, -0.0135, z)))
            )
    mesh(owner, "Wood", join(*wood), 55.0)
    mesh(owner, "Leather", join(*leather), 60.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


clear()
stage()
cargo_crate((0.0, 0.0, 0.0))
dining_table((1.4, 0.0, 0.0))
dining_chair((2.6, 0.0, 0.0))
print(triangles())
if bpy.app.background:
    save("props")
