"""The fittings of her baths, her galley, her offices and her wheelhouse, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/service/service.blend, which tools/export_assets.py
exports as assets/models/service.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/service.py

Each part stands flat on a wall, hangs from a deckhead or lies on a floor where `service_fittings` puts
it. A part on a wall has the wall's face as Y = 0 and stands out of it toward -Y, no more than FLAT where a
body can reach it; one hung from a deckhead has the deckhead as Z = 0 and hangs toward -Z.

  pool_side       a metre of a pool's side over the floor, tiled white with a blue course (1 deep)
  pool_rim        a metre square of its rim, laid on its side; drawn out
  pool_water      a metre square of its water, its basin under it; drawn out
  pool_ladder     a brass ladder over the rim, two rungs under the water (0.52 wide, 0.22 over the rim)
  tile_skirting   a metre of a blue skirting of tile, flat (0.15 high)
  tile_course     a metre of a blue course of tile, flat, from its pivot up 0.08
  moorish_dado    a metre of the Turkish bath's dado: stars and crosses of green let into a field of blue
                  tile in a green border, a metre high
  niche           an arched niche of the Turkish bath, its back in shadow behind a pierced screen under a
                  pointed, cusped head in a bronze frame (0.58 wide, 1.06 to 1.9 high, 0.05 out)
  frieze          a metre of its green frieze under the deckhead, a run of arches over a bronze line,
                  from its pivot up 0.32 (0.05 out); drawn out to the deckhead
  bath_lantern    a Moorish brass lantern round a lamp's globe: a fluted canopy, ribs, a pierced band at
                  the globe and a drop under it (0.4 across, 0.62 deep)
  court_line      a metre of a squash court's red line, 0.05 broad, its pivot at its top at its start,
                  running along +X (0.005 out); drawn out and leant to its run
  gallery_fascia  a metre of the gallery's mahogany front, its pivot at its top's middle, 0.35 deep,
                  facing -Y
  pan_rack        a 1.5 m bay of a galley's rack over a head's height: a bar 0.28 out on brackets, its
                  pivot on the wall at the bar's height, copper pans, a stockpot, a colander and a ladle
                  hung from it (0.33 under the bar)
  dresser         a pine plate rack: plates on edge on three shelves behind rails under a cornice, its
                  pivot on the floor (1.44 wide, 0.95 to 1.8 high, 0.12 out)
  wall_bars       a bay of a gymnasium's wall bars (0.6 wide, 2.28 high, 0.08 out)
  plaque          an engraved brass plaque on a teak board, its middle at the pivot (0.4 by 0.28, 0.024
                  out)
  pigeonholes     a bay of an office's pigeonholes, four by four, letters and parcels in some (0.98 wide,
                  0.94 to 1.76 high, 0.1 out)
  mail_sack       a mail sack on its hook over a head's height, from its pivot up (0.26 across, 0.02 to
                  0.46 high, 0.25 out)
  wheel_stand     the wheelhouse's wheel on its telemotor between the binnacle and the engine-order
                  telegraph, flat on the forward wall (1.46 wide, 1.48 high, 0.105 out)
  chart_case      a chart in a frame over a shallow case of two drawers (1.04 wide, 0.46 to 1.75 high,
                  0.118 out)
  voice_pipe      a brass voice pipe from its bell mouth at the pivot up a metre (0.09 across); drawn out
                  to the deckhead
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
    cylinder,
    faced,
    fielded,
    join,
    lathe,
    leaf,
    loft,
    mesh,
    moulded,
    move,
    nut_on,
    part,
    prism,
    ringed,
    rounded,
    save,
    side_prism,
    slab,
    spline,
    stage,
    swept,
    triangles,
    tube,
)

FLAT = 0.11


def drawn(outline, x0, x1, ease=0.0):
    """A moulding: a profile of (y, z) points drawn out along X."""
    return side_prism(outline, x1 - x0, (x0 + x1) / 2, ease)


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


def pool_side(at):
    owner = part("pool_side", at)
    white = [
        slab(-0.5, 0.5, 0.0, 0.02, -1.0, -0.14, 0.0),
        slab(-0.5, 0.5, 0.0, 0.02, -0.08, 0.0, 0.0),
    ]
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Faience", slab(-0.5, 0.5, -0.001, 0.02, -0.14, -0.08, 0.0), 35.0)
    return owner


def pool_rim(at):
    owner = part("pool_rim", at)
    mesh(owner, "White", slab(-0.5, 0.5, -0.5, 0.5, -0.035, 0.0, 0.0), 35.0)
    return owner


def pool_water(at):
    owner = part("pool_water", at)
    basin = slab(-0.5, 0.5, -0.5, 0.5, -1.0, -0.006, 0.0)
    # Only its inside is seen: the walls and the floor facing in, its lid open under the water.
    top = [face for face in basin.faces if face.normal.z > 0.5]
    bmesh.ops.delete(basin, geom=top, context="FACES")
    mesh(owner, "Glass", slab(-0.5, 0.5, -0.5, 0.5, -0.006, 0.0, 0.0), 35.0)
    mesh(
        owner,
        "Faience",
        faced(basin, lambda face: -(face.calc_center_median() + Vector((0.0, 0.0, 0.5)))),
        35.0,
    )
    mesh(owner, "Dark", slab(-0.45, 0.45, -0.03, 0.03, -0.995, -0.99, 0.0), 35.0)
    return owner


def pool_ladder(at):
    owner = part("pool_ladder", at)
    brass = []
    for x in (-0.2425, 0.2425):
        points = [Vector((x, -0.06, z)) for z in (-0.7, -0.5, -0.25, 0.04)]
        for degrees in range(15, 181, 15):
            a = math.radians(degrees)
            points.append(
                Vector((x, -0.06 + 0.11 * (1.0 - math.cos(a)), 0.04 + 0.1595 * math.sin(a)))
            )
        points.append(Vector((x, 0.16, 0.0)))
        brass.append(tube(points, 0.0165, 14))
        brass.append(
            move(
                lathe(
                    [
                        (0.0, 0.0),
                        (0.035, 0.0),
                        (0.035, 0.005),
                        (0.031, 0.0085),
                        (0.0225, 0.01),
                        (0.0205, 0.018),
                        (0.0165, 0.021),
                    ],
                    24,
                ),
                (x, 0.16, 0.0),
            )
        )
        brass.append(
            move(
                lathe(
                    [(0.0165, 0.0), (0.0185, 0.004), (0.017, 0.012), (0.008, 0.018), (0.0, 0.019)],
                    16,
                    "-Z",
                ),
                (x, -0.06, -0.681),
            )
        )
        for k in range(4):
            a = math.pi / 4 + math.pi / 2 * k
            brass.append(
                move(
                    lathe([(0.0042, 0.0), (0.0034, 0.0024), (0.0, 0.003)], 8),
                    (x + 0.0275 * math.cos(a), 0.16 + 0.0275 * math.sin(a), 0.0068),
                )
            )
    for z in (-0.25, -0.5):
        # A tread ribbed against a wet foot, its ends socketed on the rails.
        brass.append(slab(-0.23, 0.23, -0.108, -0.03, z - 0.02, z - 0.004, 0.004))
        for k in range(6):
            y = -0.099 + k * 0.0122
            brass.append(slab(-0.2, 0.2, y - 0.0026, y + 0.0026, z - 0.006, z, 0.0014))
        for x in (-0.2425, 0.2425):
            brass.append(
                move(
                    lathe([(0.0165, -0.024), (0.0215, -0.021), (0.0215, 0.0), (0.0165, 0.003)], 16),
                    (x, -0.06, z),
                )
            )
    mesh(owner, "Brass", join(*brass), 42.0)
    return owner


def tile_skirting(at):
    owner = part("tile_skirting", at)
    section = [
        (0.0, 0.0),
        (-0.006, 0.0),
        (-0.006, 0.137),
        (-0.0052, 0.143),
        (-0.003, 0.148),
        (0.0, 0.15),
    ]
    mesh(owner, "Faience", drawn(section, -0.5, 0.5), 35.0)
    return owner


def tile_course(at):
    owner = part("tile_course", at)
    section = [
        (0.0, 0.0),
        (-0.0035, 0.0),
        (-0.006, 0.0025),
        (-0.006, 0.0115),
        (-0.0035, 0.0135),
        (-0.0035, 0.0665),
        (-0.006, 0.0685),
        (-0.006, 0.0775),
        (-0.0035, 0.08),
        (0.0, 0.08),
    ]
    mesh(owner, "Faience", drawn(section, -0.5, 0.5), 35.0)
    return owner


def star(points, inner, outer, turn_=0.0):
    """A star's outline of so many points about its middle, as (x, z)."""
    line = []
    for k in range(points * 2):
        a, r = turn_ + math.pi * k / points, outer if k % 2 == 0 else inner
        line.append((r * math.cos(a), r * math.sin(a)))
    return line


