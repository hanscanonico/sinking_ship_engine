"""Her deck gear, built in Blender: exec this file in the live Blender (it reads kit.py beside it), or
run it headless, and it writes art/models/gear/gear.blend, which tools/export_assets.py exports as
assets/models/gear.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/gear.py

Each part dresses one blocker her data names for a piece of her gear or a part of one (`gear_fittings` says
which blocker is which part): the game sets it down on the blocker's foot, scaled along each axis
to the blocker's box, so its sides stand where the box's do and its top is the box's. A
part is made to the size most of her blockers of its kind have, given beside it here (L
along X, D along Y, H up Z; a round part's radius R), its pivot on the deck under the middle
of its footprint; a part with a front faces -Y, and a long one lies along X.

  capstan_bed      a warping capstan's round bedplate, its pawl rim and bolts (R 0.8125, H 0.125)
  capstan_barrel   its barrel over it, whelped and waisted under its drumhead, the bar
                   holes round the head and a brass cap (R 0.5, H 0.8125)
  gear_bedplate    a windlass's, a winch's or a cable holder's cast bedplate: a flanged
                   plate on its ribs (2.0 by 2.0, 0.25)
  steam_cylinder   an upright steam cylinder, lagged and banded, its valve chest to -Y and
                   its cover bolted (R 0.5, H 0.9375)
  windlass_case    the steam windlass's gearing between its cylinders: its gear case, its
                   main shaft along X and a cable lifter at each end under its brake band
                   (3.125 by 2.8125, 0.9375)
  winch_frame      the steam winch's gearing: two side frames, its barrel along X between
                   them, a spur wheel and a warping end outboard of each (2.4375 by 2.25, 1.0)
  wildcat          a cable holder's wildcat: a sprocket wheel about an upright spindle, its
                   brake drum and its cap (R 0.875, H 0.5)
  electric_winch   an electric cargo winch on its bedplate: its motor cased at one end, its
                   gear case, its barrel and a warping end along X (1.875 by 0.875, 1.0)
  crane_pedestal   an electric crane's pedestal: a tapered steel column on a flanged foot
                   under its slewing ring (R 0.4375, H 1.0)
  crane_house      its machinery house, which slews on it: plated, round-roofed, its jib's
                   heel lugs on its front (-Y), a door and a window on its sides (1.5 by 1.5, 1.5)
  crane_jib        its jib lowered level, a lattice of angle iron, its heel at -X and its head
                   sheave at +X (7.0 by 0.5, 0.375)
  crutch_post      the post its jib rests on, a plain steel pillar (R 0.1875, H 1.0); drawn
                   out to its height under its head
  crutch_head      the crutch the jib lies in, on the post's top (R 0.1875, H 0.25)
  docking_wheel    the docking bridge's steering wheel on its pedestal, the wheel on the
                   pedestal's front (-Y) (0.75 by 0.625, 1.25)
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    box,
    clear,
    cylinder,
    handwheel,
    hexagon,
    join,
    lathe,
    mesh,
    moulded,
    move,
    nut_on,
    part,
    prism,
    rivet,
    rounded,
    save,
    side_prism,
    slab,
    spline,
    stage,
    triangles,
    tube,
    turned,
)

HALF_TURN = Matrix.Rotation(math.pi, 4, "Z")


def about(count, make, start=0.0):
    """As many of a thing round an upright axis, each made for the way of +X."""
    made = []
    for step in range(count):
        made.append(
            move(make(), matrix=Matrix.Rotation(start + 2.0 * math.pi * step / count, 4, "Z"))
        )
    return made


def gear(radius, wide, teeth, bore=0.0, spokes=0, deep=0.03):
    """A cast gear about X, centred on X = 0: teeth round its rim, its web or its spokes to a hub."""
    outline = []
    for k in range(teeth):
        for share, reach in (
            (0.0, radius - deep),
            (0.18, radius - deep),
            (0.34, radius),
            (0.62, radius),
            (0.8, radius - deep),
        ):
            angle = 2.0 * math.pi * (k + share) / teeth
            outline.append((reach * math.cos(angle), reach * math.sin(angle)))
    bits = []
    if spokes:
        inner = radius - deep - 0.05
        ring = lathe(
            [
                (radius - deep + 0.001, -wide / 2),
                (radius - deep + 0.001, wide / 2),
                (inner, wide / 2),
                (inner, -wide / 2),
                (radius - deep + 0.001, -wide / 2),
            ],
            48,
            "X",
        )
        bits.append(ring)
        for k in range(teeth):
            angle = 2.0 * math.pi * (k + 0.5) / teeth
            tooth = side_prism(
                [
                    (-math.pi * radius / teeth * 0.62, radius - deep),
                    (math.pi * radius / teeth * 0.62, radius - deep),
                    (math.pi * radius / teeth * 0.36, radius),
                    (-math.pi * radius / teeth * 0.36, radius),
                ],
                wide,
                0.0,
                0.0,
            )
            bits.append(move(tooth, matrix=Matrix.Rotation(angle, 4, "X")))
        for k in range(spokes):
            arm = side_prism(
                [(-0.035, 0.05), (0.035, 0.05), (0.024, inner + 0.006), (-0.024, inner + 0.006)],
                wide * 0.45,
                0.0,
                0.006,
            )
            bits.append(move(arm, matrix=Matrix.Rotation(2.0 * math.pi * k / spokes, 4, "X")))
        hub = max(0.09, bore + 0.035)
        bits.append(
            lathe(
                [
                    (0.0, -wide * 0.7),
                    (hub - 0.006, -wide * 0.7),
                    (hub, -wide * 0.62),
                    (hub, wide * 0.62),
                    (hub - 0.006, wide * 0.7),
                    (0.0, wide * 0.7),
                ],
                24,
                "X",
            )
        )
    else:
        bits.append(side_prism(outline, wide, 0.0, 0.0))
        bits.append(
            lathe(
                [
                    (0.0, -wide * 0.75),
                    (radius * 0.42, -wide * 0.75),
                    (radius * 0.45, -wide * 0.6),
                    (radius * 0.45, wide * 0.6),
                    (radius * 0.42, wide * 0.75),
                    (0.0, wide * 0.75),
                ],
                20,
                "X",
            )
        )
    return join(*bits)


def bearing(x, y, z, radius, wide, foot):
    """A shaft's bearing on its pedestal, across X: its cap bolted, an oil cup on it."""
    half = radius + 0.045
    outline = [
        (-half - 0.06, foot),
        (half + 0.06, foot),
        (half + 0.06, foot + 0.03),
        (half, foot + 0.05),
        (half, z),
    ]
    outline += [
        (half * math.cos(a), z + half * math.sin(a))
        for a in (math.pi * k / 10 for k in range(1, 10))
    ]
    outline += [(-half, z), (-half, foot + 0.05), (-half - 0.06, foot + 0.03)]
    iron = [move(side_prism(outline, wide, 0.0, 0.008), (x, y, 0.0))]
    for side in (-1, 1):
        iron.append(
            slab(
                x - wide / 2,
                x + wide / 2,
                *sorted((y + side * (half - 0.01), y + side * (half + 0.035))),
                z - 0.03,
                z + 0.03,
                0.005,
            )
        )
        iron.append(nut_on((x, y + side * (half + 0.014), z + 0.03), 0.026, 0.01))
    cup = [
        (0.007, 0.0),
        (0.007, 0.012),
        (0.016, 0.015),
        (0.016, 0.034),
        (0.011, 0.038),
        (0.0, 0.039),
    ]
    return iron, move(lathe(cup, 12), (x, y, z + half - 0.003))


