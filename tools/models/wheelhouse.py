"""The wheelhouse's gear against its forward wall (service.py's wheel_stand), each piece by itself for the
film (film.py), whose wheel turns: every maker gives its bmeshes by the finish they are drawn in."""

import math

from kit import (
    lathe,
    loft,
    moulded,
    move,
    nut_on,
    prism,
    ringed,
    rounded,
    slab,
    spline,
    swept,
)
from mathutils import Matrix, Vector

# Metres from the wall's foot to the middle of the wheel, as its shaft carries it.
HUB = Vector((0.0, -0.078, 1.0))


def half_turned(profile, flat=0.5, x=0.0, sides=18):
    """A turning set flat on a wall: half of it, pressed to a share of its depth, its back closed."""
    rows = []
    for radius, z in profile:
        r = max(radius, 0.0004)
        rows.append(
            [
                (x - r * math.cos(a), -flat * r * math.sin(a), z)
                for a in (math.pi * k / sides for k in range(sides + 1))
            ]
        )
    return loft(rows)


def telemotor():
    brass, iron = [], []
    # The telemotor's column under the wheel, set flat on the wall, its foot bolted down.
    column = [
        (0.155, 0.0),
        (0.155, 0.018),
        (0.15, 0.026),
        (0.136, 0.03),
        (0.13, 0.044),
        (0.124, 0.056),
        (0.108, 0.075),
        (0.1, 0.11),
        (0.096, 0.3),
        (0.094, 0.6),
        (0.097, 0.74),
        (0.107, 0.758),
        (0.111, 0.772),
        (0.105, 0.786),
        (0.108, 0.81),
        (0.121, 0.832),
        (0.127, 0.85),
        (0.127, 1.07),
        (0.12, 1.088),
        (0.096, 1.112),
        (0.05, 1.124),
        (0.0, 1.127),
    ]
    brass.append(half_turned(column, 0.4, 0.0, 26))
    for k in range(5):
        a = math.pi * (k + 0.5) / 5
        iron.append(nut_on((0.143 * math.cos(a), -0.4 * 0.141 * math.sin(a), 0.026), 0.014, 0.004))
    # The wheel's shaft out of its head.
    brass.append(move(lathe([(0.026, 0.0), (0.026, 0.03)], 20, "-Y"), (0.0, -0.045, 1.0)))
    return {"Brass": brass, "Iron": iron}


def wheel(hub):
    """Its handles 0.39 to 0.47 out, the first of eight straight up; it turns about Y."""
    wood, brass = [], []
    # The wheel on its shaft: a rim of felloes between brass bands, turned spokes to their handles.
    reach = 0.36
    boss = [
        (0.0, -0.017),
        (0.05, -0.017),
        (0.054, -0.012),
        (0.054, 0.01),
        (0.049, 0.0145),
        (0.034, 0.0165),
        (0.028, 0.021),
        (0.019, 0.023),
        (0.012, 0.0265),
        (0.0, 0.027),
    ]
    brass.append(move(lathe(boss, 32, "-Y"), hub))
    rim = [
        (reach - 0.026, -0.011),
        (reach - 0.02, -0.0165),
        (reach + 0.014, -0.0165),
        (reach + 0.021, -0.01),
        (reach + 0.021, 0.01),
        (reach + 0.014, 0.0165),
        (reach - 0.02, 0.0165),
        (reach - 0.026, 0.011),
        (reach - 0.026, -0.011),
    ]
    wood.append(move(lathe(rim, 64, "-Y"), hub))
    for off in (-1.0, 1.0):
        ring = [
            (reach - 0.013, off * 0.0162),
            (reach - 0.0115, off * 0.0186),
            (reach + 0.0065, off * 0.0186),
            (reach + 0.008, off * 0.0162),
            (reach - 0.013, off * 0.0162),
        ]
        brass.append(move(lathe(ring, 64, "-Y"), hub))
    spoke = [
        (0.0, 0.045),
        (0.0115, 0.045),
        (0.0125, 0.07),
        (0.0095, 0.082),
        (0.0145, 0.092),
        (0.0145, 0.1),
        (0.0095, 0.11),
        (0.0105, 0.15),
        (0.0145, 0.205),
        (0.0135, 0.24),
        (0.0095, 0.268),
        (0.0145, 0.278),
        (0.0145, 0.286),
        (0.01, 0.296),
        (0.0115, 0.336),
        (0.0, 0.336),
    ]
    handle = [
        (0.0, 0.378),
        (0.0125, 0.378),
        (0.0125, 0.384),
        (0.0085, 0.39),
        (0.0095, 0.402),
        (0.0145, 0.427),
        (0.0155, 0.442),
        (0.0125, 0.46),
        (0.0085, 0.468),
        (0.0105, 0.474),
        (0.007, 0.479),
        (0.0, 0.48),
    ]
    for k in range(8):
        way = Matrix.Translation(hub) @ Matrix.Rotation(2 * math.pi * k / 8, 4, "Y")
        wood.append(move(lathe(spoke, 12), matrix=way))
        wood.append(move(lathe(handle, 12), matrix=way))
        brass.append(
            move(
                lathe([(0.0068, 0.0165), (0.0058, 0.0195), (0.0, 0.021)], 10, "-Y"),
                matrix=way @ Matrix.Translation((0.0, 0.0, reach - 0.002)),
            )
        )
    return {"Wood": wood, "Brass": brass}