def moorish_dado(at):
    owner = part("moorish_dado", at)
    green = [
        slab(-0.5, 0.5, -0.006, 0.0, 0.0, 0.06, 0.0),
        slab(-0.5, 0.5, -0.006, 0.0, 0.94, 0.972, 0.0),
    ]
    green += [slab(x, x + 0.06, -0.006, 0.0, 0.06, 0.94, 0.0) for x in (-0.5, 0.44)]
    green.append(
        drawn(
            [
                (0.0, 0.966),
                (-0.006, 0.966),
                (-0.0085, 0.973),
                (-0.0135, 0.979),
                (-0.016, 0.986),
                (-0.016, 0.995),
                (-0.013, 1.0),
                (0.0, 1.0),
            ],
            -0.5,
            0.5,
        )
    )
    blue = [slab(-0.44, 0.44, -0.007, 0.0, 0.06, 0.94, 0.0)]
    # Eight-pointed stars let into the field, a cross of darker blue left between, a flower in each star.
    pitch = 0.88 / 3
    for column in range(3):
        for row in range(3):
            x, z = -0.44 + pitch * (column + 0.5), 0.06 + pitch * (row + 0.5)
            line = star(8, 0.098, 0.128)
            green.append(move(prism(line, 0.004, "-Y"), (x, -0.009, z)))
            blue.append(
                move(prism(star(8, 0.068, 0.094, math.pi / 8), 0.002, "-Y"), (x, -0.012, z))
            )
            green.append(move(prism(star(8, 0.022, 0.052), 0.002, "-Y"), (x, -0.014, z)))
    for column in range(4):
        for row in range(4):
            x, z = -0.44 + pitch * column, 0.06 + pitch * row
            if column in (0, 3) or row in (0, 3):
                continue
            green.append(move(prism(star(4, 0.018, 0.058), 0.003, "-Y"), (x, -0.0085, z)))
    mesh(owner, "Celadon", join(*green), 35.0)
    mesh(owner, "Faience", join(*blue), 35.0)
    return owner


def arch_line(half, foot, spring, crown, steps=10):
    """A pointed arch's line up one side, over its crown and down the other, as (x, z)."""
    right = []
    for k in range(steps + 1):
        a = math.radians(90.0 * k / steps)
        right.append((half * math.cos(a) ** 0.92, spring + (crown - spring) * math.sin(a) ** 1.12))
    right[-1] = (0.0, crown)
    return [(half, foot), *right, *[(-x, z) for x, z in reversed(right[:-1])], (-half, foot)]