def capstan_bed(at):
    owner = part("capstan_bed", at)
    r, high = 0.8125, 0.125
    line = [
        (r, 0.0),
        (r, 0.034),
        (r - 0.006, 0.042),
        (r - 0.13, 0.05),
        (r - 0.15, 0.058),
        (0.61, 0.092),
        (0.6, 0.104),
        (0.6, 0.119),
        (0.594, high),
        (0.545, high),
        (0.54, high - 0.006),
        (0.54, high - 0.03),
        (0.0, high - 0.03),
    ]
    iron = [lathe(line, 64)]

    # The pawl rim: ratchet teeth round the barrel's foot for its pawls to drop into.
    def tooth():
        return move(
            prism(
                [(0.485, -0.045), (0.541, -0.06), (0.541, 0.06), (0.512, 0.055)],
                0.026,
                "Z",
                0.002,
                1,
            ),
            (0.0, 0.0, high - 0.018),
        )

    iron += about(24, tooth)
    iron += about(12, lambda: nut_on((r - 0.07, 0.0, 0.046), 0.042, 0.014))
    iron += about(
        12,
        lambda: move(
            prism(
                [(r - 0.2, 0.05), (r - 0.03, 0.046), (r - 0.05, 0.056), (r - 0.18, 0.086)],
                0.02,
                "-Y",
                0.003,
                1,
            ),
            (0.0, 0.0, 0.0),
        ),
        math.pi / 12,
    )
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def capstan_barrel(at):
    owner = part("capstan_barrel", at)
    r, high = 0.5, 0.8125
    iron = []
    barrel = [
        (0.0, 0.0),
        (0.436, 0.0),
        (0.44, 0.005),
        (0.44, 0.05),
        (0.434, 0.058),
        (0.4, 0.066),
        (0.355, 0.095),
        (0.322, 0.16),
        (0.302, 0.26),
        (0.298, 0.36),
        (0.306, 0.46),
        (0.33, 0.545),
        (0.36, 0.58),
    ]
    iron.append(lathe(barrel, 48))

    # The whelps: ribs down the barrel that bite the hawser, chafed bright on their edges by use.
    def whelp():
        shape = [
            (0.28, 0.066),
            (0.432, 0.07),
            (0.41, 0.1),
            (0.382, 0.17),
            (0.366, 0.27),
            (0.364, 0.37),
            (0.374, 0.46),
            (0.396, 0.54),
            (0.416, 0.578),
            (0.28, 0.578),
        ]
        return move(prism(shape, 0.062, "-Y", 0.012, 2), (0.0, 0.0, 0.0))

    iron += about(8, whelp)

    # Its pawls, hung on pins at the foot.
    def pawl():
        return move(
            prism(
                [(-0.05, -0.02), (0.05, -0.024), (0.07, 0.0), (0.05, 0.02), (-0.05, 0.024)],
                0.03,
                "Z",
                0.005,
                1,
            ),
            matrix=Matrix.Translation((0.462, 0.0, 0.028)) @ Matrix.Rotation(1.2, 4, "Z"),
        )

    iron += about(4, pawl, 0.39)
    # The drumhead: its rim moulded between two beads, bar holes square in it.
    head = [
        (0.0, 0.58),
        (r - 0.04, 0.58),
        (r - 0.012, 0.584),
        (r - 0.002, 0.594),
        (r - 0.002, 0.606),
        (r - 0.012, 0.613),
        (r - 0.012, 0.722),
        (r - 0.002, 0.729),
        (r - 0.002, 0.741),
        (r - 0.014, 0.752),
        (r - 0.06, 0.76),
        (0.27, 0.772),
        (0.0, 0.772),
    ]
    iron.append(lathe(head, 60))
    dark = []

    def rim_of_hole():
        frame = moulded(
            -0.05,
            0.05,
            0.6165,
            0.7185,
            (
                (0.0, 0.0),
                (0.0, 0.009),
                (0.003, 0.012),
                (0.012, 0.012),
                (0.0145, 0.007),
                (0.0145, -0.002),
            ),
            0.0,
            -1,
            0.008,
            2,
        )
        return move(
            frame,
            matrix=Matrix.Rotation(math.pi / 2, 4, "Z")
            @ Matrix.Translation((0.0, -r + 0.0125, 0.0)),
        )

    def hole():
        return move(
            slab(-0.036, 0.036, 0.0, 0.004, 0.6305, 0.7045, 0.0),
            matrix=Matrix.Rotation(math.pi / 2, 4, "Z")
            @ Matrix.Translation((0.0, -r + 0.0085, 0.0)),
        )

    iron += about(10, rim_of_hole)
    dark += about(10, hole)
    cap = [
        (0.262, 0.77),
        (0.262, 0.778),
        (0.256, 0.784),
        (0.225, 0.787),
        (0.215, 0.793),
        (0.16, 0.803),
        (0.06, 0.8105),
        (0.0, high),
    ]
    brass = [lathe(cap, 40)] + about(6, lambda: rivet((0.24, 0.0, 0.785), 0.009, "Z"))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bore", join(*dark), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def gear_bedplate(at):
    owner = part("gear_bedplate", at)
    long, deep, high = 2.0, 2.0, 0.25
    iron = [
        slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.035, 0.008),
        slab(
            -long / 2 + 0.1,
            long / 2 - 0.1,
            -deep / 2 + 0.1,
            deep / 2 - 0.1,
            0.035,
            high - 0.04,
            0.012,
        ),
        slab(
            -long / 2 + 0.05,
            long / 2 - 0.05,
            -deep / 2 + 0.05,
            deep / 2 - 0.05,
            high - 0.042,
            high - 0.012,
            0.008,
        ),
        slab(
            -long / 2 + 0.085,
            long / 2 - 0.085,
            -deep / 2 + 0.085,
            deep / 2 - 0.085,
            high - 0.013,
            high,
            0.005,
        ),
    ]
    # Webs down its sides under the top's lip, a holding-down bolt between each pair.
    for turn in range(4):
        way = Matrix.Rotation(turn * math.pi / 2, 4, "Z")
        for k in range(6):
            x = -0.78 + k * 0.312
            web = side_prism(
                [
                    (-deep / 2 + 0.101, 0.03),
                    (-deep / 2 + 0.012, 0.03),
                    (-deep / 2 + 0.012, 0.05),
                    (-deep / 2 + 0.06, high - 0.041),
                    (-deep / 2 + 0.101, high - 0.041),
                ],
                0.03,
                x,
                0.004,
            )
            iron.append(move(web, matrix=way))
            if k < 5:
                iron.append(
                    move(nut_on((x + 0.156, -deep / 2 + 0.05, 0.035), 0.042, 0.014), matrix=way)
                )
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def steam_cylinder(at):
    owner = part("steam_cylinder", at)
    r, high = 0.5, 0.9375
    body = 0.36
    line = [
        (body + 0.06, 0.0),
        (body + 0.06, 0.038),
        (body + 0.054, 0.045),
        (body + 0.012, 0.05),
        (body, 0.062),
        (body, high - 0.135),
        (body + 0.044, high - 0.128),
        (body + 0.05, high - 0.122),
        (body + 0.05, high - 0.099),
        (body + 0.0485, high - 0.0975),
    ]
    line += [
        (body + 0.05, high - 0.096),
        (body + 0.05, high - 0.073),
        (body + 0.044, high - 0.067),
        (body - 0.03, high - 0.063),
        (body - 0.05, high - 0.045),
        (0.11, high - 0.03),
        (0.0, high - 0.029),
    ]
    iron = [lathe(line, 48)]
    iron += about(14, lambda: nut_on((body + 0.02, 0.0, high - 0.067), 0.032, 0.01))
    iron += about(10, lambda: nut_on((body + 0.034, 0.0, 0.045), 0.03, 0.01))
    brass = []
    for z in (0.17, 0.42, 0.67):
        brass.append(
            lathe(
                [
                    (body, z - 0.017),
                    (body + 0.0065, z - 0.015),
                    (body + 0.0085, z),
                    (body + 0.0065, z + 0.015),
                    (body, z + 0.017),
                ],
                48,
            )
        )
    # Lagged in staves between its bands.
    iron += about(
        26, lambda: slab(body - 0.004, body + 0.0035, -0.0375, 0.0375, 0.064, high - 0.137, 0.0025)
    )
    # The valve chest on its front, its cover on studs, its spindle up out of its gland.
    top = high - 0.2
    iron.append(slab(-0.17, 0.17, -r + 0.024, -body + 0.05, 0.12, top, 0.014, 2))
    iron.append(slab(-0.195, 0.195, -r + 0.005, -r + 0.026, 0.1, top + 0.012, 0.005))
    for x, z in rounded(-0.172, 0.123, 0.172, top - 0.011, 0.01, 1):
        iron.append(move(hexagon(0.026, 0.013, "-Y", 0.0, 0.002), (x, -r + 0.0135, z)))
    for z in (0.3, 0.5):
        for x in (-0.172, 0.172):
            iron.append(move(hexagon(0.026, 0.013, "-Y", 0.0, 0.002), (x, -r + 0.0135, z)))
    gland = [
        (0.055, top - 0.005),
        (0.055, top + 0.03),
        (0.034, top + 0.036),
        (0.034, top + 0.07),
        (0.05, top + 0.075),
        (0.05, top + 0.092),
        (0.016, top + 0.096),
    ]
    brass.append(move(lathe(gland, 20), (0.0, -r + 0.085, 0.0)))
    bright = [move(cylinder(0.014, 0.2, 12, "Z", 0.002), (0.0, -r + 0.085, top - 0.005))]
    brass.append(
        lathe(
            [
                (0.075, high - 0.032),
                (0.075, high - 0.014),
                (0.05, high - 0.01),
                (0.044, high - 0.002),
                (0.0, high),
            ],
            24,
        )
    )
    # The steam pipe in at its back, flanged; a drain cock at its foot.
    pipe = spline(
        [
            (0.0, body - 0.03, high - 0.23),
            (0.0, r - 0.1, high - 0.232),
            (0.0, r - 0.06, high - 0.28),
            (0.0, r - 0.058, 0.3),
            (0.0, r - 0.058, 0.02),
        ],
        4,
    )
    iron.append(tube(pipe, 0.042, 16))
    iron.append(
        move(
            lathe([(0.0, 0.0), (0.057, 0.0), (0.057, 0.022), (0.042, 0.022)], 20),
            (0.0, r - 0.058, 0.33),
        )
    )
    for x in (-0.12, 0.12):
        y = -math.sqrt(body * body - x * x)
        brass.append(
            tube(
                [(x, y, 0.085), (x, y - 0.035, 0.085), (x, y - 0.045, 0.07), (x, y - 0.045, 0.045)],
                0.0095,
                8,
            )
        )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Bright", join(*bright), 45.0)
    return owner