def binnacle(x):
    wood, brass, iron, white = [], [], [], []
    # The binnacle: a panelled teak stand, its brass hood with a lamp either side, its two spheres.
    stand = [
        (0.132, 0.0),
        (0.132, 0.034),
        (0.126, 0.044),
        (0.115, 0.052),
        (0.108, 0.068),
        (0.103, 0.08),
        (0.098, 0.4),
        (0.096, 0.78),
        (0.101, 0.8),
        (0.112, 0.815),
        (0.128, 0.83),
        (0.136, 0.846),
        (0.136, 0.872),
        (0.0, 0.874),
    ]
    wood.append(half_turned(stand, 0.66, x, 8))
    ring = [
        (0.14, 0.872),
        (0.146, 0.88),
        (0.146, 0.905),
        (0.139, 0.912),
        (0.139, 0.925),
        (0.147, 0.93),
        (0.147, 0.943),
        (0.14, 0.95),
        (0.137, 1.03),
        (0.128, 1.09),
        (0.111, 1.14),
        (0.085, 1.178),
        (0.052, 1.2),
        (0.034, 1.206),
        (0.03, 1.214),
        (0.03, 1.226),
        (0.019, 1.234),
        (0.012, 1.241),
        (0.014, 1.249),
        (0.0, 1.256),
    ]
    brass.append(half_turned(ring, 0.66, x, 24))
    white.append(
        move(prism(rounded(-0.05, -0.034, 0.05, 0.034, 0.012, 4), 0.004, "-Y"), (x, -0.0935, 1.005))
    )
    brass.append(
        moulded(
            x - 0.058,
            x + 0.058,
            0.963,
            1.047,
            ringed(
                [(0.0, 0.0), (0.0, 0.007), (0.003, 0.0095)],
                [(0.0075, 0.0095), (0.0105, 0.006), (0.0105, 0.0)],
            ),
            -0.0905,
            radius=0.018,
        )
    )
    for side in (-1.0, 1.0):
        ball = Vector((x + side * 0.2, -0.05, 1.0))
        profile = (
            [(0.0, -0.05)]
            + [
                (0.05 * math.cos(math.radians(d)), 0.05 * math.sin(math.radians(d)))
                for d in range(-75, 76, 15)
            ]
            + [(0.0, 0.05)]
        )
        iron.append(move(lathe(profile, 24), ball))
        foot = [
            (x + side * 0.134, -0.045, 0.925),
            (x + side * 0.17, -0.05, 0.927),
            (x + side * 0.2, -0.05, 0.952),
        ]
        brass.append(swept(spline(foot, 3), [0.011] * 7, 10, 0.6))
        brass.append(
            move(
                lathe([(0.021, 0.0), (0.021, 0.005), (0.014, 0.0095), (0.0, 0.0095)], 16),
                (x + side * 0.2, -0.05, 0.9455),
            )
        )
        brass.append(
            move(
                lathe([(0.0088, 0.0), (0.0088, 0.004), (0.004, 0.0075), (0.0, 0.0085)], 12),
                (x + side * 0.2, -0.05, 1.0495),
            )
        )
    return {"Wood": wood, "Brass": brass, "Iron": iron, "White": white}


