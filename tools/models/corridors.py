"""The fittings of her corridors' walls, built in Blender: exec this file in the live Blender (it
reads kit.py beside it), or run it headless, and it writes art/models/corridors/corridors.blend, which
tools/export_assets.py exports as assets/models/corridors.glb. Carried over from the Unity repo and
made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/corridors.py

Each part stands flat on a wall of a passage or a first-class corridor (`corridor_fittings` says
where): the wall's face is Y = 0 and the part stands out of it toward -Y. Sizes: W across X, H up Z,
D out of the wall.

  handrail          a metre of teak handrail, its middle at the pivot, which stands on the wall's face
                    at the rail's height: RAIL_OUT out of the wall (1.0 wide, 0.05 high), a finger
                    groove down each side; drawn out to its run, and leant up a stair
  handrail_bracket  a brass bracket holding the rail off the wall: a turned rose on the wall, a swept
                    arm out and up to a saddle under the rail, its pivot on the wall at the rail's
                    height
  sign_plate        a white enamel plate in a brass rim over a doorway, its pivot at its middle on the
                    wall: made a metre wide and SIGN_HIGH high, drawn out to its letters' width
                    (0.014 out)
  lifebelt          a lifebelt hung flat on a wall, four white bands on its red, its grab line seized
                    at each and hanging slack between, its pivot at its middle on the wall (0.68
                    across, 0.08 out)
"""

import math
import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    clear,
    cylinder,
    join,
    lathe,
    loft,
    mesh,
    moulded,
    move,
    part,
    prism,
    save,
    slab,
    spline,
    stage,
    strand,
    triangles,
    tube,
)

RAIL_OUT = 0.065
SIGN_HIGH = 0.15


def handrail(at):
    owner = part("handrail", at)
    # Half its section, from the middle of its flat under side up to its crown.
    half = [
        (0.0, -0.025),
        (0.0165, -0.025),
        (0.0205, -0.0225),
        (0.0225, -0.0175),
        (0.0215, -0.0125),
        (0.0175, -0.0085),
    ]
    half += [
        (0.0175, -0.0035),
        (0.0215, 0.0005),
        (0.0225, 0.0065),
        (0.0205, 0.0145),
        (0.0155, 0.0205),
        (0.008, 0.024),
        (0.0, 0.025),
    ]
    section = half + [(-y, z) for y, z in reversed(half[1:-1])]
    # Prism's first axis runs down along X.
    bar = prism([(-z, y) for y, z in section], 1.0, "X")
    mesh(owner, "Wood", move(bar, (0.0, -RAIL_OUT, 0.0)), 40.0)
    return owner


def handrail_bracket(at):
    owner = part("handrail_bracket", at)
    rose = [
        (0.0, 0.0),
        (0.028, 0.0),
        (0.029, 0.0015),
        (0.028, 0.004),
        (0.0235, 0.0055),
        (0.0205, 0.0042),
        (0.0165, 0.0058),
        (0.0115, 0.011),
        (0.0088, 0.017),
        (0.0, 0.017),
    ]
    bits = [move(lathe(rose, 18, "-Y"), (0.0, 0.0, -0.07))]
    line = spline(
        [
            (0.0, -0.012, -0.07),
            (0.0, -0.034, -0.0725),
            (0.0, -0.056, -0.064),
            (0.0, -RAIL_OUT, -0.046),
            (0.0, -RAIL_OUT, -0.031),
        ],
        3,
    )
    rows = []
    for index, point in enumerate(line):
        ahead = line[min(index + 1, len(line) - 1)] - line[max(index - 1, 0)]
        up = ahead.normalized().cross((1.0, 0.0, 0.0))
        share = index / (len(line) - 1)
        girth = 0.0084 - 0.003 * math.sin(math.pi * share)
        rows.append(
            [
                point
                + girth * math.cos(2 * math.pi * k / 8) * up
                + type(point)((girth * math.sin(2 * math.pi * k / 8), 0.0, 0.0))
                for k in range(8)
            ]
        )
    bits.append(loft(rows))
    bits.append(
        move(
            lathe([(0.006, 0.0), (0.011, 0.002), (0.011, 0.0055), (0.006, 0.0075)], 10),
            (0.0, -RAIL_OUT, -0.0375),
        )
    )
    bits.append(slab(-0.026, 0.026, -RAIL_OUT - 0.0135, -RAIL_OUT + 0.0135, -0.03, -0.0245, 0.002))
    for x in (-0.018, 0.018):
        bits.append(move(cylinder(0.0036, 0.002, 8, "-Z", 0.0006), (x, -RAIL_OUT, -0.03)))
    for angle in (90, 210, 330):
        spot = (
            0.0245 * math.cos(math.radians(angle)),
            -0.0045,
            -0.07 + 0.0245 * math.sin(math.radians(angle)),
        )
        bits.append(move(cylinder(0.0028, 0.0016, 6, "-Y"), spot))
    mesh(owner, "Brass", join(*bits), 45.0)
    return owner