def niche(at):
    owner = part("niche", at)
    foot, spring, crown = 1.1, 1.62, 1.868
    inner = arch_line(0.25, foot, spring, crown)
    back = move(prism(inner, 0.004, "-Y"), (0.0, -0.004, 0.0))
    brass = []
    # The frame, a moulding carried round the arch, square to it at each step.
    profile = [
        (0.0, 0.0),
        (-0.004, 0.022),
        (0.002, 0.03),
        (0.01, 0.034),
        (0.014, 0.043),
        (0.021, 0.046),
        (0.028, 0.042),
        (0.031, 0.03),
        (0.036, 0.024),
        (0.036, 0.0),
    ]
    rows = []
    for index, (x, z) in enumerate(inner):
        before, after = (
            Vector(inner[max(index - 1, 0)]),
            Vector(inner[min(index + 1, len(inner) - 1)]),
        )
        ahead = (after - before).normalized()
        out = Vector((ahead.y, -ahead.x))
        if abs(x) < 1e-6:
            out = Vector((0.0, 1.0))
        if index in (0, len(inner) - 1):
            out = Vector((math.copysign(1.0, x), 0.0))
        rows.append([(x + out.x * a, -b, z + out.y * a) for a, b in profile])
    brass.append(loft(rows))
    sill = [
        (0.0, 1.06),
        (-0.03, 1.06),
        (-0.04, 1.068),
        (-0.043, 1.08),
        (-0.05, 1.084),
        (-0.05, 1.097),
        (-0.046, 1.101),
        (0.0, 1.101),
    ]
    brass.append(drawn(sill, -0.29, 0.29, 0.002))
    for side in (-1.0, 1.0):
        # A slender column in each jamb, its capital at the springing.
        column = [
            (0.017, 0.0),
            (0.017, 0.008),
            (0.0125, 0.014),
            (0.0145, 0.02),
            (0.0095, 0.028),
            (0.0088, 0.24),
            (0.0088, 0.44),
            (0.0125, 0.45),
            (0.0095, 0.458),
            (0.0135, 0.476),
            (0.018, 0.492),
            (0.0185, 0.502),
            (0.0, 0.504),
        ]
        brass.append(move(lathe(column, 14), (side * 0.231, -0.02, foot)))
        # The head's cusps: lobes strung under the arch.
        cusps = []
        for k in range(25):
            share = k / 24
            a = math.radians(90.0 * share)
            r = 0.935 - 0.13 * abs(math.sin(math.pi * 3.5 * share + math.pi / 2)) ** 0.6
            cusps.append(
                (
                    side * 0.235 * r * math.cos(a) ** 0.92,
                    -0.017,
                    spring - 0.012 + (crown - spring) * r * math.sin(a) ** 1.12,
                )
            )
        brass.append(tube(cusps, 0.0062, 6))

    # The pierced screen, lozenges of slender bar with a boss where they cross.
    def inside(x, z):
        if z < spring:
            return abs(x) < 0.215 and z > foot
        share = (abs(x) / 0.215) ** 2 + ((z - spring) / (crown - spring - 0.045)) ** 2
        return share < 0.82

    pitch = 0.062
    for column in range(-5, 6):
        for row in range(14):
            x, z = column * pitch, foot + row * pitch
            if (column + row) % 2 or not (inside(x, z) or row == 0) or abs(x) > 0.215:
                continue
            for hand in (-1.0, 1.0):
                tip = (x + hand * pitch, z + pitch)
                if inside(*tip):
                    brass.append(tube([(x, -0.012, z), (tip[0], -0.012, tip[1])], 0.0036, 5))
            brass.append(
                move(
                    lathe([(0.0085, 0.0), (0.0072, 0.004), (0.0, 0.0065)], 8, "-Y"), (x, -0.012, z)
                )
            )
    brass.append(
        move(
            lathe([(0.013, 0.0), (0.017, 0.008), (0.006, 0.016), (0.009, 0.022), (0.0, 0.034)], 12),
            (0.0, -0.022, 1.87),
        )
    )
    mesh(owner, "Dark", back, 35.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def frieze(at):
    owner = part("frieze", at)
    green, brass = [slab(-0.5, 0.5, -0.036, 0.0, 0.0, 0.317, 0.0)], []
    # A run of pointed arches in relief, a star in each, a leaf hung between.
    for k in range(5):
        x = -0.4 + k * 0.2
        head = arch_line(0.088, 0.075, 0.17, 0.268, 6)
        inner = arch_line(0.07, 0.075, 0.165, 0.246, 6)
        rows = []
        for (ax, az), (bx, bz) in zip(head, inner):
            rows.append(
                [
                    (x + ax, -0.034, az),
                    (x + ax, -0.046, az),
                    (x + (ax * 2 + bx) / 3, -0.05, (az * 2 + bz) / 3),
                    (x + bx, -0.046, bz),
                    (x + bx, -0.034, bz),
                ]
            )
        green.append(loft(rows))
        green.append(
            move(
                prism(star(8, 0.02, 0.036, math.pi / 8), 0.008, "-Y", 0.0015, 1), (x, -0.04, 0.155)
            )
        )
        brass.append(
            move(
                lathe([(0.0085, 0.0), (0.007, 0.0035), (0.0, 0.0055)], 8, "-Y"), (x, -0.044, 0.155)
            )
        )
    for k in range(6):
        x = max(-0.489, min(0.489, -0.5 + k * 0.2))
        if 0 < k < 5:
            green.append(
                leaf(
                    [(x, -0.035, 0.29), (x, -0.044, 0.245), (x, -0.037, 0.19)],
                    [0.004, 0.017, 0.002],
                    (0.0, -1.0, 0.0),
                    0.006,
                )
            )
    green.append(
        drawn(
            [
                (0.0, 0.29),
                (-0.036, 0.29),
                (-0.042, 0.297),
                (-0.05, 0.302),
                (-0.052, 0.31),
                (-0.052, 0.32),
                (0.0, 0.32),
            ],
            -0.5,
            0.5,
        )
    )
    brass.append(
        drawn(
            [
                (-0.034, 0.036),
                (-0.044, 0.036),
                (-0.0525, 0.041),
                (-0.055, 0.05),
                (-0.0525, 0.059),
                (-0.044, 0.064),
                (-0.034, 0.064),
            ],
            -0.5,
            0.5,
        )
    )
    brass.append(
        drawn(
            [
                (0.0, -0.006),
                (-0.05, -0.006),
                (-0.055, -0.003),
                (-0.05, 0.004),
                (-0.036, 0.007),
                (0.0, 0.007),
            ],
            -0.5,
            0.5,
        )
    )
    mesh(owner, "Celadon", join(*green), 35.0)
    mesh(owner, "Brass", join(*brass), 38.0)
    return owner


def bath_lantern(at):
    owner = part("bath_lantern", at)
    brass = []
    # Its canopy, fluted like a melon, hung from a rose.
    rows, sides = [], 48
    for r, z, flute in (
        (0.03, 0.0, 0.0),
        (0.072, -0.0005, 0.0),
        (0.074, -0.008, 0.0),
        (0.05, -0.013, 0.0),
        (0.042, -0.02, 0.0),
        (0.07, -0.026, 0.05),
        (0.112, -0.038, 0.07),
        (0.152, -0.056, 0.07),
        (0.182, -0.075, 0.05),
        (0.197, -0.088, 0.02),
        (0.2, -0.094, 0.0),
        (0.19, -0.094, 0.0),
        (0.15, -0.066, 0.0),
        (0.03, -0.034, 0.0),
    ):
        rows.append(
            [
                (
                    r * (1.0 - flute * abs(math.cos(6 * a))) * math.cos(a),
                    r * (1.0 - flute * abs(math.cos(6 * a))) * math.sin(a),
                    z,
                )
                for a in (2 * math.pi * k / sides for k in range(sides))
            ]
        )
    brass.append(loft(rows))
    for z in (-0.094, -0.27):
        band = [
            (0.194, -0.007),
            (0.202, -0.007),
            (0.2065, -0.0035),
            (0.2065, 0.0035),
            (0.202, 0.007),
            (0.194, 0.007),
            (0.194, -0.007),
        ]
        brass.append(move(lathe(band, 48), (0.0, 0.0, z)))
    for k in range(4):
        # A rib, its foot scrolled out under the band and in to the drop.
        a = math.pi / 4 + k * math.pi / 2
        c, s = math.cos(a), math.sin(a)
        brass.append(
            tube([(0.201 * c, 0.201 * s, -0.094), (0.201 * c, 0.201 * s, -0.27)], 0.0066, 8)
        )
        line = spline(
            [
                (0.2 * c, 0.2 * s, -0.27),
                (0.196 * c, 0.196 * s, -0.31),
                (0.155 * c, 0.155 * s, -0.352),
                (0.1 * c, 0.1 * s, -0.392),
                (0.062 * c, 0.062 * s, -0.43),
            ],
            4,
        )
        brass.append(swept(line, [0.0066 - 0.0022 * j / len(line) for j in range(len(line))], 8))
    # The pierced band: stars between the ribs, each held by its points in a lattice.
    count = 16
    for k in range(count):
        a, half = 2 * math.pi * (k + 0.5) / count, math.pi / count
        points = [
            (a + half * math.cos(t) * r, -0.182 + 0.074 * math.sin(t) * r)
            for r, t in ((0.92 if j % 2 == 0 else 0.42, math.pi * j / 4) for j in range(8))
        ]
        ring = [(0.2005 * math.cos(b), 0.2005 * math.sin(b), z) for b, z in points]
        brass.append(tube(ring, 0.0028, 5, closed=True))
        for b, z in ((a, -0.114), (a, -0.25)):
            end = -0.1 if z > -0.18 else -0.264
            brass.append(
                tube(
                    [
                        (0.2005 * math.cos(b), 0.2005 * math.sin(b), z),
                        (0.2005 * math.cos(b), 0.2005 * math.sin(b), end),
                    ],
                    0.0026,
                    5,
                )
            )
        edge = a + half
        brass.append(
            tube(
                [
                    (0.2005 * math.cos(edge), 0.2005 * math.sin(edge), -0.1),
                    (0.2005 * math.cos(edge), 0.2005 * math.sin(edge), -0.264),
                ],
                0.0026,
                5,
            )
        )
    drop = [
        (0.112, -0.31),
        (0.118, -0.306),
        (0.1235, -0.311),
        (0.12, -0.3175),
        (0.108, -0.33),
        (0.084, -0.362),
        (0.062, -0.4),
        (0.05, -0.432),
        (0.056, -0.438),
        (0.056, -0.445),
        (0.042, -0.452),
        (0.03, -0.468),
        (0.024, -0.49),
        (0.034, -0.503),
        (0.036, -0.516),
        (0.026, -0.532),
        (0.012, -0.545),
        (0.0095, -0.558),
        (0.0155, -0.568),
        (0.0155, -0.58),
        (0.0085, -0.592),
        (0.006, -0.606),
        (0.0, -0.62),
    ]
    brass.append(lathe([(0.0, -0.31), *drop], 32))
    bowl = [(0.0, -0.302), (0.1115, -0.302), (0.113, -0.3095), (0.0, -0.3095)]
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Opal", lathe(bowl, 32), 40.0)
    return owner


def court_line(at):
    owner = part("court_line", at)
    mesh(owner, "Signal", slab(0.0, 1.0, -0.005, 0.0, -0.05, 0.0, 0.0), 35.0)
    return owner


def gallery_fascia(at):
    owner = part("gallery_fascia", at)
    section = [
        (0.0, -0.35),
        (-0.038, -0.35),
        (-0.044, -0.345),
        (-0.045, -0.336),
        (-0.04, -0.328),
        (-0.036, -0.322),
        (-0.036, -0.312),
        (-0.03, -0.306),
    ]
    section += [
        (-0.03, -0.044),
        (-0.036, -0.038),
        (-0.037, -0.03),
        (-0.043, -0.022),
        (-0.045, -0.014),
        (-0.045, -0.005),
        (-0.041, 0.0),
        (0.0, 0.0),
    ]
    wood = [drawn(section, -0.5, 0.5)]
    rim = ringed(
        [(0.0, 0.0), (0.0, 0.006), (0.004, 0.01), (0.009, 0.0105)],
        [(0.013, 0.008), (0.018, 0.003), (0.018, 0.0)],
    )
    wood.append(moulded(-0.45, 0.45, -0.292, -0.058, rim, -0.03))
    wood.append(fielded(-0.426, 0.426, -0.268, -0.082, -0.03))
    mesh(owner, "Wood", join(*wood), 38.0)
    return owner


def hook_at(x, y=-0.28, z=-0.03, drop=0.045):
    """A butcher's hook over the bar, its foot carrying what hangs under it."""
    line = spline(
        [
            (x, y + 0.012, z + 0.02),
            (x, y + 0.008, z + 0.036),
            (x, y - 0.008, z + 0.036),
            (x, y - 0.0185, z + 0.02),
            (x, y - 0.0185, z - 0.006),
            (x, y - 0.004, z - drop * 0.6),
            (x, y - 0.004, z - drop),
            (x, y + 0.008, z - drop - 0.007),
            (x, y + 0.016, z - drop + 0.004),
        ],
        3,
    )
    return tube(line, 0.0032, 6)


def saucepan(x, reach, tall, long, z):
    """A copper pan hung by its handle, its bottom to the wall: the pan, and its iron handle."""
    y = -0.262
    pan = [
        (0.0, 0.0),
        (reach * 0.93, 0.0),
        (reach * 0.98, 0.003),
        (reach, 0.009),
        (reach * 1.02, tall - 0.004),
        (reach * 1.05, tall),
        (reach * 1.02, tall + 0.0015),
        (reach * 0.985, tall - 0.004),
        (reach * 0.96, 0.009),
        (reach * 0.9, 0.004),
        (0.0, 0.0035),
    ]
    middle = z - long - reach
    copper = [move(lathe(pan, 36, "-Y"), (x, y, middle))]
    grip = [
        (x, y - tall * 0.8, middle + reach * 0.99),
        (x, y - tall * 0.92, middle + reach + long * 0.3),
        (x, y - tall * 0.7, z - long * 0.18),
        (x, y - 0.026, z - 0.012),
    ]
    iron = [
        swept(
            spline(grip, 3),
            [0.0085, 0.0075, 0.0068, 0.0062, 0.006, 0.006, 0.0062, 0.0066, 0.007, 0.0068],
            8,
            0.55,
        )
    ]
    ring = [
        (x + 0.0095 * math.cos(a), y - 0.026, z - 0.003 + 0.0095 * math.sin(a))
        for a in (2 * math.pi * k / 14 for k in range(14))
    ]
    iron.append(tube(ring, 0.0032, 6, closed=True))
    iron.append(
        move(
            cylinder(0.0052, 0.004, 8, "Z", 0.001),
            (x - 0.008, y - tall * 0.8, middle + reach * 1.0),
        )
    )
    iron.append(
        move(
            cylinder(0.0052, 0.004, 8, "Z", 0.001),
            (x + 0.008, y - tall * 0.8, middle + reach * 1.0),
        )
    )
    return copper, iron


def pan_rack(at):
    owner = part("pan_rack", at)
    iron, copper = [slab(-0.75, 0.75, -0.2855, -0.2745, -0.03, 0.0, 0.0025)], []
    for x in (-0.7, 0.7):
        iron.append(slab(x - 0.0175, x + 0.0175, -0.006, 0.0, -0.2, 0.028, 0.002))
        iron.append(slab(x - 0.0125, x + 0.0125, -0.292, 0.0, 0.0, 0.012, 0.002))
        brace = spline(
            [
                (x, -0.006, -0.18),
                (x, -0.055, -0.165),
                (x, -0.13, -0.1),
                (x, -0.205, -0.03),
                (x, -0.262, -0.004),
            ],
            4,
        )
        iron.append(tube(brace, 0.0065, 8))
        curl = [
            (
                x,
                -0.055 - 0.036 * (1 - k / 13) * math.cos(math.radians(36.0 * k)),
                -0.056 + 0.036 * (1 - k / 13) * math.sin(math.radians(36.0 * k)),
            )
            for k in range(12)
        ]
        iron.append(swept(curl, [0.0052 - 0.0002 * k for k in range(12)], 7))
        for z in (-0.185, -0.075, 0.016):
            iron.append(
                move(lathe([(0.006, 0.0), (0.005, 0.0028), (0.0, 0.004)], 8, "-Y"), (x, -0.006, z))
            )
        for end in (-0.75, 0.75):
            iron.append(
                move(
                    lathe(
                        [(0.0, 0.0), (0.0105, 0.0), (0.0135, 0.008), (0.009, 0.016), (0.0, 0.018)],
                        12,
                        "X" if end > 0 else "-X",
                    ),
                    (end * 0.976, -0.28, -0.015),
                )
            )
    for x, reach, tall, long in ((-0.5, 0.105, 0.062, 0.05), (-0.255, 0.078, 0.052, 0.075)):
        iron.append(hook_at(x))
        pan, grip = saucepan(x, reach, tall, long, -0.0745)
        copper += pan
        iron += grip
    # A stockpot by its bail.
    iron.append(hook_at(0.0))
    pot = [
        (0.0, -0.33),
        (0.078, -0.33),
        (0.085, -0.3265),
        (0.088, -0.318),
        (0.088, -0.18),
        (0.092, -0.1745),
        (0.0945, -0.171),
        (0.092, -0.1675),
        (0.086, -0.17),
        (0.0845, -0.178),
        (0.0845, -0.318),
        (0.075, -0.3265),
        (0.0, -0.3265),
    ]
    copper.append(move(lathe(pot, 36), (0.0, -0.284, 0.0)))
    bail = [
        (0.091 * math.cos(a), -0.284, -0.186 + 0.107 * math.sin(a))
        for a in (math.pi * k / 18 for k in range(19))
    ]
    iron.append(tube(bail, 0.0031, 6))
    for side in (-1.0, 1.0):
        copper.append(
            slab(*sorted((side * 0.0865, side * 0.0945)), -0.296, -0.272, -0.202, -0.176, 0.002)
        )
    # A colander, its holes ringed, and a ladle and a skimmer by their hooked handles.
    iron.append(hook_at(0.26))
    bowl = [
        (0.0, 0.066),
        (0.03, 0.064),
        (0.058, 0.052),
        (0.078, 0.032),
        (0.088, 0.008),
        (0.0915, 0.002),
        (0.0915, -0.001),
        (0.086, 0.0),
        (0.0745, 0.03),
        (0.055, 0.0485),
        (0.028, 0.06),
        (0.0, 0.062),
    ]
    copper.append(move(lathe(bowl, 32, "-Y"), (0.26, -0.262, -0.193)))
    for r, y, count in ((0.0, -0.3285, 1), (0.024, -0.3275, 6), (0.047, -0.321, 12)):
        for k in range(count):
            a = 2 * math.pi * k / count
            iron.append(
                move(
                    cylinder(0.0036, 0.0025, 7, "-Y", 0.0),
                    (0.26 + r * math.cos(a), y + 0.0018, -0.193 + r * math.sin(a)),
                )
            )
    ear = [
        (0.26 + 0.02 * math.cos(a), -0.267, -0.105 + 0.024 * math.sin(a))
        for a in (2 * math.pi * k / 16 for k in range(16))
    ]
    copper.append(tube(ear, 0.0036, 6, closed=True))
    for x, kind in ((0.46, "ladle"), (0.6, "skimmer")):
        iron.append(hook_at(x))
        stem = spline(
            [(x, -0.284, -0.082), (x, -0.2865, -0.12), (x, -0.284, -0.2), (x, -0.27, -0.262)], 4
        )
        copper.append(
            swept(stem, [0.0062 - 0.0014 * k / len(stem) for k in range(len(stem))], 8, 0.55)
        )
        loop_ = [
            (x + 0.0075 * math.cos(a), -0.284, -0.0755 + 0.0085 * math.sin(a))
            for a in (2 * math.pi * k / 12 for k in range(12))
        ]
        copper.append(tube(loop_, 0.0028, 6, closed=True))
        if kind == "ladle":
            cup = [
                (0.0, 0.0),
                (0.02, 0.002),
                (0.036, 0.0115),
                (0.0445, 0.027),
                (0.0465, 0.041),
                (0.044, 0.041),
                (0.0415, 0.028),
                (0.0335, 0.0145),
                (0.019, 0.006),
                (0.0, 0.0045),
            ]
            copper.append(move(lathe(cup, 24), (x, -0.31, -0.301)))
        else:
            disc = [
                (0.0, 0.0),
                (0.035, 0.0025),
                (0.0475, 0.008),
                (0.0485, 0.0095),
                (0.035, 0.0055),
                (0.0, 0.003),
            ]
            copper.append(move(lathe(disc, 24, "-Y"), (x, -0.262, -0.281)))
    mesh(owner, "Iron", join(*iron), 42.0)
    mesh(owner, "Brass", join(*copper), 42.0)
    return owner


def dresser(at):
    owner = part("dresser", at)
    wood = []
    for k in range(10):
        # Its back of matched boards, a bead run at each joint.
        x = -0.69 + 0.138 * k
        wood.append(slab(x + 0.0012, x + 0.1368, -0.012, 0.0, 0.955, 1.79, 0.002))
    for side in (-1.0, 1.0):
        x = side * 0.69
        end = [
            (0.0, 0.95),
            (-0.11, 0.95),
            (-0.11, 0.99),
            (-0.1, 1.01),
            (-0.082, 1.06),
            (-0.082, 1.16),
            (-0.1, 1.2),
            (-0.11, 1.225),
            (-0.11, 1.26),
            (-0.1, 1.28),
            (-0.082, 1.33),
            (-0.082, 1.43),
            (-0.1, 1.47),
            (-0.11, 1.495),
            (-0.11, 1.77),
            (0.0, 1.77),
        ]
        wood.append(side_prism(end, 0.02, x, 0.002))
    shelves = (0.95, 1.22, 1.49)
    for z in shelves:
        shelf = [
            (-0.01, z),
            (-0.104, z),
            (-0.109, z + 0.004),
            (-0.11, z + 0.01),
            (-0.109, z + 0.016),
            (-0.104, z + 0.02),
            (-0.075, z + 0.02),
            (-0.073, z + 0.0165),
            (-0.067, z + 0.0165),
            (-0.065, z + 0.02),
            (-0.01, z + 0.02),
        ]
        wood.append(drawn(shelf, -0.68, 0.68))
        # The rail before the plates, on its little turned posts.
        wood.append(slab(-0.68, 0.68, -0.105, -0.095, z + 0.078, z + 0.09, 0.002))
        for k in range(7):
            post = [
                (0.0055, 0.0),
                (0.0055, 0.004),
                (0.0035, 0.009),
                (0.0052, 0.03),
                (0.0035, 0.05),
                (0.005, 0.056),
                (0.005, 0.06),
            ]
            wood.append(move(lathe(post, 8), (-0.6 + 0.2 * k, -0.1, z + 0.019)))
    crown = [
        (0.0, 1.745),
        (-0.094, 1.745),
        (-0.097, 1.752),
        (-0.104, 1.757),
        (-0.11, 1.767),
        (-0.114, 1.778),
        (-0.12, 1.783),
        (-0.12, 1.796),
        (-0.117, 1.8),
        (0.0, 1.8),
    ]
    wood.append(drawn(crown, -0.72, 0.72))
    frieze_line = [(-0.68, 1.745)]
    for k in range(9):
        # Its frieze cut to a run of shallow scallops.
        x0 = -0.68 + 1.36 * k / 9
        frieze_line += [
            (x0 + 1.36 / 9 * s, 1.722 + 0.014 * abs(math.sin(math.pi * s)) ** 0.7)
            for s in (0.0, 0.2, 0.5, 0.8)
        ]
    frieze_line += [(0.68, 1.722), (0.68, 1.745)]
    wood.append(move(prism(frieze_line, 0.012, "-Y", 0.0), (0.0, -0.098, 0.0)))
    white, blue = [], []
    plate = [
        (0.0, 0.0),
        (0.05, 0.0),
        (0.056, -0.002),
        (0.066, -0.002),
        (0.07, 0.001),
        (0.081, 0.0065),
        (0.108, 0.0115),
        (0.115, 0.014),
        (0.1155, 0.0155),
        (0.107, 0.0142),
        (0.08, 0.0092),
        (0.069, 0.0045),
        (0.06, 0.0035),
        (0.0, 0.0035),
    ]
    for row, z in enumerate(shelves):
        for k in range(8):
            if (row, k) == (1, 5):
                continue
            size = 1.0 if row else 0.94
            lean = (
                Matrix.Translation((-0.5495 + k * 0.157, -0.0425, z + 0.0185 + 0.114 * size))
                @ Matrix.Rotation(math.radians(78.0 + (k * 5 + row * 3) % 4), 4, "X")
                @ Matrix.Diagonal((size, size, size, 1.0))
            )
            white.append(move(lathe(plate, 28), matrix=lean))
            for r, thick, up in ((0.1015, 0.0024, 0.0135), (0.0845, 0.0011, 0.0104)):
                line = [
                    (r - thick, up - thick * 0.19 + 0.0004),
                    (r + thick, up + thick * 0.19 + 0.0004),
                ]
                blue.append(move(lathe(line, 28), matrix=lean))
    # Jugs and cups where a plate is out.
    jug = [
        (0.0, 0.0),
        (0.026, 0.0),
        (0.0275, 0.004),
        (0.037, 0.022),
        (0.0385, 0.044),
        (0.031, 0.068),
        (0.0265, 0.086),
        (0.0295, 0.1),
        (0.031, 0.102),
        (0.0285, 0.102),
        (0.0245, 0.086),
        (0.029, 0.066),
        (0.0355, 0.044),
        (0.0, 0.01),
    ]
    white.append(move(lathe(jug, 24), (-0.5495 + 5 * 0.157, -0.053, 1.24)))
    handle = spline(
        [
            (0.265, -0.053, 1.333),
            (0.292, -0.053, 1.33),
            (0.2965, -0.053, 1.3),
            (0.273, -0.053, 1.272),
        ],
        4,
    )
    white.append(swept(handle, [0.0042] * len(handle), 7))
    mesh(owner, "Wood", join(*wood), 38.0)
    mesh(owner, "White", join(*white), 42.0)
    mesh(owner, "Faience", join(*blue), 42.0)
    return owner


def wall_bars(at):
    owner = part("wall_bars", at)
    wood, iron = [], []
    for x in (-0.28, 0.28):
        stile = [
            (-0.01, 0.0),
            (-0.074, 0.0),
            (-0.08, 0.008),
            (-0.08, 2.2),
            (-0.076, 2.235),
            (-0.06, 2.265),
            (-0.036, 2.28),
            (-0.01, 2.28),
        ]
        wood.append(side_prism(stile, 0.04, x, 0.005))
    for k in range(15):
        # Each rail oval, for the hand, and pinned through the stile; the head rail stands proud.
        z, out = 0.12 + k * 0.146, -0.045 if k < 14 else -0.058
        rail = [(x, out, z) for x in (-0.262, -0.24, 0.0, 0.24, 0.262)]
        rows = []
        for (x, y, up), swell in zip(rail, (0.86, 1.0, 1.0, 1.0, 0.86)):
            rows.append(
                [
                    (x, y - 0.0135 * swell * math.cos(a), up + 0.0195 * swell * math.sin(a))
                    for a in (2 * math.pi * s / 14 for s in range(14))
                ]
            )
        wood.append(loft(rows))
        for x in (-0.28, 0.28):
            wood.append(move(cylinder(0.0065, 0.0022, 9, "-Y", 0.0008), (x, -0.0792, z)))
    for x in (-0.28, 0.28):
        for z in (0.3, 1.2, 2.1):
            iron.append(slab(x - 0.025, x + 0.025, -0.012, 0.0, z - 0.045, z + 0.045, 0.002))
            for up in (-0.032, 0.032):
                iron.append(
                    move(
                        lathe([(0.0055, 0.0), (0.0045, 0.0025), (0.0, 0.0035)], 8, "-Y"),
                        (x + math.copysign(0.0205, x), -0.012, z + up),
                    )
                )
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def plaque(at):
    owner = part("plaque", at)
    board = [
        (0.0, 0.0),
        (0.0, 0.006),
        (0.002, 0.0085),
        (0.006, 0.0095),
        (0.0085, 0.0125),
        (0.0135, 0.0155),
        (0.019, 0.016),
    ]
    plate = [(0.0, 0.0), (0.0, 0.002), (0.0028, 0.0036), (0.007, 0.0038)]
    brass = [moulded(-0.17, 0.17, -0.11, 0.11, plate, -0.016, radius=0.008, filled=True)]
    line = ringed([(0.0, 0.0), (0.0005, 0.0007)], [(0.0016, 0.0007), (0.0021, 0.0)])
    dark = [moulded(-0.157, 0.157, -0.097, 0.097, line, -0.0197, radius=0.014)]
    # Its engraving: a crest over a heading and lines of names, cut in words.
    for z, half, tall, words in (
        (0.036, 0.098, 0.0125, 3),
        (0.012, 0.115, 0.0062, 6),
        (-0.004, 0.125, 0.0062, 7),
        (-0.02, 0.105, 0.0062, 5),
        (-0.036, 0.12, 0.0062, 6),
        (-0.062, 0.05, 0.0085, 2),
    ):
        x = -half
        for k in range(words):
            wide = 2 * half / words * (0.62 + 0.26 * ((k * 5 + int(z * 1000)) % 3) / 2)
            dark.append(
                slab(x, min(x + wide, half), -0.0204, -0.0197, z - tall / 2, z + tall / 2, 0.0)
            )
            x += 2 * half / words
    dark.append(
        move(prism(star(5, 0.0055, 0.0135, math.pi / 2), 0.0008, "-Y"), (0.0, -0.02, 0.069))
    )
    for side in (-1.0, 1.0):
        for k in range(5):
            a = math.radians(-40.0 + 26.0 * k)
            spot = (side * 0.0235 * math.cos(a), -0.0198, 0.069 + 0.0215 * math.sin(a))
            tip = (side * 0.0295 * math.cos(a + 0.3), -0.0198, 0.069 + 0.0275 * math.sin(a + 0.3))
            dark.append(
                leaf(
                    [spot, ((spot[0] + tip[0]) / 2, -0.02, (spot[2] + tip[2]) / 2), tip],
                    [0.001, 0.0024, 0.0004],
                    (0.0, -1.0, 0.0),
                    0.0006,
                )
            )
    for x in (-0.147, 0.147):
        for z in (-0.087, 0.087):
            brass.append(
                move(
                    lathe(
                        [(0.0068, 0.0), (0.0062, 0.0022), (0.0035, 0.0036), (0.0, 0.0042)], 14, "-Y"
                    ),
                    (x, -0.0196, z),
                )
            )
    mesh(owner, "Wood", moulded(-0.2, 0.2, -0.14, 0.14, board, filled=True), 35.0)
    mesh(owner, "Brass", join(*brass), 38.0)
    mesh(owner, "Dark", join(*dark), 35.0)
    return owner


def pigeonholes(at):
    owner = part("pigeonholes", at)
    wood, brass, linen, canvas, twine = (
        [slab(-0.48, 0.48, -0.008, 0.0, 0.95, 1.75, 0.0)],
        [],
        [],
        [],
        [],
    )
    for k in range(5):
        x, outer = -0.48 + k * 0.24, k in (0, 4)
        half = 0.01 if outer else 0.006
        wood.append(slab(x - half, x + half, -0.1 if outer else -0.094, 0.0, 0.94, 1.76, 0.0015))
    for k in range(5):
        z, outer = 0.95 + k * 0.2, k in (0, 4)
        half = 0.01 if outer else 0.006
        wood.append(slab(-0.49, 0.49, -0.1 if outer else -0.094, 0.0, z - half, z + half, 0.0015))
    for column in range(4):
        for row in range(4):
            x, floor = -0.36 + column * 0.24, 0.956 + row * 0.2 + (0.004 if row == 0 else 0.0)
            # A brass holder for the hole's name on the shelf under it.
            brass.append(
                moulded(
                    x - 0.027,
                    x + 0.027,
                    floor - 0.0135,
                    floor - 0.0005,
                    ringed([(0.0, 0.0), (0.0, 0.0018)], [(0.002, 0.0018), (0.0028, 0.0)]),
                    -0.0942 if row else -0.1,
                )
            )
            linen.append(
                slab(
                    x - 0.0245,
                    x + 0.0245,
                    -0.0948 if row else -0.1006,
                    -0.0935,
                    floor - 0.0112,
                    floor - 0.0028,
                    0.0,
                )
            )
            fill = (column * 7 + row * 3) % 5
            if fill == 0:
                # Letters laid flat, one on another, none quite square.
                for sheet in range(7):
                    skew = ((sheet * 37 + column * 11) % 7 - 3) * 0.6
                    letter = slab(-0.077, 0.077, -0.036, 0.036, 0.0, 0.0042, 0.0008)
                    linen.append(
                        move(
                            letter,
                            matrix=Matrix.Translation(
                                (x + 0.002 * ((sheet * 5) % 3 - 1), -0.05, floor + sheet * 0.0046)
                            )
                            @ Matrix.Rotation(math.radians(skew), 4, "Z"),
                        )
                    )
            elif fill in (1, 3):
                # Letters stood on edge, leaning on the side.
                for sheet in range(9 if fill == 1 else 5):
                    tall, lean = (
                        0.088 + 0.007 * ((sheet * 3 + row) % 4),
                        7.0 + 2.2 * ((sheet * 2) % 3),
                    )
                    letter = slab(0.0, 0.0034, -0.034, 0.03, 0.0, tall, 0.0006)
                    linen.append(
                        move(
                            letter,
                            matrix=Matrix.Translation((x - 0.087 + sheet * 0.0115, -0.05, floor))
                            @ Matrix.Rotation(math.radians(lean), 4, "Y"),
                        )
                    )
            elif fill == 2:
                # A parcel in canvas, corded both ways.
                y0, y1, tall, half = -0.086, -0.014, 0.112, 0.078
                canvas.append(slab(x - half, x + half, y0, y1, floor, floor + tall, 0.0065, 2))
                for off in (-0.03, 0.034):
                    cord = [
                        (x + off, y0 - 0.0008, floor + 0.002),
                        (x + off, y0 - 0.0008, floor + tall - 0.003),
                        (x + off, y0 + 0.004, floor + tall + 0.0008),
                        (x + off, y1 - 0.004, floor + tall + 0.0008),
                    ]
                    twine.append(tube(cord, 0.0016, 5))
                twine.append(
                    tube(
                        [
                            (x - half - 0.0006, y0 + 0.006, floor + tall * 0.56),
                            (x - half + 0.005, y0 - 0.001, floor + tall * 0.56),
                            (x + half - 0.005, y0 - 0.001, floor + tall * 0.56),
                            (x + half + 0.0006, y0 + 0.006, floor + tall * 0.56),
                        ],
                        0.0016,
                        5,
                    )
                )
                linen.append(
                    slab(x - 0.026, x + 0.022, y0 - 0.0012, y0, floor + 0.018, floor + 0.05, 0.0)
                )
    mesh(owner, "Wood", join(*wood), 38.0)
    mesh(owner, "Brass", join(*brass), 38.0)
    mesh(owner, "Linen", join(*linen), 35.0)
    mesh(owner, "Canvas", join(*canvas), 45.0)
    mesh(owner, "Iron", join(*twine), 45.0)
    return owner


def mail_sack(at):
    owner = part("mail_sack", at)
    iron = [
        move(
            prism(rounded(-0.02, 0.405, 0.02, 0.46, 0.008, 3), 0.005, "-Y", 0.001, 1),
            (0.0, -0.0025, 0.0),
        )
    ]
    iron.append(
        tube(
            spline(
                [
                    (0.0, -0.003, 0.425),
                    (0.0, -0.07, 0.421),
                    (0.0, -0.13, 0.415),
                    (0.0, -0.153, 0.426),
                    (0.0, -0.15, 0.446),
                ],
                4,
            ),
            0.0062,
            8,
        )
    )
    for z in (0.415, 0.45):
        iron.append(
            move(lathe([(0.0048, 0.0), (0.004, 0.0024), (0.0, 0.0034)], 8, "-Y"), (0.0, -0.005, z))
        )
    # The sack, heavy at its foot, gathered in pleats to its neck and flaring over the cord.
    profile = [
        (0.0, 0.02, 0.0),
        (0.07, 0.021, 0.0),
        (0.1, 0.029, 0.0),
        (0.118, 0.052, 0.01),
        (0.1255, 0.09, 0.02),
        (0.124, 0.14, 0.025),
        (0.1185, 0.19, 0.035),
        (0.107, 0.24, 0.05),
        (0.088, 0.29, 0.08),
        (0.062, 0.33, 0.13),
        (0.036, 0.357, 0.18),
        (0.023, 0.369, 0.16),
        (0.021, 0.376, 0.12),
        (0.026, 0.386, 0.17),
        (0.037, 0.4, 0.22),
        (0.041, 0.409, 0.25),
        (0.034, 0.41, 0.25),
        (0.018, 0.39, 0.1),
        (0.0, 0.386, 0.0),
    ]
    rows, sides = [], 40
    for radius, z, pleat in profile:
        row = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            wave = math.cos(10 * a + 0.6 * math.sin(3 * a)) * pleat
            slump = (
                0.045
                * math.sin(2 * a + 9.0 * z)
                * min(1.0, radius / 0.1)
                * (0.4 if z < 0.05 else 1.0)
            )
            r = max(radius, 0.0005) * (1.0 + wave * 0.5 - abs(wave) * 0.25 + slump)
            row.append(
                (min(0.1295, max(-0.1295, r * math.cos(a))), -0.125 + 0.92 * r * math.sin(a), z)
            )
        rows.append(row)
    sack = [loft(rows)]
    for lift in (0.369, 0.3745):
        ring = [
            (0.0245 * math.cos(a), -0.125 + 0.0235 * math.sin(a), lift + 0.0015 * math.sin(a * 2))
            for a in (2 * math.pi * k / 16 for k in range(16))
        ]
        sack.append(tube(ring, 0.0034, 6, closed=True))
    sling = spline(
        [
            (0.0, -0.148, 0.372),
            (0.004, -0.157, 0.398),
            (0.004, -0.152, 0.424),
            (-0.004, -0.14, 0.427),
            (-0.004, -0.13, 0.4),
            (0.0, -0.104, 0.374),
        ],
        3,
    )
    sack.append(tube(sling, 0.0032, 6))
    # The label at its neck.
    tag = move(
        slab(-0.018, 0.018, -0.0008, 0.0008, -0.05, 0.0, 0.0),
        matrix=Matrix.Translation((0.024, -0.178, 0.345))
        @ Matrix.Rotation(math.radians(24.0), 4, "X")
        @ Matrix.Rotation(math.radians(-14.0), 4, "Y"),
    )
    mesh(owner, "Iron", join(*iron), 42.0)
    mesh(owner, "Canvas", join(*sack), 60.0)
    mesh(owner, "Linen", tag, 35.0)
    return owner


def wheel_stand(at):
    owner = part("wheel_stand", at)
    wood, brass, iron, white = [], [], [], []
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
    # The wheel on its shaft: a rim of felloes between brass bands, turned spokes to their handles.
    hub, reach = Vector((0.0, -0.078, 1.0)), 0.36
    brass.append(move(lathe([(0.026, 0.0), (0.026, 0.03)], 20, "-Y"), (0.0, -0.045, 1.0)))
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
    # The binnacle: a panelled teak stand, its brass hood with a lamp either side, its two spheres.
    x = -0.52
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
    # The engine-order telegraph: its pedestal, a dial of sectors, its lever at full ahead.
    x = 0.52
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
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 42.0)
    mesh(owner, "Iron", join(*iron), 42.0)
    mesh(owner, "White", join(*white), 35.0)
    return owner