def lifter(at_x, radius, width, at_z):
    """A cable lifter about a shaft along X: a wheel cupped to take the cable's links between flanges."""
    waist, half = radius * 0.72, width / 2
    line = [
        (0.0, -half),
        (radius * 0.35, -half),
        (radius * 0.4, -half + 0.02),
        (radius * 0.86, -half + 0.02),
        (radius * 0.9, -half),
        (radius - 0.008, -half),
        (radius, -half + 0.008),
        (radius, -half + 0.026),
        (radius - 0.01, -half + 0.036),
        (waist, -half + 0.085),
        (waist - 0.015, 0.0),
    ]
    bits = [lathe(line + [(a, -b) for a, b in reversed(line[:-1])], 44, "X")]
    for index in range(7):
        snug = [
            (-width * 0.34, waist - 0.02),
            (width * 0.34, waist - 0.02),
            (width * 0.3, radius * 0.9),
            (width * 0.13, radius * 0.96),
            (width * 0.08, radius * 0.86),
            (-width * 0.08, radius * 0.86),
            (-width * 0.13, radius * 0.96),
            (-width * 0.3, radius * 0.9),
        ]
        whelp = prism(snug, radius * 0.27, "-Y", 0.012, 1)
        bits.append(move(whelp, matrix=Matrix.Rotation(2.0 * math.pi * index / 7, 4, "X")))
    return move(join(*bits), (at_x, 0.0, at_z))