def wall_telegraph(x):
    wood, brass, iron, white = [], [], [], []
    # The engine-order telegraph: its pedestal, a dial of sectors, its lever at full ahead.
    pedestal = [
        (0.13, 0.0),
        (0.13, 0.02),
        (0.124, 0.028),
        (0.108, 0.032),
        (0.1, 0.046),
        (0.08, 0.075),
        (0.064, 0.12),
        (0.056, 0.3),
        (0.055, 0.7),
        (0.062, 0.82),
        (0.078, 0.86),
        (0.082, 0.876),
        (0.075, 0.888),
        (0.066, 0.9),
        (0.066, 0.94),
        (0.084, 0.985),
        (0.0, 1.0),
    ]
    brass.append(half_turned(pedestal, 0.72, x, 24))
    face = [
        (0.0, 0.0),
        (0.165, 0.0),
        (0.17, 0.006),
        (0.17, 0.046),
        (0.1675, 0.054),
        (0.161, 0.059),
        (0.151, 0.06),
        (0.146, 0.0565),
        (0.144, 0.052),
        (0.0, 0.052),
    ]
    brass.append(move(lathe(face, 48, "-Y"), (x, 0.0, 1.14)))
    white.append(move(lathe([(0.1445, 0.0525), (0.0, 0.054)], 48, "-Y"), (x, 0.0, 1.14)))
    for k in range(9):
        # The dial's sectors, ahead one side and astern the other, a word to each.
        a = math.radians(-120.0 + 30.0 * k)
        way = Matrix.Translation((x, 0.0, 1.14)) @ Matrix.Rotation(a, 4, "Y")
        iron.append(move(slab(-0.0013, 0.0013, -0.0552, -0.0528, 0.052, 0.143, 0.0), matrix=way))
        if k < 8:
            way = Matrix.Translation((x, 0.0, 1.14)) @ Matrix.Rotation(
                a + math.radians(15.0), 4, "Y"
            )
            for up, half in (
                (0.114, 0.021 if k % 3 else 0.015),
                (0.099, 0.015 if k % 2 else 0.018),
            ):
                iron.append(
                    move(slab(-half, half, -0.0552, -0.053, up, up + 0.0075, 0.0), matrix=way)
                )
    for r in (0.052, 0.09):
        iron.append(
            move(
                lathe(
                    [
                        (r - 0.0012, 0.0536),
                        (r - 0.0006, 0.0552),
                        (r + 0.0006, 0.0552),
                        (r + 0.0012, 0.0532),
                    ],
                    40,
                    "-Y",
                ),
                (x, 0.0, 1.14),
            )
        )
    lever = math.radians(34.0)
    way = Matrix.Translation((x, -0.076, 1.14)) @ Matrix.Rotation(lever, 4, "Y")
    arm = [
        (-0.016, -0.05),
        (0.016, -0.05),
        (0.0125, 0.0),
        (0.009, 0.12),
        (0.0072, 0.215),
        (-0.0072, 0.215),
        (-0.009, 0.12),
        (-0.0125, 0.0),
    ]
    brass.append(move(prism(arm, 0.007, "-Y", 0.0018, 1), matrix=way))
    brass.append(
        move(
            lathe(
                [(0.03, -0.022), (0.03, 0.007), (0.025, 0.012), (0.012, 0.0145), (0.0, 0.015)],
                24,
                "-Y",
            ),
            (x, -0.076, 1.14),
        )
    )
    grip = [
        (0.0, 0.196),
        (0.009, 0.196),
        (0.0105, 0.204),
        (0.0155, 0.226),
        (0.017, 0.246),
        (0.0145, 0.264),
        (0.009, 0.274),
        (0.0, 0.277),
    ]
    wood.append(move(lathe(grip, 16), matrix=way))
    # What it leads to: its chain's trunk up the wall, and the bell over it.
    brass.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.046, 0.0),
                    (0.045, 0.01),
                    (0.036, 0.026),
                    (0.018, 0.036),
                    (0.0, 0.039),
                ],
                24,
                "-Y",
            ),
            (x - 0.115, 0.0, 1.36),
        )
    )
    brass.append(
        move(
            lathe([(0.0065, 0.038), (0.0065, 0.043), (0.0, 0.046)], 10, "-Y"),
            (x - 0.115, 0.0, 1.36),
        )
    )
    for z in (1.305, 1.42, 1.475):
        brass.append(slab(x - 0.028, x + 0.028, -0.012, 0.0, z - 0.006, z + 0.005, 0.002))
    brass.append(slab(x - 0.017, x + 0.017, -0.02, 0.0, 1.29, 1.48, 0.004))
    return {"Wood": wood, "Brass": brass, "Iron": iron, "White": white}