def sign_plate(at):
    owner = part("sign_plate", at)
    half = SIGN_HIGH / 2
    rim = (
        (0.0, 0.0),
        (0.0, 0.0085),
        (0.0022, 0.0125),
        (0.0062, 0.014),
        (0.0096, 0.0125),
        (0.0118, 0.0095),
    )
    mesh(owner, "Brass", moulded(-0.5, 0.5, -half, half, rim), 45.0)
    # The enamel lies domed in its rim, its edge turned back where it was fired over.
    enamel = ((0.0, 0.009), (0.0018, 0.0112), (0.006, 0.0122))
    face = moulded(-0.4882, 0.4882, -half + 0.0118, half - 0.0118, enamel, filled=True)
    mesh(owner, "White", face, 35.0)
    return owner


def lifebelt(at):
    owner = part("lifebelt", at)
    outer, inner, depth = 0.33, 0.2, 0.076
    centre, thick = (outer + inner) / 2, (outer - inner) / 2
    steps, sides, wide = 56, 14, 5

    def ring(angle, swell):
        """The belt's section at an angle round it: an oval, a painted band a hair proud."""
        line = []
        for k in range(sides):
            turn = 2 * math.pi * k / sides
            out = centre + (thick + swell) * math.cos(turn)
            line.append(
                (
                    out * math.cos(angle),
                    -depth / 2 - 0.002 - (depth / 2 + swell) * math.sin(turn),
                    out * math.sin(angle),
                )
            )
        return line

    reds, whites = [], []
    quarter = steps // 4
    for side in range(4):
        middle = side * math.pi / 2
        first = middle - math.pi * wide / steps
        band = [ring(first + 2 * math.pi * k / steps, 0.0012) for k in range(wide + 1)]
        whites.append(loft(band, first=False, last=False))
        for end in (0, wide):
            # The canvas's turned edge, down to the red.
            angle = first + 2 * math.pi * end / steps
            whites.append(loft([ring(angle, 0.0012), ring(angle, -0.001)], first=False, last=False))
        start = first + 2 * math.pi * wide / steps
        reds.append(
            loft(
                [ring(start + 2 * math.pi * k / steps, 0.0) for k in range(quarter - wide + 1)],
                first=False,
                last=False,
            )
        )
    mesh(owner, "Signal", join(*reds), 60.0)
    mesh(owner, "White", join(*whites), 50.0)
    # The grab line, seized at each band, slack between: it hangs under its own weight.
    line, seizings = [], []
    for side in range(4):
        for k in range(12):
            share = k / 12
            angle = (side + share) * math.pi / 2
            slack = math.sin(math.pi * share)
            reach = outer + 0.0035 - 0.012 * slack
            line.append(
                (
                    reach * math.cos(angle),
                    -depth / 2 - 0.004 - 0.022 * slack,
                    reach * math.sin(angle) - 0.006 * slack,
                )
            )
        angle = side * math.pi / 2
        for shift in (-0.022, 0.0, 0.022):
            turn = []
            for k in range(14):
                round_ = 2 * math.pi * k / 14
                out = centre + (thick + 0.0045) * math.cos(round_)
                turn.append(
                    (
                        out * math.cos(angle + shift),
                        -depth / 2 - 0.002 - (depth / 2 + 0.002) * math.sin(round_),
                        out * math.sin(angle + shift),
                    )
                )
            seizings.append(tube(turn, 0.0024, 4, closed=True))
    line.append(line[0])
    mesh(owner, "Canvas", join(strand(line, 0.0062, 12.0), *seizings), 65.0)
    return owner


clear()
stage()
handrail((0.5, 0.0, 0.92))
handrail_bracket((0.1, 0.0, 0.92))
sign_plate((2.8, 0.0, 2.24))
lifebelt((2.8, 0.0, 1.35))
print(triangles())
if bpy.app.background:
    save("corridors")