def windlass_case(at):
    owner = part("windlass_case", at)
    long = 3.125
    axis = 0.5
    iron, dark, brass, bright = [], [], [], []
    # Its sole, the gear case under a round hood split at the shaft, its joint bolted.
    iron.append(slab(-0.78, 0.78, -1.39, 1.39, 0.0, 0.05, 0.008))
    case = [(-0.9, 0.05), (0.9, 0.05), (0.9, 0.42), (0.86, 0.5)]
    iron.append(side_prism([*case, (-0.86, 0.5), (-0.9, 0.42)], 1.5, 0.0, 0.02))
    hood = [
        (0.44 * math.cos(math.pi * k / 20), axis + 0.42 * math.sin(math.pi * k / 20))
        for k in range(21)
    ]
    iron.append(side_prism(hood, 1.44, 0.0, 0.016))
    iron.append(slab(-0.77, 0.77, -0.52, 0.52, axis - 0.01, axis + 0.022, 0.005))
    for x in (-0.36, 0.0, 0.36):
        ribs = [
            (0.452 * math.cos(math.pi * k / 20), axis + 0.432 * math.sin(math.pi * k / 20))
            for k in range(21)
        ]
        iron.append(side_prism(ribs, 0.05, x, 0.005))
    for k in range(9):
        for y in (-0.485, 0.485):
            iron.append(nut_on((-0.7 + k * 0.175, y, axis + 0.022), 0.032, 0.01))
    brass.append(slab(-0.13, 0.13, -0.918, -0.896, 0.2, 0.32, 0.004))
    # The brackets out fore and aft to the sole's ends, bracing the case.
    for y in (-1.0, 1.0):
        for x in (-0.6, 0.0, 0.6):
            iron.append(
                side_prism(
                    [
                        (y * 0.89, 0.05),
                        (y * 1.35, 0.05),
                        (y * 1.35, 0.09),
                        (y * 1.12, 0.16),
                        (y * 0.95, 0.32),
                        (y * 0.89, 0.45),
                    ],
                    0.045,
                    x,
                    0.006,
                )
            )
            iron.append(nut_on((x + 0.11, y * 1.32, 0.05), 0.045, 0.014))
            iron.append(nut_on((x - 0.11, y * 1.32, 0.05), 0.045, 0.014))
    # The main shaft along X in a bearing at each end, a cable lifter outboard of each, its brake band
    # round a drum with the screw that sets it up.
    bright.append(
        move(cylinder(0.075, long - 0.04, 24, "X", 0.01), (-(long - 0.04) / 2, 0.0, axis))
    )
    for side in (-1.0, 1.0):
        blocks, cup = bearing(side * 0.93, 0.0, axis, 0.085, 0.17, 0.0)
        iron += blocks
        brass.append(cup)
        iron.append(lifter(side * 1.38, 0.42, 0.33, axis))
        x = side * 1.12
        drum = [
            (0.0, -0.075),
            (0.37, -0.075),
            (0.37, -0.058),
            (0.34, -0.052),
            (0.34, 0.052),
            (0.37, 0.058),
            (0.37, 0.075),
            (0.0, 0.075),
        ]
        iron.append(move(lathe(drum, 44, "X"), (x, 0.0, axis)))
        band_ = [(0.342, -0.046), (0.354, -0.046), (0.354, 0.046), (0.342, 0.046)]
        dark.append(move(lathe([*band_, band_[0]], 44, "X"), (x, 0.0, axis)))
        dark.append(slab(x - 0.044, x + 0.044, -0.4, -0.34, axis - 0.02, axis + 0.05, 0.006))
        bright.append(tube([(x, -0.385, axis - 0.02), (x, -0.385, 0.12)], 0.016, 10))
        iron.append(slab(x - 0.05, x + 0.05, -0.44, -0.33, 0.0, 0.13, 0.008))
        rim, arms, hub = handwheel(0.105, 4, 0.009)
        lift = Matrix.Translation((x, -0.385, axis + 0.13))
        bright.append(tube([(x, -0.385, axis + 0.04), (x, -0.385, axis + 0.12)], 0.013, 10))
        iron += [move(bit, matrix=lift) for bit in (rim, *arms, hub)]
    # The pinion's shaft over the case, out to the cylinders' cranks.
    bright.append(
        move(cylinder(0.05, long - 0.24, 20, "X", 0.006), (-(long - 0.24) / 2, -0.62, 0.74))
    )
    for side in (-1.0, 1.0):
        blocks, cup = bearing(side * 0.62, -0.62, 0.74, 0.055, 0.12, 0.49)
        iron += blocks
        brass.append(cup)
        disc = [
            (0.0, -0.035),
            (0.05, -0.05),
            (0.16, -0.035),
            (0.165, -0.028),
            (0.165, 0.028),
            (0.16, 0.035),
            (0.05, 0.05),
            (0.0, 0.05),
        ]
        iron.append(move(lathe(disc, 32, "X"), (side * 1.36, -0.62, 0.74)))
        bright.append(move(cylinder(0.03, 0.09, 16, "X", 0.004), (side * 1.4 - 0.045, -0.62, 0.84)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Plate", join(*dark), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Bright", join(*bright), 45.0)
    return owner


def winch_frame(at):
    owner = part("winch_frame", at)
    long = 2.4375
    axis = 0.5
    iron, bright, brass, canvas = [], [], [], []
    # The side frames: cast plates, a flange round each, lightened by two eyes.
    outline = [
        (-1.0, 0.0),
        (1.0, 0.0),
        (1.0, 0.055),
        (0.88, 0.08),
        (0.79, 0.2),
        (0.72, 0.62),
        (0.66, 0.76),
        (0.52, 0.86),
        (0.2, 0.93),
        (-0.1, 0.95),
        (-0.42, 0.92),
        (-0.64, 0.82),
        (-0.8, 0.6),
        (-0.86, 0.2),
        (-0.9, 0.08),
        (-1.0, 0.055),
    ]
    for side in (-1, 1):
        x = side * 0.75
        iron.append(side_prism(outline, 0.045, x, 0.006))
        edge = [(y * 0.985, z * 0.985 + 0.004) for y, z in outline]
        lip = tube([(x, y, z) for y, z in edge], 0.016, 6, closed=True)
        iron.append(lip)
        for y, z, reach in ((-0.5, 0.3, 0.13), (0.3, 0.3, 0.13)):
            iron.append(
                move(
                    tube(
                        [
                            (
                                0.0,
                                reach * math.cos(2 * math.pi * k / 20),
                                reach * math.sin(2 * math.pi * k / 20),
                            )
                            for k in range(20)
                        ],
                        0.017,
                        6,
                        closed=True,
                    ),
                    (x, y, z),
                )
            )
        for y in (-0.94, 0.94):
            iron.append(slab(x - 0.07, x + 0.07, y - 0.06, y + 0.06, 0.0, 0.028, 0.005))
            iron.append(nut_on((x + 0.045 * side, y, 0.028), 0.036, 0.012))
        for y, z, reach in ((-0.1, axis, 0.13), (0.55, 0.62, 0.085)):
            boss = [
                (0.0, -0.05),
                (reach - 0.008, -0.05),
                (reach, -0.042),
                (reach, 0.042),
                (reach - 0.008, 0.05),
                (0.0, 0.05),
            ]
            iron.append(move(lathe(boss, 28, "X"), (x, y, z)))
            brass.append(
                move(
                    lathe(
                        [
                            (0.0, -0.057),
                            (reach * 0.62, -0.057),
                            (reach * 0.62, 0.057),
                            (0.0, 0.057),
                        ],
                        24,
                        "X",
                    ),
                    (x, y, z),
                )
            )
    # Stays between them, nutted outside.
    for y, z in ((-0.86, 0.1), (0.86, 0.1), (0.56, 0.8), (-0.62, 0.77)):
        bright.append(move(cylinder(0.024, 1.6, 12, "X"), (-0.8, y, z)))
        for side in (-1, 1):
            iron.append(
                move(hexagon(0.06, 0.028, "X", 0.0, 0.004), (0.772 if side > 0 else -0.8, y, z))
            )
    # The barrel between the frames, flanged, turns of the runner laid on it.
    barrel = [
        (0.0, -0.57),
        (0.05, -0.57),
        (0.37, -0.565),
        (0.38, -0.555),
        (0.38, -0.535),
        (0.37, -0.525),
        (0.27, -0.515),
        (0.258, -0.5),
        (0.258, 0.6),
        (0.27, 0.615),
        (0.37, 0.625),
        (0.38, 0.635),
        (0.38, 0.655),
        (0.37, 0.665),
        (0.0, 0.665),
    ]
    iron.append(move(lathe(barrel, 44, "X"), (0.0, -0.1, axis)))
    coil, rope = [], 0.0165
    laps = 17
    for k in range(laps * 16 + 1):
        angle = 2 * math.pi * k / 16
        coil.append(
            (
                -0.478 + rope * 2.04 * k / 16,
                -0.1 + (0.258 + rope) * math.cos(angle),
                axis + (0.258 + rope) * math.sin(angle),
            )
        )
    canvas.append(tube(coil, rope, 6))
    # The main shaft through, a whelped warping end outboard of each frame.
    bright.append(
        move(cylinder(0.055, long - 0.02, 20, "X", 0.006), (-(long - 0.02) / 2, -0.1, axis))
    )
    for side in (-1, 1):
        end = [
            (0.0, 0.0),
            (0.225, 0.0),
            (0.24, 0.008),
            (0.24, 0.024),
            (0.222, 0.036),
            (0.18, 0.07),
            (0.152, 0.14),
            (0.146, 0.21),
            (0.158, 0.275),
            (0.2, 0.32),
            (0.222, 0.332),
            (0.222, 0.35),
            (0.21, 0.36),
            (0.09, 0.362),
            (0.075, 0.372),
            (0.0, 0.376),
        ]
        gypsy = [lathe(end, 36, "X")]
        for k in range(6):
            rib = prism(
                [
                    (0.05, 0.13),
                    (0.05, 0.192),
                    (0.12, 0.166),
                    (0.21, 0.16),
                    (0.3, 0.186),
                    (0.3, 0.13),
                ],
                0.04,
                "-Y",
                0.008,
                1,
            )
            gypsy.append(move(rib, matrix=Matrix.Rotation(2 * math.pi * k / 6, 4, "X")))
        turn = Matrix.Translation((side * 0.825, -0.1, axis)) @ (
            Matrix.Identity(4) if side > 0 else HALF_TURN
        )
        iron.append(move(join(*gypsy), matrix=turn))
    # The spur wheel inside the left frame, its pinion's shaft forward of it.
    iron.append(move(gear(0.44, 0.07, 48, 0.06, 6), (-0.655, -0.1, axis)))
    bright.append(
        move(cylinder(0.038, long - 0.3, 16, "X", 0.004), (-(long - 0.3) / 2, 0.55, 0.62))
    )
    iron.append(move(gear(0.228, 0.075, 24), (-0.655, 0.55, 0.62)))
    # A brake pedal's lever and the steam stop's wheel on the right frame.
    iron.append(tube([(0.83, 0.55, 0.62), (0.83, 0.75, 0.4), (0.83, 0.93, 0.24)], 0.016, 8))
    iron.append(slab(0.78, 0.9, 0.9, 1.0, 0.215, 0.235, 0.005))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 45.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Canvas", join(*canvas), 60.0)
    return owner


def wildcat(at):
    owner = part("wildcat", at)
    r, high = 0.875, 0.5
    iron = []
    # The brake drum on the bedplate, the sprocket over it, the cap over that.
    iron.append(
        lathe(
            [
                (0.0, 0.0),
                (0.74, 0.0),
                (0.75, 0.008),
                (0.75, 0.022),
                (0.742, 0.03),
                (0.712, 0.034),
                (0.712, 0.132),
                (0.742, 0.136),
                (0.75, 0.144),
                (0.75, 0.156),
                (0.742, 0.162),
                (0.0, 0.162),
            ],
            64,
        )
    )
    wheel = [
        (0.6, 0.162),
        (r - 0.05, 0.166),
        (r - 0.012, 0.176),
        (r, 0.19),
        (r, 0.206),
        (r - 0.012, 0.217),
        (0.7, 0.243),
        (0.62, 0.262),
        (0.6, 0.29),
        (0.62, 0.318),
        (0.7, 0.337),
        (r - 0.012, 0.363),
        (r, 0.374),
        (r, 0.39),
        (r - 0.012, 0.404),
        (r - 0.06, 0.414),
        (0.66, 0.418),
        (0.6, 0.41),
        (0.36, 0.41),
    ]
    iron.append(lathe(wheel, 64))

    def whelp():
        plan = [
            (0.58, -0.085),
            (0.76, -0.066),
            (0.8, -0.03),
            (0.8, 0.03),
            (0.76, 0.066),
            (0.58, 0.085),
        ]
        return move(prism(plan, 0.12, "Z", 0.018, 2), (0.0, 0.0, 0.29))

    iron += about(6, whelp)
    iron += about(
        6,
        lambda: move(
            prism([(0.3, -0.05), (0.63, -0.035), (0.63, 0.035), (0.3, 0.05)], 0.02, "Z", 0.006, 1),
            (0.0, 0.0, 0.417),
        ),
        math.pi / 6,
    )
    iron += about(12, lambda: nut_on((0.62, 0.0, 0.417), 0.034, 0.01), math.pi / 12)
    cap = [
        (0.37, 0.41),
        (0.37, 0.43),
        (0.362, 0.44),
        (0.31, 0.446),
        (0.3, 0.456),
        (0.24, 0.48),
        (0.12, 0.494),
        (0.0, high),
    ]
    iron.append(lathe(cap, 44))
    iron += about(8, lambda: nut_on((0.335, 0.0, 0.443), 0.03, 0.009))
    dark = [
        lathe([(0.713, 0.042), (0.728, 0.042), (0.728, 0.124), (0.713, 0.124), (0.713, 0.042)], 64)
    ]
    dark.append(slab(-0.05, 0.05, -0.79, -0.72, 0.05, 0.116, 0.006))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Plate", join(*dark), 40.0)
    return owner


def electric_winch(at):
    owner = part("electric_winch", at)
    long, deep = 1.875, 0.875
    axis = 0.55
    iron, white, brass, bright, canvas = [], [], [], [], []
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.045, 0.008))
    iron.append(
        slab(
            -long / 2 + 0.03, long / 2 - 0.03, -deep / 2 + 0.03, deep / 2 - 0.03, 0.045, 0.08, 0.01
        )
    )
    for x in (-0.88, -0.3, 0.3, 0.88):
        for y in (-0.38, 0.38):
            iron.append(nut_on((x, y, 0.078), 0.034, 0.011))
    # The motor at -X, its casing ribbed, its end shields bolted, on cast feet.
    x0 = -long / 2 + 0.012
    motor = [
        (0.0, 0.0),
        (0.09, 0.0),
        (0.1, 0.012),
        (0.24, 0.03),
        (0.29, 0.05),
        (0.31, 0.058),
        (0.335, 0.06),
        (0.335, 0.085),
        (0.318, 0.09),
        (0.318, 0.5),
        (0.335, 0.505),
        (0.335, 0.53),
        (0.31, 0.532),
        (0.29, 0.54),
        (0.15, 0.575),
        (0.0, 0.58),
    ]
    white.append(move(lathe(motor, 44, "X"), (x0, 0.0, axis)))
    for k in range(20):
        fin = slab(0.1, 0.49, -0.006, 0.006, 0.312, 0.333, 0.002)
        white.append(
            move(
                fin,
                matrix=Matrix.Translation((x0, 0.0, axis))
                @ Matrix.Rotation(2 * math.pi * (k + 0.5) / 20, 4, "X"),
            )
        )
    for x in (x0 + 0.12, x0 + 0.46):
        white.append(
            side_prism(
                [
                    (-0.33, 0.08),
                    (0.33, 0.08),
                    (0.33, 0.105),
                    (0.26, 0.13),
                    (0.22, 0.32),
                    (-0.22, 0.32),
                    (-0.26, 0.13),
                    (-0.33, 0.105),
                ],
                0.07,
                x,
                0.008,
            )
        )
    heads = [
        move(hexagon(0.024, 0.012, "X", 0.0, 0.002), (0.0, 0.31 * math.cos(a), 0.31 * math.sin(a)))
        for a in (2 * math.pi * k / 10 for k in range(10))
    ]
    iron.append(move(join(*heads), matrix=Matrix.Translation((x0 + 0.062, 0.0, axis)) @ HALF_TURN))
    brass.append(slab(x0 + 0.21, x0 + 0.37, -0.338, -0.324, axis - 0.05, axis + 0.05, 0.002))
    eye = tube(
        [
            (0.032 * math.cos(2 * math.pi * k / 14), 0.0, 0.032 * math.sin(2 * math.pi * k / 14))
            for k in range(14)
        ],
        0.0105,
        8,
        closed=True,
    )
    iron.append(move(eye, (x0 + 0.29, 0.0, axis + 0.356)))
    # The gear case in the middle, split at the shaft; the barrel and the warping end along +X.
    iron.append(
        side_prism(
            [(-0.36, 0.08), (0.36, 0.08), (0.4, 0.14), (0.4, axis)]
            + [
                (0.4 * math.cos(math.pi * k / 18), axis + 0.4 * math.sin(math.pi * k / 18))
                for k in range(1, 18)
            ]
            + [(-0.4, axis), (-0.4, 0.14)],
            0.27,
            -0.155,
            0.02,
        )
    )
    iron.append(slab(-0.3, -0.01, -0.43, 0.43, axis - 0.022, axis + 0.022, 0.006))
    for x in (-0.255, -0.155, -0.055):
        for y in (-0.414, 0.414):
            iron.append(move(hexagon(0.022, 0.012, "Z", 0.0, 0.002), (x, y, axis + 0.022)))
    iron.append(
        lathe(
            [(0.0, 0.0), (0.05, 0.0), (0.05, 0.016), (0.03, 0.022), (0.03, 0.046), (0.0, 0.05)], 18
        )
    )
    move(iron[-1], (-0.155, 0.0, axis + 0.398))
    barrel = [
        (0.0, 0.01),
        (0.31, 0.014),
        (0.32, 0.022),
        (0.32, 0.04),
        (0.31, 0.05),
        (0.225, 0.062),
        (0.215, 0.075),
        (0.215, 0.525),
        (0.225, 0.538),
        (0.31, 0.55),
        (0.32, 0.56),
        (0.32, 0.578),
        (0.31, 0.586),
        (0.0, 0.59),
    ]
    iron.append(move(lathe(barrel, 40, "X"), (0.0, 0.0, axis)))
    coil, rope = [], 0.0135
    for k in range(16 * 16 + 1):
        angle = 2 * math.pi * k / 16
        coil.append(
            (
                0.09 + rope * 2.0 * k / 16,
                (0.215 + rope) * math.cos(angle),
                axis + (0.215 + rope) * math.sin(angle),
            )
        )
    canvas.append(tube(coil, rope, 6))
    blocks, cup = bearing(0.63, 0.0, axis, 0.06, 0.07, 0.08)
    iron += blocks
    brass.append(cup)
    end = [
        (0.0, 0.0),
        (0.165, 0.0),
        (0.172, 0.008),
        (0.172, 0.02),
        (0.15, 0.036),
        (0.122, 0.09),
        (0.118, 0.15),
        (0.13, 0.195),
        (0.17, 0.222),
        (0.182, 0.232),
        (0.182, 0.248),
        (0.172, 0.257),
        (0.07, 0.262),
        (0.0, 0.265),
    ]
    iron.append(move(lathe(end, 32, "X"), (0.672, 0.0, axis)))
    bright.append(move(cylinder(0.045, 0.72, 18, "X"), (-0.02, 0.0, axis)))
    # The controller beside the motor: a drum case, its handle over a notched plate.
    cx, cy = -0.415, -0.33
    white.append(
        move(
            lathe(
                [
                    (0.085, 0.08),
                    (0.085, 0.1),
                    (0.072, 0.108),
                    (0.072, 0.4),
                    (0.08, 0.406),
                    (0.08, 0.42),
                    (0.0, 0.43),
                ],
                24,
            ),
            (cx + 0.02, cy, 0.0),
        )
    )
    brass.append(
        move(
            prism(
                [(-0.008, -0.012), (0.075, -0.008), (0.075, 0.008), (-0.008, 0.012)],
                0.012,
                "Z",
                0.003,
                1,
            ),
            (cx + 0.02, cy, 0.442),
        )
    )
    brass.append(
        move(
            turned([(0.009, 0.0), (0.014, 0.02), (0.011, 0.05), (0.0, 0.058)], 10, 2),
            (cx + 0.085, cy, 0.446),
        )
    )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Bright", join(*bright), 45.0)
    mesh(owner, "Canvas", join(*canvas), 60.0)
    return owner