def chart_case(at):
    owner = part("chart_case", at)
    wood = [slab(-0.5, 0.5, -0.1, 0.0, 0.49, 0.94, 0.0)]
    foot = [
        (0.0, 0.46),
        (-0.103, 0.46),
        (-0.107, 0.464),
        (-0.107, 0.478),
        (-0.104, 0.486),
        (-0.1, 0.492),
        (0.0, 0.492),
    ]
    top = [
        (0.0, 0.936),
        (-0.1, 0.936),
        (-0.103, 0.942),
        (-0.109, 0.947),
        (-0.113, 0.954),
        (-0.112, 0.963),
        (-0.107, 0.97),
        (0.0, 0.97),
    ]
    wood += [drawn(foot, -0.51, 0.51, 0.0015), drawn(top, -0.52, 0.52, 0.0015)]
    brass = []
    front = [(0.0, 0.0), (0.0, 0.007), (0.0015, 0.0085), (0.0045, 0.008), (0.006, 0.0055)]
    for z0, z1 in ((0.504, 0.708), (0.722, 0.926)):
        wood.append(moulded(-0.482, 0.482, z0, z1, front, -0.1, filled=True))
        for x in (-0.28, 0.28):
            # A cup pull either side, a name in its frame between.
            cup = half_turned(
                [(0.034, 0.0), (0.034, 0.004), (0.031, 0.012), (0.022, 0.0185), (0.0, 0.021)],
                0.3,
                0.0,
                14,
            )
            brass.append(move(cup, (x, -0.1055, (z0 + z1) / 2 - 0.006)))
            brass.append(
                slab(
                    x - 0.038,
                    x + 0.038,
                    -0.1075,
                    -0.1055,
                    (z0 + z1) / 2 - 0.009,
                    (z0 + z1) / 2 - 0.004,
                    0.0008,
                )
            )
        brass.append(
            moulded(
                -0.045,
                0.045,
                (z0 + z1) / 2 - 0.013,
                (z0 + z1) / 2 + 0.013,
                ringed([(0.0, 0.0), (0.0, 0.002)], [(0.003, 0.002), (0.004, 0.0)]),
                -0.1055,
            )
        )
    rim = ringed(
        [
            (0.0, 0.0),
            (0.0, 0.012),
            (0.003, 0.017),
            (0.009, 0.0195),
            (0.015, 0.0185),
            (0.02, 0.014),
            (0.025, 0.013),
        ],
        [(0.03, 0.0115), (0.0325, 0.008), (0.0325, 0.0)],
    )
    wood.append(moulded(-0.42, 0.42, 1.1, 1.75, rim))
    linen = [
        slab(-0.391, 0.391, -0.006, 0.0, 1.129, 1.721, 0.0),
        slab(-0.041, 0.041, -0.1062, -0.1052, 0.5945, 0.6175, 0.0),
        slab(-0.041, 0.041, -0.1062, -0.1052, 0.8125, 0.8355, 0.0),
    ]
    # The chart: its graduated border, its meridians and parallels, a coast either side, a rose, a track.
    ink, y = [], -0.0068
    border = ringed([(0.0, 0.0), (0.0, 0.0008)], [(0.0022, 0.0008), (0.0022, 0.0)])
    ink += [
        moulded(-0.375, 0.375, 1.145, 1.705, border, -0.006),
        moulded(-0.362, 0.362, 1.158, 1.692, border, -0.006),
    ]
    for k in range(30):
        ink.append(
            slab(-0.362 + k * 0.0241, -0.362 + k * 0.0241 + 0.012, y, -0.006, 1.1475, 1.1575, 0.0)
        )
        ink.append(
            slab(-0.362 + k * 0.0241, -0.362 + k * 0.0241 + 0.012, y, -0.006, 1.6925, 1.7025, 0.0)
        )
    ink += [
        slab(x - 0.0006, x + 0.0006, y, -0.006, 1.16, 1.69, 0.0)
        for x in (-0.241, -0.12, 0.0, 0.12, 0.241)
    ]
    ink += [
        slab(-0.36, 0.36, y, -0.006, z - 0.0006, z + 0.0006, 0.0)
        for z in (1.266, 1.372, 1.478, 1.584)
    ]
    west = [
        (-0.36, 1.61),
        (-0.3, 1.585),
        (-0.262, 1.605),
        (-0.235, 1.56),
        (-0.262, 1.52),
        (-0.225, 1.5),
        (-0.258, 1.46),
        (-0.3, 1.45),
        (-0.272, 1.41),
        (-0.31, 1.38),
        (-0.298, 1.33),
        (-0.335, 1.29),
        (-0.36, 1.285),
    ]
    east = [
        (0.36, 1.655),
        (0.32, 1.63),
        (0.3, 1.655),
        (0.262, 1.62),
        (0.29, 1.588),
        (0.25, 1.56),
        (0.275, 1.52),
        (0.31, 1.515),
        (0.27, 1.47),
        (0.3, 1.44),
        (0.318, 1.39),
        (0.288, 1.35),
        (0.31, 1.3),
        (0.36, 1.27),
    ]
    isle = [
        (0.18, 1.565),
        (0.205, 1.58),
        (0.222, 1.555),
        (0.205, 1.52),
        (0.178, 1.525),
        (0.168, 1.545),
        (0.18, 1.565),
    ]
    for coast in (west, east, isle):
        line = spline([(x, -0.0062, z) for x, z in coast], 3)
        ink.append(tube(line, 0.0017, 5))
    for k in range(16):
        reach = 0.046 if k % 4 == 0 else (0.031 if k % 2 == 0 else 0.018)
        way = Matrix.Translation((-0.12, 0.0, 1.27)) @ Matrix.Rotation(2 * math.pi * k / 16, 4, "Y")
        ink.append(
            move(
                prism([(-0.0035, 0.004), (0.0, 0.0), (0.0035, 0.004), (0.0, reach)], 0.0008, "-Y"),
                matrix=way @ Matrix.Translation((0.0, -0.0064, 0.0)),
            )
        )
    for r in (0.036, 0.05):
        ink.append(
            move(
                lathe(
                    [
                        (r - 0.0007, 0.0058),
                        (r - 0.0007, 0.0067),
                        (r + 0.0007, 0.0067),
                        (r + 0.0007, 0.0058),
                    ],
                    32,
                    "-Y",
                ),
                (-0.12, 0.0, 1.27),
            )
        )
    track = [
        (0.262, 1.54),
        (0.19, 1.488),
        (0.07, 1.462),
        (-0.06, 1.455),
        (-0.17, 1.468),
        (-0.235, 1.484),
    ]
    red = []
    for (ax, az), (bx, bz) in zip(track, track[1:]):
        for dash in range(4):
            p, q = (dash + 0.1) / 4, (dash + 0.72) / 4
            red.append(
                tube(
                    [
                        (ax + (bx - ax) * p, -0.0064, az + (bz - az) * p),
                        (ax + (bx - ax) * q, -0.0064, az + (bz - az) * q),
                    ],
                    0.0014,
                    4,
                )
            )
    mesh(owner, "Wood", join(*wood), 38.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Linen", join(*linen), 35.0)
    mesh(owner, "Serge", join(*ink), 35.0)
    mesh(owner, "Signal", join(*red), 35.0)
    return owner


def voice_pipe(at):
    owner = part("voice_pipe", at)
    x, y = 0.0, -0.04
    brass = [move(cylinder(0.022, 0.93, 20, "Z", 0.0, 0.07), (x, y, 0.0))]
    # The bell mouth, rolled at its lip, the whistle's plug in it on its chain.
    bell = [
        (0.022, 0.085),
        (0.0265, 0.082),
        (0.0265, 0.074),
        (0.023, 0.07),
        (0.0235, 0.058),
        (0.0275, 0.038),
        (0.035, 0.018),
        (0.042, 0.006),
        (0.045, 0.001),
        (0.0445, -0.003),
        (0.041, -0.0035),
        (0.0385, 0.0),
        (0.031, 0.013),
        (0.0235, 0.034),
        (0.0, 0.04),
    ]
    brass.append(move(lathe(bell, 32), (x, y, 0.0)))
    plug = [
        (0.0345, 0.012),
        (0.036, 0.004),
        (0.036, -0.0025),
        (0.029, -0.0055),
        (0.012, -0.0065),
        (0.0085, -0.0085),
        (0.011, -0.0105),
        (0.0, -0.0125),
    ]
    brass.append(move(lathe([(0.0, 0.012), *plug], 24), (x, y, 0.0)))
    line = spline(
        [
            (0.03, y - 0.012, -0.004),
            (0.05 * 0.86, y - 0.02, 0.02),
            (0.0445, y - 0.012, 0.06),
            (0.026, y - 0.006, 0.079),
        ],
        5,
    )
    for k in range(len(line) - 1):
        middle = (line[k] + line[k + 1]) / 2
        brass.append(move(lathe([(0.0, -0.0026), (0.0021, 0.0), (0.0, 0.0026)], 6), middle))
    for z in (0.3, 0.8):
        # A clip round it, screwed to its block on the wall.
        brass.append(slab(-0.031, 0.031, -0.006, 0.0, z - 0.012, z + 0.012, 0.0015))
        brass.append(slab(-0.012, 0.012, -0.03, -0.004, z - 0.009, z + 0.009, 0.0015))
        brass.append(
            move(
                lathe([(0.022, -0.009), (0.0248, -0.008), (0.0248, 0.008), (0.022, 0.009)], 20),
                (x, y, z),
            )
        )
        for side in (-1.0, 1.0):
            brass.append(
                move(
                    lathe([(0.0042, 0.0), (0.0034, 0.0022), (0.0, 0.003)], 8, "-Y"),
                    (side * 0.0235, -0.006, z),
                )
            )
    brass.append(
        move(
            lathe(
                [
                    (0.022, 0.55),
                    (0.0295, 0.552),
                    (0.0295, 0.562),
                    (0.0255, 0.5635),
                    (0.0255, 0.5665),
                    (0.0295, 0.568),
                    (0.0295, 0.578),
                    (0.022, 0.58),
                ],
                24,
            ),
            (x, y, 0.0),
        )
    )
    mesh(owner, "Brass", join(*brass), 42.0)
    return owner


clear()
stage()
places = (
    (pool_side, (0.5, -1.0, 1.0)),
    (pool_rim, (0.5, -1.15, 1.0)),
    (pool_water, (0.5, -2.0, 1.0)),
    (pool_ladder, (0.5, -1.3, 1.0)),
    (tile_skirting, (-0.4, 0.0, 0.0)),
    (tile_course, (-0.4, 0.0, 1.21)),
    (moorish_dado, (1.4, 0.0, 0.0)),
    (niche, (1.4, 0.0, 0.0)),
    (frieze, (1.4, 0.0, 1.95)),
    (bath_lantern, (2.6, -1.0, 2.6)),
    (court_line, (2.2, 0.0, 2.0)),
    (gallery_fascia, (3.5, 0.0, 2.6)),
    (pan_rack, (3.5, 0.0, 2.25)),
    (dresser, (3.5, 0.0, 0.0)),
    (wall_bars, (5.0, 0.0, 0.0)),
    (plaque, (5.8, 0.0, 1.5)),
    (pigeonholes, (7.0, 0.0, 0.0)),
    (mail_sack, (8.2, 0.0, 1.85)),
    (wheel_stand, (9.6, 0.0, 0.0)),
    (chart_case, (11.2, 0.0, 0.0)),
    (voice_pipe, (12.3, 0.0, 1.3)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("service")