def crane_pedestal(at):
    owner = part("crane_pedestal", at)
    r, high = 0.4375, 1.0
    line = [
        (r, 0.0),
        (r, 0.026),
        (r - 0.006, 0.034),
        (0.335, 0.04),
        (0.318, 0.055),
        (0.306, 0.1),
        (0.268, high - 0.2),
        (0.27, high - 0.15),
        (0.3, high - 0.1),
        (0.35, high - 0.078),
        (r - 0.006, high - 0.072),
        (r, high - 0.066),
        (r, high - 0.044),
        (r - 0.006, high - 0.038),
    ]
    line += [
        (r - 0.012, high - 0.036),
        (r - 0.012, high - 0.03),
        (r - 0.004, high - 0.028),
        (r, high - 0.022),
        (r, high - 0.006),
        (r - 0.006, high),
        (0.0, high),
    ]
    white = [lathe(line, 56)]
    white += about(12, lambda: nut_on((r - 0.045, 0.0, 0.034), 0.036, 0.012))
    white += about(
        12,
        lambda: move(
            prism(
                [(0.26, 0.034), (r - 0.02, 0.034), (r - 0.02, 0.048), (0.318, 0.2), (0.26, 0.2)],
                0.016,
                "-Y",
                0.003,
                1,
            ),
            (0.0, 0.0, 0.0),
        ),
        math.pi / 12,
    )
    white += about(
        18, lambda: move(hexagon(0.026, 0.014, "-Z", 0.0, 0.002), (r - 0.03, 0.0, high - 0.071))
    )
    # A riveted butt down its back, an access plate on its front.
    for side in (-1, 1):
        for k in range(8):
            z = 0.24 + k * 0.066
            white.append(rivet((side * 0.022, 0.2975 - 0.049 * (z - 0.1), z), 0.009, "Y"))
    plate = moulded(
        -0.085,
        0.085,
        0.32,
        0.6,
        ((0.0, -0.012), (0.0, 0.004), (0.003, 0.0065), (0.008, 0.0065)),
        -0.297,
        -1,
        0.02,
        3,
        True,
    )
    white.append(plate)
    mesh(owner, "White", join(*white), 40.0)
    return owner


def crane_house(at):
    owner = part("crane_house", at)
    size = 1.5
    half = size / 2
    side, front, back = half - 0.03, -half + 0.12, half
    wall, rise = size - 0.3, 0.3
    white, iron, dark, brass = [], [], [], []
    # Its plating, rounded at its after corners; the roof cambered fore and aft, its eaves lipped.
    plan = [(-side, front), (side, front), (side, back - 0.12)]
    plan += [
        (side - 0.12 + 0.12 * math.cos(a), back - 0.12 + 0.12 * math.sin(a))
        for a in (math.pi / 2 * k / 6 for k in range(1, 7))
    ]
    plan += [
        (-side + 0.12 + 0.12 * math.cos(a), back - 0.12 + 0.12 * math.sin(a))
        for a in (math.pi / 2 + math.pi / 2 * k / 6 for k in range(7))
    ]
    white.append(move(prism(plan, wall - 0.01, "Z"), (0.0, 0.0, wall / 2 - 0.005)))

    def camber(y):
        share = (y - (front + back) / 2) / ((back - front) / 2)
        return wall + rise * math.sqrt(max(0.0, 1.0 - min(1.0, abs(share)) ** 2.3))

    lines = [front + (back - front) * (0.5 - 0.5 * math.cos(math.pi * k / 18)) for k in range(19)]
    roof = [(y, camber(y)) for y in lines]
    white.append(
        side_prism([(front, wall - 0.01), *roof, (back, wall - 0.01)], 2 * side - 0.02, 0.0, 0.012)
    )
    for x in (-side + 0.012, -0.24, 0.24, side - 0.012):
        strip = [(y, min(size, z + 0.0055)) for y, z in roof] + [
            (y, z - 0.012) for y, z in reversed(roof)
        ]
        white.append(side_prism(strip, 0.035, x, 0.0))
    # An angle round its foot, riveted; a rain strip round its eaves.
    for turn, reach, wide in (
        (0.0, -front, side),
        (math.pi / 2, side, 0.0),
        (-math.pi / 2, side, 0.0),
        (math.pi, back, side),
    ):
        way = Matrix.Rotation(turn, 4, "Z")
        a, b = (
            (-wide, wide)
            if wide
            else ((front, back - 0.12) if turn > 0 else (-back + 0.12, -front))
        )
        proud = 0.012 if turn != math.pi else -0.003
        iron.append(move(slab(a, b, -reach - proud, -reach + 0.01, 0.0, 0.075, 0.003), matrix=way))
        for k in range(12):
            head = rivet((a + 0.05 + (b - a - 0.1) * k / 11, -reach - proud, 0.05), 0.008)
            iron.append(move(head, matrix=way))
    # The heel lugs on its front, the jib's pin through them, a sheave between for the hoist rope.
    for x in (-0.22, 0.22):
        lug = [
            (front + 0.002, 0.34),
            (front + 0.002, 0.88),
            (front - 0.04, 0.84),
            (-half + 0.025, 0.7),
            (-half, 0.64),
            (-half, 0.56),
            (-half + 0.025, 0.5),
        ]
        for shift in (-0.03, 0.03):
            white.append(side_prism(lug, 0.018, x + shift, 0.004))
        white.append(slab(x - 0.075, x + 0.075, front - 0.012, front + 0.002, 0.32, 0.9, 0.003))
        for z in (0.36, 0.86):
            for a in (-0.055, 0.055):
                white.append(rivet((x + a, front - 0.012, z), 0.01))
    iron.append(move(cylinder(0.034, 0.62, 18, "X", 0.005), (-0.31, -half + 0.06, 0.6)))
    lead = [
        (0.03, -0.03),
        (0.085, -0.03),
        (0.09, -0.024),
        (0.068, 0.0),
        (0.09, 0.024),
        (0.085, 0.03),
        (0.03, 0.03),
    ]
    iron.append(move(lathe(lead, 28, "X"), (0.0, front - 0.02, wall - 0.13)))
    for x in (-0.05, 0.05):
        white.append(
            side_prism(
                [
                    (front + 0.002, wall - 0.24),
                    (front - 0.055, wall - 0.17),
                    (front - 0.055, wall - 0.09),
                    (front + 0.002, wall - 0.03),
                ],
                0.014,
                x,
                0.003,
            )
        )
    # A window each side in its brass rim, a door on the starboard side with its hinges and its lever.
    for turn in (math.pi / 2, -math.pi / 2):
        way = Matrix.Rotation(turn, 4, "Z")
        middle = -0.2 if turn > 0 else 0.2
        rim = (
            (0.0, 0.0),
            (0.0, 0.006),
            (0.004, 0.011),
            (0.018, 0.012),
            (0.024, 0.008),
            (0.026, 0.002),
        )
        brass.append(
            move(
                moulded(middle - 0.18, middle + 0.18, 0.72, 1.03, rim, -side, -1, 0.05, 5),
                matrix=way,
            )
        )
        dark.append(
            move(
                moulded(
                    middle - 0.156,
                    middle + 0.156,
                    0.744,
                    1.006,
                    ((0.0, 0.0025), (0.001, 0.0025)),
                    -side,
                    -1,
                    0.03,
                    5,
                    True,
                ),
                matrix=way,
            )
        )
    way = Matrix.Rotation(math.pi / 2, 4, "Z")
    door = (
        (0.0, 0.0),
        (0.0, 0.008),
        (0.004, 0.012),
        (0.05, 0.012),
        (0.058, 0.0085),
        (0.066, 0.0085),
    )
    white.append(move(moulded(0.08, 0.62, 0.1, 1.08, door, -side, -1, 0.06, 4, True), matrix=way))
    for z in (0.28, 0.9):
        iron.append(
            move(cylinder(0.011, 0.1, 10, "Z", 0.002, z - 0.05), (side + 0.012, 0.632, 0.0))
        )
        iron.append(
            move(
                slab(0.5, 0.632, -side - 0.017, -side - 0.01, z - 0.02, z + 0.02, 0.002), matrix=way
            )
        )
    brass.append(
        move(
            move(
                lathe(
                    [
                        (0.0, 0.0),
                        (0.024, 0.0),
                        (0.022, 0.004),
                        (0.01, 0.007),
                        (0.009, 0.014),
                        (0.0, 0.014),
                    ],
                    14,
                    "-Y",
                ),
                (0.14, -side - 0.012, 0.58),
            ),
            matrix=way,
        )
    )
    brass.append(
        move(slab(0.13, 0.21, -side - 0.028, -side - 0.02, 0.572, 0.588, 0.003), matrix=way)
    )
    # Louvres low on her port side for the resistances.
    way = Matrix.Rotation(-math.pi / 2, 4, "Z")
    for k in range(6):
        z = 0.24 + k * 0.05
        blade = side_prism(
            [(-side, z + 0.03), (-side - 0.016, z + 0.004), (-side - 0.016, z), (-side, z)],
            0.34,
            -0.35,
            0.0,
        )
        white.append(move(blade, matrix=way))
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Dark", join(*dark), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def angle_bar(start, end, leg=0.05, thick=0.008, up=(0.0, 0.0, 1.0), out=(0.0, 1.0, 0.0)):
    """An angle iron between two points: one leg along up, one along out."""
    start, end, up, out = Vector(start), Vector(end), Vector(up), Vector(out)
    run = end - start
    length = run.length
    bar = join(
        box((length, thick, leg), (length / 2, thick / 2, leg / 2)),
        box((length, leg - thick, thick), (length / 2, thick + (leg - thick) / 2, thick / 2)),
    )
    x = run.normalized()
    z = (up - x * up.dot(x)).normalized()
    y = z.cross(x)
    if y.dot(out) < 0:
        y = -y
    frame = Matrix(
        ((x.x, y.x, z.x, start.x), (x.y, y.y, z.y, start.y), (x.z, y.z, z.z, start.z), (0, 0, 0, 1))
    )
    return move(bar, matrix=frame)


def crane_jib(at):
    owner = part("crane_jib", at)
    long, wide, high = 7.0, 0.5, 0.375
    x0, x1 = -long / 2, long / 2
    white, iron = [], []
    foot, head = x0 + 0.35, x1 - 0.3

    def half(x):
        """Half its breadth at a place along it: it narrows to its head."""
        return (wide / 2 - 0.02) * (1.0 - 0.36 * max(0.0, (x - foot) / (head - foot)))

    # Four chords of angle iron, their legs turned in.
    for side in (-1.0, 1.0):
        for top in (0.0, 1.0):
            z = high - 0.012 if top else 0.012
            white.append(
                angle_bar(
                    (foot, side * half(foot), z),
                    (head, side * half(head), z),
                    0.055,
                    0.007,
                    (0.0, 0.0, -1.0 if top else 1.0),
                    (0.0, -side, 0.0),
                )
            )
    # Flat-bar lacing between them in zigzags on all four faces, a gusset riveted at every joint.
    bays = 14
    for k in range(bays):
        a, b = foot + (head - foot) * k / bays, foot + (head - foot) * (k + 1) / bays
        rising = k % 2 == 0
        for side in (-1.0, 1.0):
            low, up = (0.035, high - 0.035) if rising else (high - 0.035, 0.035)
            white.append(
                flat_bar(
                    (a, side * (half(a) - 0.0105), low),
                    (b, side * (half(b) - 0.0105), up),
                    0.03,
                    0.006,
                    (0.0, side, 0.0),
                )
            )
            z = 0.035 if rising else high - 0.035
            white.append(
                slab(
                    a - 0.04,
                    a + 0.04,
                    *sorted((side * (half(a) - 0.0145), side * (half(a) - 0.0075))),
                    z - 0.028,
                    z + 0.028,
                    0.0,
                )
            )
            white.append(rivet((a, side * (half(a) + 0.0), z), 0.009, "Y" if side > 0 else "-Y"))
        for z in (0.021, high - 0.021):
            left, right = (
                (-half(a) + 0.03, half(b) - 0.03) if rising else (half(a) - 0.03, -half(b) + 0.03)
            )
            white.append(flat_bar((a, left, z), (b, right, z), 0.026, 0.005, (0.0, 0.0, 1.0)))
        if k % 4 == 0:
            white.append(
                tube([(a, -half(a) + 0.01, 0.03), (a, half(a) - 0.01, high - 0.03)], 0.0095, 6)
            )
    # The heel: plates round its pin; the head: cheeks round the sheave.
    for side in (-1.0, 1.0):
        heel = [
            (x0 + 0.02, 0.09),
            (x0 + 0.12, 0.03),
            (x0 + 0.6, 0.0),
            (x0 + 0.66, 0.05),
            (x0 + 0.66, high - 0.05),
            (x0 + 0.6, high),
            (x0 + 0.14, high - 0.06),
            (x0 + 0.02, high - 0.12),
            (x0, 0.17),
        ]
        white.append(
            move(prism(heel, 0.014, "-Y", 0.003, 1), (0.0, side * (wide / 2 - 0.007), 0.0))
        )
        for x, z in (
            (0.3, 0.05),
            (0.42, 0.05),
            (0.54, 0.05),
            (0.3, 0.3),
            (0.42, 0.32),
            (0.54, 0.32),
        ):
            white.append(
                rivet((x0 + x, side * (wide / 2 - 0.002), z), 0.004, "Y" if side > 0 else "-Y")
            )
        cheek = [
            (x1 - 0.62, 0.03),
            (x1 - 0.2, 0.03),
            (x1 - 0.06, 0.07),
            (x1, high * 0.44),
            (x1, high * 0.56),
            (x1 - 0.06, high - 0.07),
            (x1 - 0.2, high - 0.02),
            (x1 - 0.62, high - 0.02),
        ]
        white.append(move(prism(cheek, 0.012, "-Y", 0.003, 1), (0.0, side * 0.085, 0.0)))
        white.append(
            tube(
                [
                    (x1 - 0.55, side * 0.085, high * 0.5),
                    (x1 - 0.55, side * (half(x1 - 0.55) - 0.01), high * 0.5),
                ],
                0.011,
                8,
            )
        )
        boss = [
            (0.0, 0.0),
            (0.055, 0.0),
            (0.052, 0.012),
            (0.034, 0.016),
            (0.034, 0.028),
            (0.0, 0.03),
        ]
        iron.append(
            move(lathe(boss, 18, "Y" if side > 0 else "-Y"), (x1 - 0.17, side * 0.091, high * 0.5))
        )
    iron.append(
        move(
            cylinder(0.038, wide - 0.03, 18, "Y", 0.004),
            (x0 + 0.12, -wide / 2 + 0.015, high * 0.45),
        )
    )
    sheave = [
        (0.025, -0.045),
        (0.05, -0.045),
        (0.055, -0.02),
        (0.12, -0.018),
        (0.128, -0.036),
        (0.15, -0.038),
        (0.154, -0.032),
        (0.128, 0.0),
        (0.154, 0.032),
        (0.15, 0.038),
        (0.128, 0.036),
        (0.12, 0.018),
        (0.055, 0.02),
        (0.05, 0.045),
        (0.025, 0.045),
    ]
    iron.append(move(lathe(sheave, 36, "Y"), (x1 - 0.17, 0.0, high * 0.5)))
    iron.append(move(cylinder(0.025, 0.18, 14, "Y"), (x1 - 0.17, -0.09, high * 0.5)))
    # The runner over its sheave, along the jib from the house; the hook drawn up under its head.
    rope = 0.009
    over = [(x0 + 0.5, 0.0, high * 0.5 + 0.09), (x1 - 0.3, 0.0, high * 0.5 + 0.128)]
    over += [
        (x1 - 0.17 + 0.137 * math.cos(a), 0.0, high * 0.5 + 0.137 * math.sin(a))
        for a in (math.pi * 0.62 - math.pi * 0.62 * k / 8 for k in range(9))
    ]
    over += [(x1 - 0.033, 0.0, 0.15)]
    canvas = [tube(over, rope, 6)]
    x = x1 - 0.033
    iron.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.024, 0.004),
                    (0.031, 0.02),
                    (0.027, 0.045),
                    (0.015, 0.06),
                    (0.011, 0.075),
                    (0.0, 0.077),
                ],
                14,
            ),
            (x, 0.0, 0.078),
        )
    )
    hook = spline(
        [
            (x, 0.0, 0.085),
            (x - 0.004, 0.0, 0.062),
            (x + 0.016, 0.0, 0.04),
            (x + 0.012, 0.0, 0.014),
            (x - 0.013, 0.0, 0.012),
            (x - 0.026, 0.0, 0.034),
        ],
        4,
    )
    iron.append(tube(hook, 0.0075, 8))
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    mesh(owner, "Canvas", join(*canvas), 50.0)
    return owner


def flat_bar(start, end, wide, thick, out):
    """A flat bar between two points, its flat facing the way given."""
    start, end = Vector(start), Vector(end)
    run = end - start
    x = run.normalized()
    z = Vector(out)
    z = (z - x * z.dot(x)).normalized()
    y = z.cross(x)
    frame = Matrix(
        ((x.x, y.x, z.x, start.x), (x.y, y.y, z.y, start.y), (x.z, y.z, z.z, start.z), (0, 0, 0, 1))
    )
    return move(box((run.length + 0.02, wide, thick), (run.length / 2, 0.0, 0.0)), matrix=frame)


def crutch_post(at):
    owner = part("crutch_post", at)
    r, high = 0.1875, 1.0
    line = [
        (r, 0.0),
        (r, 0.016),
        (r - 0.005, 0.02),
        (0.124, 0.0235),
        (0.113, 0.03),
        (0.11, 0.045),
        (0.11, high),
        (0.0, high),
    ]
    white = [lathe(line, 36)]
    white += about(8, lambda: nut_on((r - 0.03, 0.0, 0.0185), 0.026, 0.007))
    white += about(
        4,
        lambda: move(
            prism(
                [(0.1, 0.02), (0.176, 0.02), (0.176, 0.026), (0.112, 0.1), (0.1, 0.1)],
                0.012,
                "-Y",
                0.002,
                1,
            ),
            (0.0, 0.0, 0.0),
        ),
        math.pi / 8,
    )
    mesh(owner, "White", join(*white), 40.0)
    return owner


def crutch_head(at):
    owner = part("crutch_head", at)
    high = 0.25
    white = [
        lathe(
            [
                (0.11, 0.0),
                (0.113, 0.006),
                (0.13, 0.02),
                (0.148, 0.03),
                (0.152, 0.036),
                (0.152, 0.05),
                (0.146, 0.056),
                (0.0, 0.056),
            ],
            36,
        )
    ]
    # The crutch: a cast fork, its horns flared and turned out, a timber chock the jib lies on.
    horn = [
        (-0.187, high),
        (-0.187, high - 0.012),
        (-0.166, high - 0.05),
        (-0.158, 0.12),
        (-0.13, 0.066),
        (-0.09, 0.05),
        (0.09, 0.05),
        (0.13, 0.066),
        (0.158, 0.12),
        (0.166, high - 0.05),
        (0.187, high - 0.012),
        (0.187, high),
    ]
    horn += [
        (0.16, high),
        (0.143, high - 0.045),
        (0.136, 0.13),
        (0.112, 0.088),
        (-0.112, 0.088),
        (-0.136, 0.13),
        (-0.143, high - 0.045),
        (-0.16, high),
    ]
    for x in (-0.12, 0.12):
        white.append(side_prism(horn, 0.045, x, 0.006))
    for side in (-1.0, 1.0):
        white.append(
            slab(-0.1, 0.1, *sorted((side * 0.14, side * 0.156)), 0.12, high - 0.05, 0.004)
        )
    white.append(slab(-0.12, 0.12, -0.12, 0.12, 0.055, 0.07, 0.004))
    white += about(
        4, lambda: move(hexagon(0.024, 0.012, "Z", 0.0, 0.002), (0.13, 0.0, 0.055)), math.pi / 4
    )
    wood = [slab(-0.16, 0.16, -0.108, 0.108, 0.07, 0.118, 0.006)]
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    return owner


def docking_wheel(at):
    owner = part("docking_wheel", at)
    deep = 0.625
    brass, wood, iron = [], [], []
    # The pedestal: a fluted column on a moulded foot, its head housing the gear, an indicator on it.
    brass.append(
        move(
            prism(rounded(-0.2, -0.17, 0.2, 0.21, 0.03, 4), 0.022, "Z", 0.004, 1), (0.0, 0.0, 0.011)
        )
    )
    for x in (-0.165, 0.165):
        for y in (-0.135, 0.175):
            iron.append(move(hexagon(0.024, 0.012, "Z", 0.022, 0.002), (x, y, 0.0)))
    column = [
        (0.15, 0.02),
        (0.152, 0.036),
        (0.146, 0.05),
        (0.118, 0.058),
        (0.112, 0.07),
        (0.116, 0.084),
        (0.1, 0.1),
        (0.086, 0.14),
        (0.08, 0.2),
        (0.077, 0.62),
        (0.084, 0.635),
        (0.094, 0.642),
        (0.094, 0.656),
        (0.084, 0.664),
        (0.09, 0.69),
        (0.118, 0.735),
        (0.125, 0.745),
        (0.125, 0.765),
        (0.0, 0.768),
    ]
    brass.append(move(lathe(column, 36), (0.0, 0.02, 0.0)))
    for k in range(14):
        angle = 2 * math.pi * k / 14
        flute = tube([(0.079, 0.0, 0.2), (0.0766, 0.0, 0.615)], 0.0052, 6)
        brass.append(
            move(
                flute, matrix=Matrix.Translation((0.0, 0.02, 0.0)) @ Matrix.Rotation(angle, 4, "Z")
            )
        )
    brass.append(slab(-0.125, 0.125, -0.165, 0.19, 0.765, 0.985, 0.028, 3))
    brass.append(slab(-0.137, 0.137, -0.178, 0.203, 0.762, 0.782, 0.006))
    cap = [
        (0.118, 0.98),
        (0.118, 0.996),
        (0.11, 1.004),
        (0.092, 1.008),
        (0.088, 1.02),
        (0.07, 1.036),
        (0.03, 1.046),
        (0.0, 1.048),
    ]
    brass.append(move(lathe(cap, 32), (0.0, 0.01, 0.0)))
    # The axle out of its front to the wheel's hub.
    axle, reach, hub = 0.86, 0.34, -deep / 2 + 0.06
    iron.append(move(cylinder(0.024, 0.1, 18, "-Y"), (0.0, -0.16, axle)))
    brass.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.055, 0.0),
                    (0.053, 0.008),
                    (0.036, 0.013),
                    (0.034, 0.024),
                    (0.024, 0.026),
                ],
                24,
                "-Y",
            ),
            (0.0, -0.164, axle),
        )
    )
    boss = [
        (0.0, -0.046),
        (0.02, -0.045),
        (0.028, -0.038),
        (0.034, -0.03),
        (0.068, -0.026),
        (0.073, -0.02),
        (0.073, 0.02),
        (0.068, 0.026),
        (0.03, 0.032),
        (0.026, 0.045),
    ]
    brass.append(move(lathe([(a, -b) for a, b in reversed(boss)], 28, "-Y"), (0.0, hub, axle)))
    # The wheel: a rim of teak felloes between brass bands, spokes turned out past it to their handles.
    rim = [
        (0.262, -0.014),
        (0.266, -0.021),
        (0.286, -0.024),
        (0.306, -0.021),
        (0.31, -0.014),
        (0.31, 0.014),
        (0.306, 0.021),
        (0.286, 0.024),
        (0.266, 0.021),
        (0.262, 0.014),
        (0.262, -0.014),
    ]
    wood.append(move(lathe(rim, 56, "-Y"), (0.0, hub, axle)))
    for side in (-1, 1):
        ring = [(0.276, 0.0), (0.277, 0.0025), (0.295, 0.0025), (0.296, 0.0)]
        inlay = move(lathe(ring, 56, "-Y" if side < 0 else "Y"), (0.0, side * 0.0228, 0.0))
        brass.append(move(inlay, (0.0, hub, axle)))
    for k in range(8):
        angle = 2.0 * math.pi * k / 8 + math.pi / 8
        out = Vector((math.cos(angle), 0.0, math.sin(angle)))
        turn = (
            Matrix.Translation((0.0, hub, axle))
            @ Vector((0.0, 0.0, 1.0)).rotation_difference(out).to_matrix().to_4x4()
        )
        spoke = [
            (0.012, 0.06),
            (0.0145, 0.075),
            (0.0105, 0.09),
            (0.0155, 0.13),
            (0.0165, 0.16),
            (0.0115, 0.195),
            (0.0145, 0.21),
            (0.0145, 0.268),
        ]
        wood.append(move(turned(spoke, 12, 2), matrix=turn))
        grip = [
            (0.0135, 0.306),
            (0.01, 0.312),
            (0.0145, 0.32),
            (0.015, 0.328),
            (0.0105, 0.336),
            (0.0, reach),
        ]
        wood.append(move(turned(grip, 12, 2), matrix=turn))
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Wood", join(*wood), 45.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    return owner


clear()
stage()
places = (
    (capstan_bed, (0.0, 0.0, 0.0)),
    (capstan_barrel, (0.0, 0.0, 0.125)),
    (gear_bedplate, (3.0, 0.0, 0.0)),
    (steam_cylinder, (2.5, 0.0, 0.25)),
    (windlass_case, (7.0, 0.0, 0.0)),
    (winch_frame, (11.0, 0.0, 0.0)),
    (wildcat, (14.0, 0.0, 0.0)),
    (electric_winch, (17.0, 0.0, 0.0)),
    (crane_pedestal, (0.0, 6.0, 0.0)),
    (crane_house, (0.0, 6.0, 1.0)),
    (crane_jib, (4.25, 5.25, 2.125)),
    (crutch_post, (7.8, 5.25, 0.0)),
    (crutch_head, (7.8, 5.25, 1.875)),
    (docking_wheel, (12.0, 6.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("gear")
