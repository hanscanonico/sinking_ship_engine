"""What lies about her open decks and flies over them, built in Blender: run headless, it writes
art/models/deck_life/deck_life.blend, which tools/export_assets.py exports as
assets/models/deck_life.glb.

    blender -b --factory-startup -P tools/models/deck_life.py

A deck piece stands on Z = 0 with the wall or the rail behind it as Y = 0, out toward -Y:

barrel         - 0.58 x 0.58 x 0.84: a coopered cask, its hoops of iron
fish_boxes     - 0.75 x 0.46 x 0.62: three deal boxes stacked askew, the top one full of fish
luggage        - 1.0 x 0.52 x 1.0: a cabin trunk, a suitcase and a hat box on it
folded_chairs  - 0.62 x 0.34 x 1.15: three deck chairs folded and leant on the wall
steamer_chair  - 1.5 x 0.58 x 0.88: a deck chair set out along the wall, a rug thrown over it
mop_bucket     - 0.5 x 0.32 x 1.35: a mop leant by its bucket
trawl_net      - 1.5 x 0.6 x 0.42: a trawl in a heap, its floats on it
coal_sacks     - 1.1 x 0.5 x 0.6: sacks slumped on one another
creels         - 0.62 x 0.44 x 0.72: two lobster creels, one on the other

rope_hank      - 0.34 x 0.11 x 0.78: a line coiled on its pin, hung from Z = 0 down the wall
rope_fender    - 0.28 x 0.28 x 1.2: a fender of rope hung from Z = 0 down her side

On her ends and her roofs, about the pivot: ensign_staff (2.6 high), signal_mast (4.3 high, its
yard 2.6 across X), search_light (0.95 high, its glass toward -Y).

A great black-backed gull, its bill toward -Y: gull_body (about its middle), gull_wing and
gull_wing_tip (each from its joint out along +X; the other side's are mirrored), gull_perched
(standing on Z = 0).
"""

import math
import os
import random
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
    rivet,
    rounded,
    save,
    side_prism,
    slab,
    spline,
    stage,
    strand,
    suitcase,
    swept,
    triangles,
    tube,
)


def turned_by(bm, degrees, axis="Z", about=(0.0, 0.0, 0.0)):
    way = Matrix.Rotation(math.radians(degrees), 4, axis)
    return move(bm, matrix=Matrix.Translation(about) @ way @ Matrix.Translation(-Vector(about)))


def barrel(at):
    """A coopered cask: twenty staves, their joints let in, its heads of boards in their chimes, its
    hoops riveted, a bung in its belly."""
    owner = part("barrel", at)
    tall, belly, head, staves = 0.84, 0.29, 0.245, 20

    def bulge(share):
        return head + (belly - head) * math.sin(math.pi * min(1.0, max(0.0, share)))

    rows = []
    for inner, z in ((0.03, 0.055), (0.026, 0.004), (0.02, 0.0), (0.006, 0.0), (0.0, 0.006)):
        rows.append((bulge(z / tall) - inner, z, 0.0))
    rows += [(bulge(k / 12), tall * k / 12, 0.0032) for k in range(1, 12)]
    for inner, z in (
        (0.0, tall - 0.006),
        (0.006, tall),
        (0.02, tall),
        (0.026, tall - 0.004),
        (0.03, tall - 0.055),
    ):
        rows.append((bulge(z / tall) - inner, z, 0.0))
    ring_ = []
    for k in range(staves):
        a, step = 2 * math.pi * k / staves, 2 * math.pi / staves
        ring_ += [
            (a - step * 0.035, 1.0),
            (a, -1.0),
            (a + step * 0.035, 1.0),
            (a + step * 0.5, 1.0),
        ]
    cask = loft(
        [
            [
                (
                    (r - (deep if side < 0 else 0.0)) * math.cos(a),
                    (r - (deep if side < 0 else 0.0)) * math.sin(a),
                    z,
                )
                for a, side in ring_
            ]
            for r, z, deep in rows
        ]
    )
    wood = [cask]
    for z in (tall - 0.05, 0.05):
        # Its head's boards, cut round, the joints between them.
        r, wide = 0.228, 0.0912
        for k in range(5):
            x0, x1 = -r + k * wide + 0.001, -r + (k + 1) * wide - 0.001
            far = [
                (x, math.sqrt(max(0.0, r * r - x * x)))
                for x in (x0 + (x1 - x0) * j / 5 for j in range(6))
            ]
            outline = [*far, *[(x, -y) for x, y in reversed(far)]]
            outline = [
                p
                for i, p in enumerate(outline)
                if i == 0 or (Vector(p) - Vector(outline[i - 1])).length > 1e-4
            ]
            wood.append(move(prism(outline, 0.018, "Z", 0.0015, 1), (0.0, 0.0, z)))
    wood.append(
        move(
            lathe([(0.024, 0.0), (0.022, 0.0045), (0.0, 0.0055)], 16, "-Y"),
            (0.0, -belly + 0.002, tall * 0.5),
        )
    )
    mesh(owner, "Tread", move(join(*wood), (0.0, -belly, 0.0)), 28.0)
    iron = []
    for share, high in (
        (0.045, 0.036),
        (0.17, 0.03),
        (0.34, 0.03),
        (0.66, 0.03),
        (0.83, 0.03),
        (0.955, 0.036),
    ):
        z = tall * share
        low, top = bulge((z - high / 2) / tall), bulge((z + high / 2) / tall)
        iron.append(
            lathe(
                [
                    (low - 0.002, z - high / 2),
                    (low + 0.0022, z - high / 2),
                    (top + 0.0022, z + high / 2),
                    (top - 0.002, z + high / 2),
                    (low - 0.002, z - high / 2),
                ],
                40,
            )
        )
        for lift in (-0.25, 0.25):
            a = 2.3 + share * 3.0
            r = bulge(share) + 0.002
            iron.append(
                move(
                    move(rivet((0.0, 0.0, 0.0), 0.0055, "X"), matrix=Matrix.Rotation(a, 4, "Z")),
                    (r * math.cos(a), r * math.sin(a), z + lift * high),
                )
            )
    mesh(owner, "Iron", move(join(*iron), (0.0, -belly, 0.0)), 35.0)


def deal_box(size, wall=0.014):
    """A fish box of deal: two boards to a side with a gap between, cleats at its corners, their nails,
    a hand hole in each end; (deal, iron)."""
    x, y, z = (size[0] / 2, size[1] / 2, size[2])
    deal, iron = [], []
    for k in range(4):
        y0 = -y + wall + k * (2 * y - 2 * wall) / 4
        deal.append(
            slab(
                -x + wall,
                x - wall,
                y0 + 0.0015,
                y0 + (2 * y - 2 * wall) / 4 - 0.0015,
                0.004,
                0.016,
                0.0015,
            )
        )
    for low, high in ((0.0, z * 0.47), (z * 0.53, z)):
        deal += [
            slab(-x, x, -y, -y + wall, low, high, 0.002),
            slab(-x, x, y - wall, y, low, high, 0.002),
        ]
    for side in (-1, 1):
        a = side * (x - wall / 2)
        deal.append(slab(a - wall / 2, a + wall / 2, -y + wall, y - wall, 0.0, z * 0.47, 0.002))
        # Its upper end board is cut away for a hand.
        end = [
            (-y + wall, z * 0.53),
            (y - wall, z * 0.53),
            (y - wall, z),
            (0.062, z),
            (0.052, z - 0.022),
            (0.036, z - 0.03),
            (-0.036, z - 0.03),
            (-0.052, z - 0.022),
            (-0.062, z),
            (-y + wall, z),
        ]
        deal.append(side_prism(end, wall, a, 0.0015))
        for across in (-1, 1):
            b = across * (y - wall - 0.0145)
            deal.append(
                slab(
                    side * (x - wall - 0.0125) - 0.0125,
                    side * (x - wall - 0.0125) + 0.0125,
                    b - 0.0145,
                    b + 0.0145,
                    0.016,
                    z - 0.004,
                    0.002,
                )
            )
            for lift in (0.13, 0.34, 0.64, 0.88):
                iron.append(
                    rivet(
                        (side * (x - 0.022), across * y, z * lift),
                        0.0042,
                        "-Y" if across < 0 else "Y",
                    )
                )
    return join(*deal), join(*iron)


def fish(length, at, way, roll):
    """A cod laid flat: its body drawn to its tail, its gill, its fins and its tail; (body, eye)."""
    stations = (
        (0.0, 0.012, 0.012, 0.0),
        (0.03, 0.03, 0.034, 0.0),
        (0.1, 0.052, 0.066, -0.004),
        (0.19, 0.066, 0.092, -0.008),
        (0.205, 0.064, 0.09, -0.008),
        (0.3, 0.07, 0.102, -0.01),
        (0.45, 0.06, 0.09, -0.006),
        (0.62, 0.04, 0.06, 0.0),
        (0.78, 0.022, 0.034, 0.002),
        (0.87, 0.014, 0.024, 0.002),
    )
    rows = [
        [
            (share * length, (middle + deep * math.cos(a)) * length, thick * math.sin(a) * length)
            for a in (2 * math.pi * k / 12 for k in range(12))
        ]
        for share, thick, deep, middle in stations
    ]
    bits = [loft(rows)]
    bits.append(
        prism(
            [
                (0.855 * length, -0.02 * length),
                (0.93 * length, -0.05 * length),
                (length, -0.1 * length),
                (0.965 * length, 0.0),
                (length, 0.1 * length),
                (0.93 * length, 0.055 * length),
                (0.855 * length, 0.025 * length),
            ],
            0.004,
        )
    )
    for x0, x1, tall_ in ((0.24, 0.36, 0.05), (0.4, 0.56, 0.045), (0.6, 0.76, 0.035)):
        base = 0.075 if x0 < 0.5 else 0.045
        bits.append(
            prism(
                [
                    (x0 * length, base * length),
                    (x1 * length, (base - 0.02) * length),
                    (x1 * length + 0.005, (base + 0.01) * length),
                    (x0 * length + 0.012, (base + tall_) * length),
                ],
                0.003,
            )
        )
    whole = turned_by(join(*[turn_flat(b) if n else b for n, b in enumerate(bits)]), roll, "X")
    return move(turned_by(whole, way), at)


def turn_flat(bm):
    """What a prism drew in X and Z, laid in X and Y."""
    return turned_by(bm, -90.0, "X")


def chips(count, x, y, z, seed, size=0.016):
    """Broken ice strewn over a box: sharp lumps, no two alike."""
    rng, lumps = random.Random(seed), []
    for _ in range(count):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
        by = [size * rng.uniform(0.6, 1.3) for _ in range(3)]
        for vert in bm.verts:
            vert.co = Vector(
                (vert.co.x * by[0], vert.co.y * by[1], vert.co.z * by[2] * 0.8)
            ) * rng.uniform(0.75, 1.15)
        turned_by(bm, rng.uniform(0, 180), "Z")
        turned_by(bm, rng.uniform(-40, 40), "X")
        lumps.append(
            move(bm, (rng.uniform(-x, x), rng.uniform(-y, y), z + rng.uniform(-0.004, 0.006)))
        )
    return join(*lumps)


def fish_boxes(at):
    """Three fish boxes stacked askew, the top one full of cod on broken ice."""
    owner = part("fish_boxes", at)
    size, deal, nails = (0.7, 0.4, 0.2), [], []
    for level, (askew, shift) in enumerate(((1.5, 0.0), (-3.0, 0.02), (4.0, -0.01))):
        for bits, one in zip((deal, nails), deal_box(size)):
            bits.append(move(turned_by(one, askew), (shift, -0.235, level * 0.202)))
    mesh(owner, "Tread", join(*deal), 30.0)
    mesh(owner, "Iron", join(*nails), 40.0)
    rng = random.Random(7)
    catch = []
    for k in range(10):
        length = rng.uniform(0.34, 0.42)
        way = rng.uniform(-13.0, 13.0) + (180.0 if k % 3 == 1 else 0.0)
        middle = Vector(
            (
                -0.16 + 0.08 * (k % 5) + rng.uniform(-0.03, 0.03),
                -0.235 + (-0.125, 0.0, 0.12)[k % 3] + rng.uniform(-0.02, 0.02),
                0.548 + 0.013 * (k // 3),
            )
        )
        ahead = Matrix.Rotation(math.radians(way), 3, "Z") @ Vector((0.5 * length, 0.0, 0.0))
        catch.append(fish(length, middle - ahead, way, rng.uniform(-14.0, 14.0)))
    mesh(owner, "Bright", join(*catch), 50.0)
    bed = slab(-0.33, 0.33, -0.18, 0.18, 0.0, 0.1)
    ice = [bed, chips(90, 0.31, 0.165, 0.1, 4), chips(30, 0.28, 0.15, 0.155, 9, 0.011)]
    mesh(owner, "Ice", move(turned_by(join(*ice), 4.0), (-0.01, -0.235, 0.43)), 25.0)


def luggage(at):
    """A cabin trunk bound in ash and brass, a strapped suitcase on it, a hat box over that."""
    owner = part("luggage", at)
    x, y0, y1, low, lid, top = 0.48, -0.5, -0.02, 0.0075, 0.372, 0.5
    hide = [
        slab(-x, x, y0, y1, low, lid - 0.002, 0.012, 2),
        slab(-x, x, y0, y1, lid + 0.002, top, 0.012, 2),
    ]
    ash, brass, iron = [], [], []
    for z in (0.12, 0.25, 0.43):
        ash.append(
            slab(-x - 0.007, x + 0.007, y0 - 0.008, y0 + 0.002, z - 0.019, z + 0.019, 0.004, 2)
        )
        ash += [
            slab(
                *sorted((side * (x - 0.002), side * (x + 0.007))),
                y0 + 0.001,
                y1,
                z - 0.019,
                z + 0.019,
                0.004,
                2,
            )
            for side in (-1, 1)
        ]
    for bx in (-0.3, 0.0, 0.3):
        ash.append(slab(bx - 0.021, bx + 0.021, y0 + 0.002, y1, top - 0.002, top + 0.007, 0.004, 2))
        for z in (0.12, 0.25, 0.43):
            brass += [rivet((bx, y0 - 0.0078, z), 0.0062)]
        brass += [rivet((bx, y0 + d, top + 0.0068), 0.0062, "Z") for d in (0.035, 0.24, 0.445)]
    # Brass angles along its edges, capped at every corner, studded.
    for side in (-1, 1):
        a = side * x
        for z0, z1 in ((low, lid - 0.004), (lid + 0.004, top)):
            brass.append(
                slab(
                    *sorted((a - side * 0.024, a + side * 0.0025)),
                    y0 - 0.0025,
                    y0 + 0.024,
                    z0,
                    z1,
                    0.0025,
                )
            )
        for z in (low, top):
            brass.append(
                slab(
                    -x + 0.05,
                    x - 0.05,
                    y0 - 0.0025,
                    y0 + 0.022,
                    z - (0.0 if z == low else 0.022),
                    z + (0.022 if z == low else 0.0025),
                    0.0025,
                )
                if side > 0
                else slab(
                    -x + 0.05,
                    x - 0.05,
                    y1 - 0.022,
                    y1 + 0.002,
                    z - (0.0 if z == low else 0.022),
                    z + (0.022 if z == low else 0.0025),
                    0.0025,
                )
            )
            for y in (y0, y1):
                cap = 0.052
                sy = 1 if y == y0 else -1
                brass.append(
                    slab(
                        *sorted((a - side * cap, a + side * 0.006)),
                        *sorted((y + sy * cap, y - sy * 0.006)),
                        *((z - 0.006, z + cap) if z == low else (z - cap, z + 0.006)),
                        0.009,
                        3,
                    )
                )
        for k in range(5):
            brass.append(rivet((a - side * 0.012, y0 - 0.0023, 0.1 + 0.062 * k), 0.0042))
        # A leather handle at each end in its brass loops.
        grip = spline(
            [
                (a + side * 0.004, -0.345, 0.315),
                (a + side * 0.022, -0.32, 0.312),
                (a + side * 0.0235, -0.26, 0.309),
                (a + side * 0.022, -0.2, 0.312),
                (a + side * 0.004, -0.175, 0.315),
            ],
            3,
        )
        hide.append(swept(grip, [0.009] * len(grip), 8, 0.7))
        brass += [
            slab(*sorted((a, a + side * 0.0085)), y - 0.016, y + 0.016, 0.295, 0.335, 0.003)
            for y in (-0.345, -0.175)
        ]
    lock = prism(rounded(-0.04, -0.034, 0.04, 0.034, 0.012, 4), 0.007, "-Y", 0.0015, 1)
    brass.append(move(lock, (0.0, y0 - 0.0045, 0.338)))
    brass.append(slab(-0.017, 0.017, y0 - 0.011, y0 - 0.001, 0.352, 0.405, 0.003))
    iron.append(
        move(
            lathe([(0.0062, 0.0), (0.0062, 0.0012), (0.0, 0.0012)], 12, "-Y"),
            (0.0, y0 - 0.0078, 0.33),
        )
    )
    for side in (-0.235, 0.235):
        brass += [
            slab(side - 0.014, side + 0.014, y0 - 0.0065, y0, 0.34, 0.41, 0.002),
            move(cylinder(0.0055, 0.034, 10, "X", 0.001, -0.017), (side, y0 - 0.008, lid)),
        ]
    case, belts, buckles = suitcase(-0.33, 0.33, -0.165, 0.17, 0.0, 0.185)
    place = Matrix.Translation((-0.1, -0.258, top + 0.0085)) @ Matrix.Rotation(
        math.radians(7), 4, "Z"
    )
    hide.append(move(join(*case, *belts), matrix=place))
    brass.append(move(join(*buckles), matrix=place))
    mesh(owner, "Leather", join(*hide), 40.0)
    mesh(owner, "Tread", join(*ash), 35.0)
    # The hat box: a round of buckram, its lid over it, a cord round both to a loop on top.
    box_ = [
        (0.0, 0.0),
        (0.145, 0.0),
        (0.15, 0.004),
        (0.15, 0.152),
        (0.1555, 0.154),
        (0.157, 0.158),
        (0.157, 0.194),
        (0.152, 0.201),
        (0.142, 0.2035),
        (0.0, 0.2065),
    ]
    spot = (-0.08, -0.24, top + 0.0085 + 0.1895)
    mesh(owner, "Upholstery", move(lathe(box_, 40), spot), 40.0)
    for turn_ in (0.35, 0.35 + math.pi / 2):
        c, s = math.cos(turn_), math.sin(turn_)
        round_ = [
            (r * c, r * s, z)
            for r, z in (
                (-0.1515, 0.004),
                (-0.1525, 0.15),
                (-0.159, 0.158),
                (-0.159, 0.195),
                (-0.15, 0.2045),
                (0.0, 0.2095),
                (0.15, 0.2045),
                (0.159, 0.195),
                (0.159, 0.158),
                (0.1525, 0.15),
                (0.1515, 0.004),
            )
        ]
        iron.append(move(swept(round_, [0.0085] * len(round_), 6, 0.25), spot))
    brass.append(
        move(
            moulded(
                -0.02,
                0.02,
                -0.015,
                0.015,
                ((0.0, 0.0), (0.0, 0.003), (0.005, 0.003), (0.005, 0.0)),
                0.0,
            ),
            matrix=Matrix.Translation(Vector(spot) + Vector((0.0, 0.0, 0.2105)))
            @ Matrix.Rotation(-math.pi / 2, 4, "X"),
        )
    )
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)


def chair_frame(width=0.56):
    """A deck chair folded flat in the plane Y = 0, its foot at Z = 0: two frames, their slats, the arms
    laid along them; (wood, brass)."""
    half, wood, brass = width / 2, [], []
    for side in (-1, 1):
        x = side * half
        post = [
            (x - 0.014, 0.0),
            (x + 0.014, 0.0),
            (x + 0.014, 1.02),
            (x + 0.013, 1.1),
            (x + 0.006, 1.118),
            (x - 0.006, 1.118),
            (x - 0.013, 1.1),
            (x - 0.014, 1.02),
        ]
        wood.append(prism(post, 0.034, "-Y", 0.004, 1))
        inner = x * 0.88
        wood.append(slab(inner - 0.012, inner + 0.012, -0.051, -0.021, 0.05, 0.98, 0.004))
        arm = [
            (x * 0.965 - 0.022, 0.48),
            (x * 0.965 + 0.022, 0.48),
            (x * 0.965 + 0.026, 0.56),
            (x * 0.965 + 0.019, 0.8),
            (x * 0.965 + 0.021, 0.96),
            (x * 0.965 + 0.01, 0.985),
            (x * 0.965 - 0.01, 0.985),
            (x * 0.965 - 0.021, 0.96),
            (x * 0.965 - 0.019, 0.8),
            (x * 0.965 - 0.026, 0.56),
        ]
        wood.append(move(prism(arm, 0.016, "-Y", 0.004, 1), (0.0, 0.0255, 0.0)))
        for z in (0.5, 0.93):
            brass.append(move(cylinder(0.0075, 0.008, 10, "-Y", 0.002), (x, -0.017, z)))
    for z, high in ((0.13, 0.04), (0.47, 0.035)):
        wood.append(slab(-half + 0.012, half - 0.012, -0.011, 0.011, z, z + high, 0.004))
    crest = [
        (-half, 1.03),
        (half, 1.03),
        (half, 1.078),
        (half * 0.5, 1.103),
        (0.0, 1.112),
        (-half * 0.5, 1.103),
        (-half, 1.078),
    ]
    wood.append(prism(crest, 0.022, "-Y", 0.004, 1))
    for k in range(7):
        x = -half * 0.78 + half * 0.26 * k
        wood.append(slab(x - 0.026, x + 0.026, -0.0085, 0.0035, 0.495, 1.035, 0.002))
    for k in range(6):
        z = 0.09 + 0.066 * k
        wood.append(slab(-half * 0.92, half * 0.92, -0.062, -0.05, z, z + 0.05, 0.002))
    return join(*wood), join(*brass)


def folded_chairs(at):
    """Three deck chairs folded and leant on the wall."""
    owner = part("folded_chairs", at)
    wood, brass = [], []
    for k, aside in enumerate((0.0, 0.025, -0.02)):
        for bits, one in zip((wood, brass), chair_frame()):
            bits.append(move(turned_by(one, -8.0, "X"), (aside, -0.293 + 0.06 * k, 0.0)))
    mesh(owner, "Wood", join(*wood), 35.0)
    mesh(owner, "Brass", join(*brass), 40.0)


def bar(points, wide, high, ease=0.004):
    """A sawn bar bent along a line in X and Z, so wide across Y: its edges eased."""
    points, rows = [Vector(p) for p in points], []
    for index, point in enumerate(points):
        ahead = (points[min(index + 1, len(points) - 1)] - points[max(index - 1, 0)]).normalized()
        up = Vector((-ahead.z, 0.0, ahead.x))
        line = rounded(-wide / 2, -high / 2, wide / 2, high / 2, ease, 2)
        rows.append([point + Vector((0.0, a, 0.0)) + up * b for a, b in line])
    return loft(rows)


def steamer_chair(at):
    """A steamer chair set along the wall, its head toward +X, its foot rest toward -X: bent frames,
    slats, broad arms, brass pivots, a fringed rug thrown over its foot."""
    owner = part("steamer_chair", at)
    y0, y1 = -0.56, -0.04
    wood, brass = [], []
    for y, side in ((y0 + 0.02, -1), (y1 - 0.02, 1)):
        back = spline(
            [
                (-0.2, y, 0.34),
                (0.05, y, 0.322),
                (0.29, y, 0.312),
                (0.4, y, 0.37),
                (0.56, y, 0.6),
                (0.735, y, 0.85),
            ],
            3,
        )
        wood.append(bar(back, 0.026, 0.036))
        wood.append(
            bar(
                spline(
                    [
                        (-0.18, y + side * -0.028, 0.345),
                        (-0.42, y + side * -0.028, 0.302),
                        (-0.735, y + side * -0.028, 0.205),
                    ],
                    3,
                ),
                0.022,
                0.032,
            )
        )
        wood.append(
            bar([(-0.165, y + side * 0.002, 0.36), (0.42, y + side * 0.002, 0.006)], 0.026, 0.032)
        )
        wood.append(
            bar([(0.38, y - side * 0.028, 0.345), (-0.3, y - side * 0.028, 0.006)], 0.024, 0.032)
        )
        wood.append(
            bar([(-0.69, y - side * 0.002, 0.215), (-0.66, y - side * 0.002, 0.006)], 0.022, 0.028)
        )
        # The arm: broad at its hand, drawn in behind, lifted on a turned post.
        arm = [
            (-0.15, -0.034),
            (-0.105, -0.044),
            (0.0, -0.045),
            (0.2, -0.032),
            (0.46, -0.028),
            (0.5, -0.02),
            (0.5, 0.02),
            (0.46, 0.028),
            (0.2, 0.032),
            (0.0, 0.045),
            (-0.105, 0.044),
            (-0.15, 0.034),
        ]
        arm = [(a, max(-0.024 - 0.02, b)) for a, b in arm]
        wood.append(move(prism(arm, 0.02, "Z", 0.006, 2), (0.0, y, 0.562)))
        post = [
            (0.013, 0.33),
            (0.013, 0.36),
            (0.0165, 0.372),
            (0.0125, 0.384),
            (0.0155, 0.44),
            (0.0115, 0.5),
            (0.016, 0.514),
            (0.0125, 0.526),
            (0.0125, 0.555),
        ]
        wood.append(move(lathe(post, 12), (-0.05, y, 0.0)))
        for x, z in ((0.115, 0.183), (-0.18, 0.345), (0.36, 0.335), (0.5, 0.555)):
            brass.append(
                move(
                    lathe(
                        [(0.0125, 0.0), (0.0125, 0.003), (0.0085, 0.0055), (0.0, 0.007)],
                        14,
                        "-Y" if side < 0 else "Y",
                    ),
                    (x, y + side * 0.0145, z),
                )
            )
    for x, z in ((-0.29, 0.035), (0.375, 0.035), (-0.664, 0.05)):
        wood.append(
            move(
                cylinder(0.011, y1 - y0 - 0.05, 12, "Y", 0.0, -(y1 - y0 - 0.05) / 2),
                (x, (y0 + y1) / 2, z),
            )
        )
    for k in range(8):
        share = k / 7
        x, z = -0.17 + 0.44 * share, 0.3595 - 0.029 * share
        wood.append(
            move(
                turned_by(
                    slab(-0.025, 0.025, y0 + 0.004, y1 - 0.004, -0.005, 0.007, 0.003), 3.8, "Y"
                ),
                (x, 0.0, z),
            )
        )
    for k in range(8):
        share = k / 7
        x, z = -0.235 - 0.465 * share, 0.3565 - 0.045 * share - 0.079 * share**1.4
        wood.append(
            move(
                turned_by(
                    slab(-0.022, 0.022, y0 + 0.03, y1 - 0.03, -0.004, 0.007, 0.003),
                    -(8.0 + 10.0 * share),
                    "Y",
                ),
                (x, 0.0, z),
            )
        )
    # Its back: seven slats up between two rails, bowed to the back that lies on them.
    for k in range(7):
        y = y0 + 0.077 + 0.061 * k
        dish = -0.012 * math.cos((k - 3) / 3.0 * 1.2)
        slat = [
            (0.368 + a, y, 0.355 + b)
            for a, b in (
                (0.0, 0.0),
                (0.05, 0.07),
                (0.1, 0.143),
                (0.19, 0.27),
                (0.27, 0.384),
                (0.33, 0.468),
            )
        ]
        wood.append(bar([(x - dish, yy, z + dish * 0.4) for x, yy, z in slat], 0.05, 0.01, 0.003))
    for x, z in ((0.37, 0.348), (0.712, 0.836)):
        wood.append(bar([(x - 0.011, 0.0, z - 0.0165), (x + 0.012, 0.0, z + 0.0165)], 0.5, 0.022))
        move(wood[-1], (0.0, (y0 + y1) / 2, 0.0))
    mesh(owner, "Wood", join(*wood), 35.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    # The rug: over its foot, down its outer side in folds, the fringe at its hem.
    cloth, columns = [], 26
    path = [
        (-0.035, 0.0),
        (-0.12, 0.003),
        (-0.22, 0.004),
        (-0.34, 0.003),
        (-0.46, 0.003),
        (-0.545, 0.001),
        (-0.577, -0.012),
        (-0.584, -0.05),
        (-0.586, -0.1),
        (-0.588, -0.155),
        (-0.59, -0.2),
    ]
    for k in range(columns + 1):
        share = k / columns
        x = -0.6 + 0.6 * share
        lie = 0.378 - (
            0.0
            if x > -0.235
            else 0.045 * ((-0.235 - x) / 0.465) + 0.079 * ((-0.235 - x) / 0.465) ** 1.4
        )
        row = []
        for index, (y, z) in enumerate(path):
            hung = max(0.0, (index - 5) / 5.0)
            fold = math.sin(share * 21.0 + 0.8 * math.sin(share * 9.0))
            row.append(
                (
                    x + 0.012 * hung * math.sin(share * 17.0),
                    max(-0.6035, y - 0.0125 * hung * fold - 0.004 * hung),
                    lie
                    + z
                    + 0.0035 * (1.0 - hung) * math.sin(share * 14.0 + index * 1.1)
                    + 0.012 * hung * math.sin(5.0 * share),
                )
            )
        cloth.append(row)
    rug = bmesh.new()
    top = [[rug.verts.new(p) for p in row] for row in cloth]
    for near, far in zip(top, top[1:]):
        for a in range(len(path) - 1):
            rug.faces.new((near[a], near[a + 1], far[a + 1], far[a]))
    faced(
        rug,
        lambda face: Vector(
            (
                0.0,
                -0.35 if face.calc_center_median().y < -0.56 else 0.0,
                1.0 if face.calc_center_median().y > -0.57 else 0.0,
            )
        ),
    )
    bmesh.ops.solidify(rug, geom=rug.faces[:], thickness=0.007)
    bits = [rug]
    for k in range(0, 2 * columns):
        near, far = cloth[k // 2][-1], cloth[k // 2 + 1][-1]
        root = Vector(near).lerp(Vector(far), 0.5 * (k % 2) + 0.25)
        bits.append(
            tube(
                [
                    root + Vector((0.0, 0.003, 0.004)),
                    root + Vector((0.002 * math.sin(k * 2.1), 0.0025, -0.024)),
                ],
                0.0026,
                4,
            )
        )
    mesh(owner, "Upholstery", join(*bits), 60.0)


def mop_bucket(at):
    """A galvanised pail with its rolled rim and its bail, a swab leant in it on a long pole."""
    owner = part("mop_bucket", at)
    pail = [
        (0.0, 0.016),
        (0.098, 0.016),
        (0.1, 0.0),
        (0.104, 0.0),
        (0.1055, 0.012),
        (0.1085, 0.03),
        (0.1075, 0.034),
        (0.1235, 0.13),
        (0.1262, 0.132),
        (0.1275, 0.14),
        (0.1262, 0.146),
        (0.1405, 0.258),
    ]
    pail += [
        (0.1452, 0.2605),
        (0.1468, 0.2655),
        (0.1445, 0.2705),
        (0.1395, 0.2705),
        (0.1375, 0.266),
        (0.1045, 0.036),
        (0.0, 0.032),
    ]
    iron = [lathe(pail, 36)]
    for side in (-1, 1):
        iron.append(slab(*sorted((side * 0.1365, side * 0.1475)), -0.02, 0.02, 0.215, 0.258, 0.003))
        iron.append(
            move(
                lathe(
                    [(0.0125, 0.0), (0.0125, 0.003), (0.006, 0.005), (0.0, 0.006)],
                    12,
                    "X" if side > 0 else "-X",
                ),
                (side * 0.146, 0.0, 0.238),
            )
        )
    bail = [
        (0.1475 * math.cos(a), 0.142 * math.sin(a), 0.238 + 0.05 * math.sin(a))
        for a in (math.pi * k / 18 for k in range(19))
    ]
    iron.append(tube(bail, 0.0036, 7))
    mesh(owner, "Iron", move(join(*iron), (-0.1, -0.166, 0.0)), 40.0)
    wood = [
        swept(
            [
                (0.15, -0.2, 0.115),
                (0.1545, -0.161, 0.38),
                (0.16, -0.11, 0.72),
                (0.166, -0.0555, 1.09),
                (0.1695, -0.0235, 1.305),
                (0.17, -0.0195, 1.326),
                (0.17, -0.019, 1.332),
            ],
            [0.0145, 0.014, 0.0135, 0.0135, 0.0145, 0.012, 0.005],
            14,
        )
    ]
    grip = [(-0.1 + 0.052 * t, -0.166 + 0.142, 0.288) for t in (-1.0, -0.8, 0.0, 0.8, 1.0)]
    wood.append(swept(grip, [0.0075, 0.0105, 0.0115, 0.0105, 0.0075], 12))
    mesh(owner, "Tread", join(*wood), 40.0)
    rng, yarn = random.Random(3), []
    for k in range(34):
        a, tier = 2.39996 * k, k % 3
        r = (0.055, 0.082, 0.104)[tier] * rng.uniform(0.85, 1.08)
        c, s = math.cos(a), math.sin(a)
        if -0.2 + r * s > -0.03:
            r = 0.05
        line = spline(
            [
                (0.1505 + 0.008 * c, -0.196 + 0.008 * s, 0.185),
                (0.15 + 0.034 * c, -0.2 + 0.034 * s, 0.152 - 0.01 * tier),
                (0.15 + r * 0.72 * c, -0.2 + r * 0.72 * s, 0.075 - 0.014 * tier),
                (0.15 + r * c, -0.2 + r * s, 0.0165),
                (
                    0.15 + (r + 0.02) * math.cos(a + 0.2),
                    -0.2 + (r + 0.02) * math.sin(a + 0.2),
                    0.0095,
                ),
            ],
            2,
        )
        yarn.append(
            swept(
                [Vector((min(v.x, 0.237), max(v.y, -0.306), max(v.z, 0.0095))) for v in line],
                [0.0085, 0.0095, 0.0098, 0.0098, 0.0095, 0.0095, 0.0092, 0.0088, 0.007],
                6,
            )
        )
    yarn.append(
        move(
            lathe(
                [(0.0, -0.022), (0.026, -0.018), (0.03, 0.0), (0.026, 0.018), (0.0165, 0.026)], 14
            ),
            (0.1515, -0.193, 0.172),
        )
    )
    mesh(owner, "Linen", join(*yarn), 60.0)


def heap(x, y):
    """The net's heap: its height over the deck at a place in it, x and y each from -1 to 1 at its foot."""
    r = math.hypot(x, y)
    if r >= 1.0:
        return 0.0
    dome = (1.0 - r**2.4) ** 0.62
    folds = (
        0.12 * math.sin(7.0 * x + 3.0 * y)
        + 0.09 * math.sin(11.0 * y - 5.0 * x + 1.7)
        + 0.07 * math.sin(13.0 * x + 1.0)
    )
    return 0.325 * dome * (0.88 + folds) + 0.012


def trawl_net(at):
    """A trawl flaked down in a heap: its folds, its meshes over them, its headline and its floats, a coil
    of warp on it."""
    owner = part("trawl_net", at)
    wide, deep, middle = 0.745, 0.245, -0.29
    rings, sides, rows = 12, 44, []
    for step in range(rings, -1, -1):
        share = max(0.002, step / rings)
        row = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            edge = 1.0 + 0.05 * math.sin(5 * a + 1.0) + 0.035 * math.sin(9 * a)
            x, y = share * math.cos(a), share * math.sin(a)
            row.append(
                (
                    x * wide * edge,
                    middle + y * deep * edge,
                    heap(x, y) - 0.006 if step < rings else 0.0,
                )
            )
        rows.append(row)
    mesh(owner, "Dark", loft(rows, first=False), 60.0)
    net = []
    # The meshes: twine wound both ways up the heap from its foot, a finger over it.
    for hand in (-1.0, 1.0):
        for k in range(40):
            line = []
            for step in range(13):
                share = 1.0 - 0.9 * step / 12
                a = 2 * math.pi * k / 40 + hand * 1.5 * (step / 12)
                edge = 1.0 + 0.05 * math.sin(5 * a + 1.0) + 0.035 * math.sin(9 * a)
                x, y = share * math.cos(a), share * math.sin(a)
                line.append((x * wide * edge, middle + y * deep * edge, heap(x, y) + 0.002))
            net.append(tube(line, 0.0046, 3, caps=False))
    for x0, y0, x1, y1, girth in (
        (-0.62, -0.42, 0.1, -0.52, 0.026),
        (0.02, -0.53, 0.66, -0.36, 0.024),
        (-0.5, -0.17, 0.42, -0.1, 0.027),
    ):
        # Rolls of it bunched along the heap's foot.
        roll = []
        for step in range(9):
            t = step / 8
            x, y = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t + 0.02 * math.sin(5.0 * t)
            roll.append(
                Vector((x, y, max(heap(x / wide, (y - middle) / deep), 0.0) * 0.8 + girth * 0.9))
            )
        roll = spline(roll, 2)
        net.append(
            swept(
                roll,
                [
                    girth
                    * (0.55 + 0.45 * math.sin(math.pi * k / (len(roll) - 1)) ** 0.5)
                    * (1.0 + 0.12 * math.sin(k * 2.3))
                    for k in range(len(roll))
                ],
                9,
            )
        )
    mesh(owner, "Baize", join(*net), 50.0)
    head = spline(
        [Vector((-0.64 + 0.1 * k, -0.435 + 0.09 * math.sin(k * 0.62), 0.0)) for k in range(14)], 2
    )
    head = [Vector((v.x, v.y, heap(v.x / wide, (v.y - middle) / deep) + 0.013)) for v in head]
    warp = [strand(head, 0.0115, 9.0, 6)]
    for turn_ in range(3):
        coil = []
        for k in range(25):
            a = 2 * math.pi * k / 24
            r = 0.098 + 0.012 * turn_
            x, y = 0.02 + r * math.cos(a), middle + 0.02 + r * 0.86 * math.sin(a)
            coil.append(
                (x, y, heap(0.02, 0.05) + 0.004 + 0.017 * turn_ + 0.007 * math.sin(2 * a + turn_))
            )
        warp.append(strand(coil, 0.0105, 9.0, 6))
    floats = []
    for index in (2, 7, 12, 17, 22):
        spot = head[index] + Vector((0.0, -0.028, 0.05))
        ball = [
            (0.0, -0.066),
            (0.014, -0.066),
            (0.03, -0.0595),
            (0.0485, -0.0455),
            (0.0625, -0.0225),
            (0.0665, 0.0),
            (0.0625, 0.0225),
            (0.0485, 0.0455),
            (0.03, 0.0595),
            (0.014, 0.066),
            (0.0, 0.066),
        ]
        floats.append(move(turned_by(lathe(ball, 22, "X"), 20.0 * math.sin(index)), spot))
        hold = [
            spot + Vector((0.0, 0.0685 * math.cos(a), 0.0685 * math.sin(a)))
            for a in (2 * math.pi * k / 18 for k in range(18))
        ]
        warp.append(tube(hold, 0.0032, 5, closed=True))
    mesh(owner, "Celadon", join(*floats), 50.0)
    mesh(owner, "Hemp", join(*warp), 60.0)


def sack(size, at, lean, seed):
    """A full coal sack on its side: its foot squared to two ears, its middle slumped, its neck gathered
    into its tie and flared beyond it; (sacking, twine)."""
    rng = random.Random(seed)
    phase = [rng.uniform(0.0, 6.28) for _ in range(5)]
    long, wide, high = size
    sides, rows = 26, []
    stations = (
        (-0.5, 0.02, 0.05),
        (-0.495, 0.55, 0.3),
        (-0.475, 0.82, 0.52),
        (-0.43, 0.92, 0.74),
        (-0.34, 0.97, 0.9),
        (-0.22, 1.0, 0.98),
        (-0.08, 0.99, 1.0),
        (0.06, 0.96, 0.98),
        (0.18, 0.9, 0.93),
        (0.27, 0.78, 0.82),
        (0.335, 0.58, 0.64),
        (0.375, 0.36, 0.44),
        (0.4, 0.2, 0.27),
        (0.412, 0.17, 0.235),
        (0.43, 0.23, 0.31),
        (0.46, 0.32, 0.38),
        (0.49, 0.36, 0.4),
        (0.5, 0.3, 0.34),
    )
    for share, across, tall_ in stations:
        neck = max(0.0, (share - 0.2) / 0.2)
        line = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            c, s = math.cos(a), math.sin(a)
            y = across * wide / 2 * math.copysign(abs(c) ** 0.78, c)
            z = tall_ * high / 2 * math.copysign(abs(s) ** (0.72 if s > 0 else 0.42), s)
            crease = 0.0045 * math.sin(4 * a + 13.0 * share + phase[0]) + 0.003 * math.sin(
                7 * a - 21.0 * share + phase[1]
            )
            gather = 0.09 * min(1.0, neck) * math.cos(9 * a + phase[2])
            lump = 1.0 + (crease / 0.1 + gather) * (1.0 if s > -0.4 else 0.35)
            # Its coal bears on its own weight: slumped to the deck, the neck lifted off it.
            sit = high * (0.5 * (0.97 - tall_) * -0.86 + 0.16 * max(0.0, neck - 0.3))
            line.append((share * long, y * lump, z * lump + sit))
        rows.append(line)
    bag = [loft(rows)]
    for hand in (-1, 1):
        ear = spline(
            [
                (-0.462 * long, hand * wide * 0.36, -high * 0.26),
                (-0.49 * long, hand * wide * 0.43, -high * 0.25),
                (-0.512 * long, hand * wide * 0.475, -high * 0.235),
            ],
            2,
        )
        bag.append(swept(ear, [0.03, 0.026, 0.021, 0.0165, 0.006], 8, 0.75))
    # Its seam up the end it lies from, whipped over.
    ties = []
    ring_ = rows[13]
    for lift in (-0.0055, 0.0045):
        ties.append(
            tube(
                [
                    (p[0] + lift, p[1] * 1.13, (p[2] - ring_[0][2]) * 1.12 + ring_[0][2])
                    for p in ring_[::2]
                ],
                0.0042,
                5,
                closed=True,
            )
        )
    end = Vector(ring_[7])
    ties.append(
        swept(
            spline(
                [
                    end,
                    end + Vector((0.012, 0.004, 0.02)),
                    end + Vector((0.035, -0.006, 0.012)),
                    end + Vector((0.05, -0.012, -0.012)),
                ],
                2,
            ),
            [0.0038] * 7,
            5,
        )
    )
    low = min(p[2] for row in rows for p in row)
    place = Matrix.Translation((at[0], at[1], at[2] - low)) @ Matrix.Rotation(
        math.radians(lean), 4, "Z"
    )
    return move(join(*bag), matrix=place), move(join(*ties), matrix=place)


def coal_sacks(at):
    """Three sacks of coal slumped on one another, a few lumps fallen from them."""
    owner = part("coal_sacks", at)
    pile = [
        sack((0.62, 0.4, 0.27), (-0.23, -0.262, 0.0), 184.0, 1),
        sack((0.6, 0.4, 0.26), (0.31, -0.25, 0.0), 5.0, 2),
        sack((0.62, 0.37, 0.25), (0.02, -0.245, 0.225), 9.0, 3),
    ]
    mesh(owner, "Hemp", join(*[bits for one in pile for bits in one]), 60.0)
    rng, lumps = random.Random(5), []
    for x, y, r in (
        (0.05, -0.415, 0.026),
        (0.11, -0.445, 0.019),
        (0.0, -0.45, 0.016),
        (0.075, -0.452, 0.012),
        (0.035, -0.035, 0.024),
    ):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=r)
        for vert in bm.verts:
            vert.co *= rng.uniform(0.75, 1.15)
            vert.co.z *= 0.8
        lumps.append(move(bm, (x, y, r * 0.72)))
    mesh(owner, "Coal", join(*lumps), 20.0)


def creel(lift, askew):
    """A lobster creel: a slatted base, three bows, laths along them, its netting, the eye let into its
    side, its stone in it; (deal, twine)."""
    half, rise, r = 0.28, 0.13, 0.188
    deal, twine = [], []
    for y in (-0.165, -0.055, 0.055, 0.165):
        deal.append(slab(-0.3, 0.3, y - 0.026, y + 0.026, 0.018, 0.031, 0.003))
    for x in (-0.27, 0.0, 0.27):
        deal.append(slab(x - 0.018, x + 0.018, -0.196, 0.196, 0.0, 0.019, 0.003))
        bow = (
            [(x, -r, 0.02), (x, -r, 0.075)]
            + [
                (x, -r * math.cos(a), rise + r * math.sin(a))
                for a in (math.pi * k / 14 for k in range(15))
            ]
            + [(x, r, 0.075), (x, r, 0.02)]
        )
        deal.append(tube(bow, 0.0098, 8))
    for a in (0.0, 0.62, 1.2, math.pi / 2 + 0.37, math.pi - 0.62, math.pi):
        spot = Matrix.Translation(
            (0.0, -(r + 0.009) * math.cos(a), rise + (r + 0.009) * math.sin(a))
        ) @ Matrix.Rotation(a - math.pi / 2, 4, "X")
        deal.append(move(slab(-0.3, 0.3, -0.013, 0.013, -0.0045, 0.0045, 0.002), matrix=spot))
    deal += [slab(-0.13, -0.02, 0.02, 0.12, 0.031, 0.062, 0.014, 2)]

    def skin(x, a):
        """The netting's place: x along it, a round it from its near foot (0) to its far one (1)."""
        way = (r + 0.0015) * a * (math.pi + 0.6) - 0.3 * r
        if way < 0.0:
            return (x, -(r - 0.004), rise + way)
        angle = way / (r + 0.0015)
        if angle > math.pi:
            return (x, r - 0.004, rise - (angle - math.pi) * r)
        return (x, -(r - 0.004) * math.cos(angle), rise + (r - 0.004) * math.sin(angle))

    strands_, steps = 17, 11
    for hand in (-1, 1):
        for k in range(-6, strands_):
            line = []
            for step in range(steps + 1):
                a = step / steps
                x = -half + (k + a * 6.0 + 0.0) * 2 * half / (strands_ - 1)
                if hand < 0:
                    x = -x
                if abs(x) <= half + 1e-6:
                    line.append(skin(x, a))
            if len(line) >= 2:
                twine.append(tube(line, 0.0024, 3, caps=False))
    for side in (-1, 1):
        # Its ends netted, and at one the eye: a ring in a funnel of twine.
        eye = (
            Vector((side * (half - 0.085), 0.0, 0.17))
            if side < 0
            else Vector((side * (half - 0.01), 0.0, 0.15))
        )
        around = [
            (side * 0.27, -r * math.cos(a), rise + r * math.sin(a))
            for a in (math.pi * k / 10 for k in range(11))
        ]
        around += [(side * 0.27, y, 0.032) for y in (0.14, 0.07, 0.0, -0.07, -0.14)]
        loop_ = 0.05 if side < 0 else 0.012
        rims = [
            [
                eye
                + (Vector(p) - eye).normalized() * loop_ * Vector((0.0, 1.0, 1.0)).length / 1.414
                for p in around
            ]
        ]
        for index, p in enumerate(around):
            twine.append(tube([p, rims[0][index]], 0.0024, 3, caps=False))
        for share in (0.36, 0.68):
            twine.append(
                tube(
                    [Vector(p).lerp(q, share) for p, q in zip(around, rims[0])],
                    0.0024,
                    3,
                    closed=True,
                )
            )
        twine.append(tube(rims[0], 0.0045 if side < 0 else 0.003, 5, closed=True))
    place = Matrix.Translation((0.0, -0.215, lift)) @ Matrix.Rotation(math.radians(askew), 4, "Z")
    return move(join(*deal), matrix=place), move(join(*twine), matrix=place)


def creels(at):
    """Two lobster creels, one on the other, a coil of line on the upper one."""
    owner = part("creels", at)
    low, low_net = creel(0.0, 2.0)
    high, high_net = creel(0.334, -5.0)
    mesh(owner, "Tread", join(low, high), 40.0)
    mesh(owner, "Baize", join(low_net, high_net), 60.0)
    line = []
    for turn_ in range(3):
        for k in range(18):
            a = 2 * math.pi * k / 18
            y = -0.215 + (0.066 + 0.008 * turn_) * math.sin(a)
            line.append(
                (
                    0.12 + (0.088 + 0.008 * turn_) * math.cos(a),
                    y,
                    0.334
                    + 0.13
                    + math.sqrt(max(0.0, 0.198**2 - (y + 0.215) ** 2))
                    - 0.003
                    + 0.0105 * turn_,
                )
            )
    mesh(owner, "Hemp", strand(line, 0.0075, 9.0, 6), 60.0)


def rope_hank(at):
    """A line coiled on its iron pin, its last turns taken round the hank and hove over the pin."""
    owner = part("rope_hank", at)
    pin = [
        lathe(
            [
                (0.0, 0.0),
                (0.03, 0.0),
                (0.03, 0.005),
                (0.022, 0.009),
                (0.0135, 0.011),
                (0.0135, 0.085),
                (0.017, 0.089),
                (0.0185, 0.095),
                (0.0155, 0.1),
                (0.0, 0.102),
            ],
            18,
            "-Y",
        )
    ]
    pin += [rivet((x, -0.0045, 0.0), 0.0045) for x in (-0.0225, 0.0225)]
    mesh(owner, "Iron", join(*pin), 40.0)
    loops = []
    for k in range(7):
        wide, long_ = 0.082 + 0.0125 * k, 0.56 + 0.025 * ((k * 5) % 7)
        y = -0.021 - 0.0098 * ((k * 3) % 7)
        points = []
        for step in range(28):
            a = 2 * math.pi * step / 28
            fall = (1 - math.cos(a)) / 2
            points.append(
                (
                    wide * math.sin(a) * (0.82 + 0.45 * fall) * (1.0 + 0.06 * math.sin(3 * a + k)),
                    y - 0.004 * math.sin(2 * a + k),
                    0.0245 - fall * long_ - 0.006 * math.sin(k),
                )
            )
        loops.append(strand([*points, points[0]], 0.0102, 12.0, 6))
    turns = []
    for k in range(4 * 14 + 1):
        a = 2 * math.pi * k / 14
        turns.append((0.058 * math.cos(a), -0.05 + 0.041 * math.sin(a), -0.118 - 0.0205 * k / 14))
    turns += [
        (0.052, -0.078, -0.19),
        (0.034, -0.094, -0.13),
        (0.014, -0.092, -0.05),
        (0.0, -0.088, 0.018),
    ]
    loops.append(strand(turns, 0.0102, 12.0, 6))
    mesh(owner, "Hemp", join(*loops), 60.0)


def rope_fender(at):
    """A fender hung down her side: old rope hitched over in a pattern, a whipped eye, a frayed tail."""
    owner = part("rope_fender", at)
    middle, sides, rows = -0.1335, 32, []
    levels = 44
    for step in range(levels + 1):
        share = step / levels
        z = -0.47 - 0.655 * share
        round_ = 0.062 + 0.076 * math.sin(math.pi * min(1.0, 0.04 + 0.92 * share)) ** 0.42
        line = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            # The hitches: each tier's bights lie over the joints of the tier above.
            tier = step / 4.0
            hitch = (
                abs(math.sin(4 * a + math.pi / 2 * math.floor(tier))) ** 0.6
                * abs(math.sin(math.pi * tier)) ** 0.5
            )
            r = round_ + 0.0125 * hitch - 0.003
            line.append((min(0.15, max(-0.15, r * math.cos(a))), middle + r * math.sin(a), z))
        rows.append(line)
    hemp = [loft(rows)]
    for z, r in ((-0.468, 0.07), (-0.486, 0.079), (-1.108, 0.079), (-1.126, 0.07)):
        hemp.append(
            strand(
                [
                    (r * math.cos(a), middle + r * math.sin(a), z)
                    for a in (2 * math.pi * k / 20 for k in range(21))
                ],
                0.0125,
                9.0,
                6,
            )
        )
    tail = spline(
        [
            (0.0, 0.012, -0.003),
            (0.0, -0.028, -0.008),
            (0.0, -0.062, -0.06),
            (0.0, -0.105, -0.2),
            (0.0, -0.129, -0.33),
            (0.0, middle, -0.4),
        ],
        3,
    )
    hemp.append(strand(tail, 0.0145, 9.0, 9))
    eye = [
        (0.032 * math.cos(a), middle, -0.415 + 0.044 * math.sin(a))
        for a in (2 * math.pi * k / 18 for k in range(19))
    ]
    hemp.append(strand(eye, 0.0125, 9.0, 6))
    for lift in range(4):
        hemp.append(
            tube(
                [
                    (0.0185 * math.cos(a), -0.127 + 0.0185 * math.sin(a), -0.345 + 0.0075 * lift)
                    for a in (2 * math.pi * k / 12 for k in range(12))
                ],
                0.0042,
                5,
                closed=True,
            )
        )
    for k in range(14):
        a = 2 * math.pi * k / 14
        r = 0.02 + 0.026 * (k % 2)
        hemp.append(
            swept(
                [
                    (r * 0.6 * math.cos(a), middle + r * 0.6 * math.sin(a), -1.115),
                    (r * math.cos(a), middle + r * math.sin(a), -1.155),
                    (r * 1.5 * math.cos(a + 0.2), middle + r * 1.5 * math.sin(a + 0.2), -1.19),
                ],
                [0.0105, 0.0095, 0.004],
                5,
            )
        )
    mesh(owner, "Hemp", join(*hemp), 55.0)


def ensign_staff(at):
    """The ensign's staff: a tapered pole in a bolted brass shoe, its cleat, its halyard to the sheave
    in its truck."""
    owner = part("ensign_staff", at)
    pole = [
        (0.0, 0.012),
        (0.034, 0.012),
        (0.034, 0.4),
        (0.0315, 1.0),
        (0.0275, 1.7),
        (0.0215, 2.3),
        (0.018, 2.525),
        (0.0, 2.525),
    ]
    mesh(owner, "Wood", lathe(pole, 20), 40.0)
    shoe = [
        (0.0, 0.0),
        (0.07, 0.0),
        (0.07, 0.009),
        (0.066, 0.0125),
        (0.05, 0.0145),
        (0.0455, 0.022),
        (0.044, 0.036),
        (0.044, 0.142),
        (0.0475, 0.146),
        (0.0475, 0.157),
        (0.0445, 0.161),
        (0.034, 0.161),
    ]
    brass = [lathe(shoe, 28)]
    brass += [
        nut_on((0.0575 * math.cos(a), 0.0575 * math.sin(a), 0.0125), 0.0125, 0.0045)
        for a in (math.pi / 4 + math.pi / 2 * k for k in range(4))
    ]
    brass.append(
        lathe(
            [
                (0.0, 2.512),
                (0.0195, 2.512),
                (0.0235, 2.52),
                (0.0215, 2.53),
                (0.03, 2.54),
                (0.0395, 2.556),
                (0.0395, 2.568),
                (0.031, 2.584),
                (0.0165, 2.596),
                (0.0, 2.6),
            ],
            24,
        )
    )
    cleat = spline(
        [
            (-0.0, -0.0465, 0.77),
            (0.0, -0.0455, 0.8),
            (0.0, -0.043, 0.845),
            (0.0, -0.0455, 0.89),
            (0.0, -0.0465, 0.92),
        ],
        2,
    )
    brass.append(
        swept(cleat, [0.0025, 0.0045, 0.0058, 0.0068, 0.0072, 0.0068, 0.0058, 0.0045, 0.0025], 9)
    )
    brass.append(slab(-0.0085, 0.0085, -0.044, -0.03, 0.827, 0.863, 0.003))
    mesh(owner, "Brass", join(*brass), 40.0)
    line = [
        tube(
            [
                (side * 0.0045, -0.041, 0.86),
                (side * 0.0065, -0.035, 1.6),
                (side * 0.006, -0.0275, 2.3),
                (side * 0.0045, -0.034, 2.556),
            ],
            0.0022,
            4,
        )
        for side in (-1, 1)
    ]
    for k in range(3):
        line.append(
            tube(
                [
                    (-0.0095, -0.0525, 0.832 - 0.004 * k),
                    (0.0095, -0.0525, 0.858 + 0.004 * k),
                    (0.0095, -0.037, 0.858 + 0.004 * k),
                    (-0.0095, -0.037, 0.832 - 0.004 * k),
                ],
                0.0022,
                4,
                closed=True,
            )
        )
    mesh(owner, "Canvas", join(*line), 60.0)


def signal_mast(at):
    """A signal mast: a white pole stepped in its bolted shoe, a yard in its iron band, blocks and
    halyards on it, a lantern on its bracket, a brass truck."""
    owner = part("signal_mast", at)
    pole = [
        (0.0, 0.0),
        (0.075, 0.0),
        (0.0745, 0.4),
        (0.0715, 1.3),
        (0.0655, 2.2),
        (0.058, 2.9),
        (0.05, 3.4),
        (0.041, 3.9),
        (0.035, 4.205),
        (0.0, 4.205),
    ]
    yard = [
        (0.0, -1.3),
        (0.0165, -1.299),
        (0.02, -1.293),
        (0.022, -1.15),
        (0.029, -0.6),
        (0.0345, -0.15),
        (0.035, 0.0),
        (0.0345, 0.15),
        (0.029, 0.6),
        (0.022, 1.15),
        (0.02, 1.293),
        (0.0165, 1.299),
        (0.0, 1.3),
    ]
    shoe = [
        (0.0, 0.0),
        (0.146, 0.0),
        (0.146, 0.016),
        (0.14, 0.021),
        (0.104, 0.025),
        (0.093, 0.034),
        (0.09, 0.05),
        (0.09, 0.118),
        (0.096, 0.122),
        (0.096, 0.136),
        (0.09, 0.14),
        (0.074, 0.14),
    ]
    white = [lathe(pole, 24), move(lathe(yard, 16, "X"), (0.0, -0.098, 3.1)), lathe(shoe, 32)]
    white += [
        nut_on((0.12 * math.cos(a), 0.12 * math.sin(a), 0.0225), 0.024, 0.008)
        for a in (math.pi / 6 + math.pi / 3 * k for k in range(6))
    ]
    # Rungs up it to the yard, a foot each side by turns.
    for k in range(7):
        side = 1 if k % 2 else -1
        z = 0.62 + 0.33 * k
        rung = spline(
            [
                (side * 0.055, 0.03, z),
                (side * 0.12, 0.03, z),
                (side * 0.138, 0.03, z + 0.004),
                (side * 0.142, 0.03, z + 0.026),
            ],
            2,
        )
        white.append(swept(rung, [0.0082] * len(rung), 8))
    mesh(owner, "White", join(*white), 40.0)
    iron = []
    for z, r in ((3.1, 0.0555), (3.62, 0.0465)):
        iron.append(
            lathe(
                [
                    (r - 0.004, z - 0.024),
                    (r + 0.004, z - 0.024),
                    (r + 0.0055, z - 0.021),
                    (r + 0.0055, z + 0.021),
                    (r + 0.004, z + 0.024),
                    (r - 0.004, z + 0.024),
                ],
                24,
            )
        )
    iron.append(slab(-0.017, 0.017, -0.07, -0.05, 3.078, 3.122, 0.003))
    iron.append(
        move(
            lathe(
                [(0.0345, -0.02), (0.0405, -0.02), (0.0405, 0.02), (0.0345, 0.02), (0.0345, -0.02)],
                20,
                "X",
            ),
            (0.0, -0.098, 3.1),
        )
    )
    for x in (-1.2, -0.65, 0.65, 1.2):
        r = 0.022 if abs(x) > 1.0 else 0.0285
        iron.append(
            move(
                lathe(
                    [
                        (r - 0.002, -0.0085),
                        (r + 0.0035, -0.0085),
                        (r + 0.0035, 0.0085),
                        (r - 0.002, 0.0085),
                        (r - 0.002, -0.0085),
                    ],
                    16,
                    "X",
                ),
                (x, -0.098, 3.1),
            )
        )
        eye = [
            (x, -0.098 + 0.0085 * math.cos(a), 3.1 - r - 0.0105 + 0.0085 * math.sin(a))
            for a in (2 * math.pi * k / 10 for k in range(10))
        ]
        iron.append(tube(eye, 0.0026, 5, closed=True))
        block = [
            (-0.0125, -0.022),
            (0.0125, -0.022),
            (0.0195, -0.008),
            (0.0195, 0.008),
            (0.0125, 0.022),
            (-0.0125, 0.022),
            (-0.0195, 0.008),
            (-0.0195, -0.008),
        ]
        iron.append(
            move(
                prism([(a, b) for a, b in block], 0.017, "-Y", 0.0045, 2),
                (x, -0.098, 3.1 - r - 0.041),
            )
        )
    iron += [
        slab(-0.05, 0.05, -0.215, -0.036, 3.4, 3.412, 0.002),
        swept([(0.0, -0.04, 3.3), (0.0, -0.1, 3.345), (0.0, -0.155, 3.402)], [0.0085] * 3, 8),
    ]
    iron.append(slab(-0.024, 0.024, 0.0635, 0.0765, 0.86, 0.94, 0.004))
    for z in (0.875, 0.925):
        iron.append(
            swept(
                spline([(-0.045, 0.092, z + 0.006), (0.0, 0.087, z), (0.045, 0.092, z + 0.006)], 3),
                [0.003, 0.005, 0.0065, 0.007, 0.0065, 0.005, 0.003],
                8,
            )
        )
        iron.append(move(cylinder(0.0065, 0.02, 8, "Y", 0.0), (0.0, 0.07, z)))
    mesh(owner, "Iron", join(*iron), 40.0)
    brass = [
        lathe(
            [
                (0.0, 4.19),
                (0.0375, 4.19),
                (0.041, 4.198),
                (0.038, 4.208),
                (0.052, 4.218),
                (0.0645, 4.236),
                (0.0645, 4.252),
                (0.053, 4.272),
                (0.03, 4.29),
                (0.0, 4.3),
            ],
            28,
        )
    ]
    # The lantern: its foot, its cage's bars, its vented top and its ring.
    foot = [
        (0.0, 0.0),
        (0.072, 0.0),
        (0.0755, 0.004),
        (0.0755, 0.018),
        (0.066, 0.026),
        (0.06, 0.036),
        (0.0, 0.036),
    ]
    top = [
        (0.0, 0.186),
        (0.07, 0.186),
        (0.0755, 0.19),
        (0.0755, 0.2),
        (0.0665, 0.206),
        (0.046, 0.229),
        (0.0415, 0.2305),
        (0.0415, 0.2445),
        (0.047, 0.2465),
        (0.0455, 0.2535),
        (0.022, 0.264),
        (0.0, 0.267),
    ]
    spot = (0.0, -0.1385, 3.412)
    brass += [move(lathe(foot, 24), spot), move(lathe(top, 24), spot)]
    for k in range(6):
        a = 2 * math.pi * (k + 0.5) / 6
        brass.append(
            move(
                tube(
                    [
                        (0.0665 * math.cos(a), 0.0665 * math.sin(a), 0.02),
                        (0.0665 * math.cos(a), 0.0665 * math.sin(a), 0.192),
                    ],
                    0.0032,
                    6,
                ),
                spot,
            )
        )
    for z in (0.075, 0.135):
        brass.append(
            move(
                tube(
                    [
                        (0.0668 * math.cos(a), 0.0668 * math.sin(a), z)
                        for a in (2 * math.pi * k / 24 for k in range(24))
                    ],
                    0.0026,
                    5,
                    closed=True,
                ),
                spot,
            )
        )
    brass.append(
        move(
            tube(
                [
                    (0.02 * math.cos(a), 0.0, 0.279 + 0.02 * math.sin(a))
                    for a in (2 * math.pi * k / 14 for k in range(14))
                ],
                0.003,
                6,
                closed=True,
            ),
            spot,
        )
    )
    mesh(owner, "Brass", join(*brass), 40.0)
    lens = [
        (0.052, 0.034),
        (0.0595, 0.05),
        (0.062, 0.08),
        (0.0625, 0.11),
        (0.062, 0.14),
        (0.0595, 0.17),
        (0.052, 0.188),
    ]
    mesh(owner, "Glass", move(lathe(lens, 24), spot), 45.0)
    ropes = []
    for x in (-1.2, -0.65, 0.65, 1.2):
        r = 0.022 if abs(x) > 1.0 else 0.0285
        for side in (-0.009, 0.009):
            foot_ = (x * 0.026 + side * 0.4, 0.0905, 0.9)
            ropes.append(
                tube(
                    [
                        (x + side, -0.098, 3.1 - r - 0.052),
                        (x * 0.5 + side * 0.7, 0.004, 1.98),
                        foot_,
                    ],
                    0.0036,
                    4,
                )
            )
    mesh(owner, "Canvas", join(*ropes), 60.0)


def search_light(at):
    """A searchlight, its glass toward -Y: a ribbed drum trunnioned in a yoke on its pedestal, vents on
    its crown, a clamped brass front, a mirror behind the glass."""
    owner = part("search_light", at)
    middle = 0.7
    stand = [
        (0.0, 0.0),
        (0.16, 0.0),
        (0.16, 0.014),
        (0.153, 0.02),
        (0.088, 0.027),
        (0.066, 0.042),
        (0.054, 0.08),
        (0.047, 0.17),
        (0.0445, 0.28),
        (0.05, 0.31),
        (0.066, 0.322),
        (0.069, 0.33),
        (0.069, 0.352),
        (0.06, 0.36),
        (0.05, 0.366),
        (0.048, 0.39),
        (0.0, 0.392),
    ]
    iron = [lathe(stand, 32)]
    iron += [
        nut_on((0.125 * math.cos(a), 0.125 * math.sin(a), 0.0225), 0.022, 0.007)
        for a in (math.pi / 6 + math.pi / 3 * k for k in range(6))
    ]
    fork = spline(
        [
            (-0.246, 0.0, 0.74),
            (-0.246, 0.0, 0.66),
            (-0.243, 0.0, 0.56),
            (-0.205, 0.0, 0.445),
            (-0.11, 0.0, 0.392),
            (0.0, 0.0, 0.383),
            (0.11, 0.0, 0.392),
            (0.205, 0.0, 0.445),
            (0.243, 0.0, 0.56),
            (0.246, 0.0, 0.66),
            (0.246, 0.0, 0.74),
        ],
        3,
    )
    iron.append(swept(fork, [0.023] * len(fork), 12, 0.55))
    for side in (-1, 1):
        boss = [(0.0, 0.0), (0.0345, 0.0), (0.0345, 0.024), (0.031, 0.029), (0.0, 0.03)]
        iron.append(move(lathe(boss, 20, "X"), (0.224 if side > 0 else -0.254, 0.0, middle)))
        iron.append(
            move(cylinder(0.0145, 0.24, 14, "X"), (0.02 if side > 0 else -0.26, 0.0, middle))
        )
    hood = [
        (0.0, -0.2),
        (0.022, -0.2),
        (0.026, -0.194),
        (0.09, -0.186),
        (0.15, -0.163),
        (0.19, -0.128),
        (0.2, -0.108),
        (0.2065, -0.106),
        (0.2065, -0.094),
        (0.2045, -0.092),
        (0.2075, 0.02),
        (0.213, 0.022),
        (0.213, 0.034),
        (0.2085, 0.036),
        (0.21, 0.13),
        (0.2, 0.13),
        (0.198, 0.0),
    ]
    iron.append(move(faced(lathe(hood, 40, "-Y"), lambda face: hood_out(face)), (0.0, 0.0, middle)))
    # Its crown: a louvred vent the arc's heat goes out by.
    crown = middle + 0.206
    iron.append(slab(-0.052, 0.052, -0.078, 0.052, crown - 0.02, crown + 0.0075, 0.005))
    for k in range(4):
        iron.append(
            slab(
                -0.045,
                0.045,
                -0.068 + 0.03 * k,
                -0.05 + 0.03 * k,
                crown + 0.006,
                crown + 0.0185,
                0.002,
            )
        )
    grip = [
        (0.0, 0.196, middle + 0.11),
        (0.0, 0.198, middle + 0.06),
        (0.0, 0.199, middle),
        (0.0, 0.198, middle - 0.06),
        (0.0, 0.196, middle - 0.11),
    ]
    iron += [swept(grip, [0.0065] * 5, 9)]
    for z in (0.11, -0.11):
        iron.append(tube([(0.0, 0.197, middle + z), (0.0, 0.16, middle + z * 0.98)], 0.0065, 8))
    mesh(owner, "Iron", join(*iron), 40.0)
    rim = [
        (0.194, 0.13),
        (0.2145, 0.13),
        (0.222, 0.135),
        (0.225, 0.143),
        (0.225, 0.156),
        (0.218, 0.163),
        (0.2145, 0.172),
        (0.21, 0.181),
        (0.203, 0.185),
        (0.197, 0.183),
        (0.194, 0.176),
        (0.194, 0.13),
    ]
    brass = [move(lathe(rim, 40, "-Y"), (0.0, 0.0, middle))]
    for k in range(4):
        # A swing bolt over the rim, its wing nut.
        a = math.pi / 4 + math.pi / 2 * k
        way = Matrix.Translation((0.0, 0.0, middle)) @ Matrix.Rotation(a, 4, "Y")
        brass.append(
            move(
                join(
                    slab(-0.011, 0.011, -0.168, -0.128, 0.2145, 0.2235, 0.002),
                    move(
                        prism(
                            [
                                (-0.017, 0.006),
                                (-0.005, -0.004),
                                (0.005, -0.004),
                                (0.017, 0.006),
                                (0.012, 0.01),
                                (0.0, 0.004),
                                (-0.012, 0.01),
                            ],
                            0.006,
                            "-Y",
                            0.001,
                            1,
                        ),
                        (0.0, -0.172, 0.216),
                    ),
                ),
                matrix=way,
            )
        )
    for side in (-1, 1):
        brass.append(
            move(
                lathe(
                    [
                        (0.0, 0.0),
                        (0.0215, 0.0),
                        (0.0215, 0.007),
                        (0.016, 0.015),
                        (0.0105, 0.0215),
                        (0.0, 0.023),
                    ],
                    16,
                    "X" if side > 0 else "-X",
                ),
                (side * 0.254, 0.0, middle),
            )
        )
    mesh(owner, "Brass", join(*brass), 40.0)
    bowl = [
        (0.0, -0.1),
        (0.06, -0.092),
        (0.115, -0.068),
        (0.16, -0.028),
        (0.187, 0.02),
        (0.197, 0.06),
    ]
    mirror = move(lathe(bowl, 36, "-Y"), (0.0, 0.0, middle))
    mesh(
        owner,
        "Mirror",
        faced(mirror, lambda face: Vector((0.0, -0.5, middle)) - face.calc_center_median()),
        60.0,
    )
    glass = move(lathe([(0.0, 0.18), (0.1, 0.177), (0.196, 0.168)], 36, "-Y"), (0.0, 0.0, middle))
    mesh(owner, "Glass", faced(glass, lambda face: Vector((0.0, -1.0, 0.0))), 60.0)


def hood_out(face):
    """Outward of the searchlight's drum: its two last bands line it within."""
    centre = face.calc_center_median()
    round_ = Vector((centre.x, 0.0, centre.z))
    if centre.y < -0.1295 and abs(face.normal.y) > 0.8:
        return Vector((0.0, -1.0, 0.0))
    inside = round_.length < 0.2055 and centre.y < -0.01 and abs(face.normal.y) < 0.5
    return -round_ if inside else round_ + Vector((0.0, max(0.0, centre.y - 0.08) * 6.0, 0.0))


def oval_rows(sections, sides=16, under=0.0):
    """A bird's body along Y: at each place its height, its half width and its half height."""
    rows = []
    for y, z, wide, high in sections:
        rows.append(
            [
                (wide * math.cos(a), y, z + high * math.sin(a) * (1.0 + under * (math.sin(a) < 0)))
                for a in (2 * math.pi * k / sides for k in range(sides))
            ]
        )
    return rows


def gull_bill(at):
    """A bill toward -Y: hooked at its tip, its gape; and the eyes over it."""
    bill = loft(
        oval_rows(
            (
                (-0.036, 0.001, 0.0145, 0.0165),
                (-0.062, 0.001, 0.0105, 0.0135),
                (-0.085, 0.0, 0.0085, 0.0125),
                (-0.098, -0.003, 0.0065, 0.0112),
                (-0.108, -0.0085, 0.0038, 0.0068),
                (-0.112, -0.0135, 0.0014, 0.0025),
            ),
            10,
        )
    )
    eyes = []
    for side in (-1, 1):
        eyes.append(
            move(
                lathe(
                    [(0.0068, 0.0), (0.005, 0.003), (0.0, 0.0042)], 10, "X" if side > 0 else "-X"
                ),
                (side * 0.0345, -0.0215, 0.0125),
            )
        )
    return move(bill, at), move(join(*eyes), at)


def gull_body(at):
    """A gull's body in flight about its middle, its bill toward -Y: head and breast in one line, its tail
    fanned, its feet tucked under it."""
    owner = part("gull_body", at)
    sections = (
        (-0.289, 0.029, 0.008, 0.01),
        (-0.284, 0.03, 0.02, 0.022),
        (-0.268, 0.032, 0.0345, 0.036),
        (-0.245, 0.032, 0.041, 0.0425),
        (-0.218, 0.029, 0.041, 0.0415),
        (-0.192, 0.022, 0.041, 0.041),
        (-0.16, 0.012, 0.05, 0.05),
        (-0.115, 0.003, 0.064, 0.064),
        (-0.055, 0.0, 0.0735, 0.0735),
        (0.01, 0.0, 0.0725, 0.0705),
        (0.075, 0.003, 0.061, 0.056),
        (0.13, 0.007, 0.0475, 0.04),
        (0.18, 0.0105, 0.038, 0.0255),
        (0.22, 0.013, 0.034, 0.015),
    )
    body = [loft(oval_rows(sections, 18, 0.03))]
    for k in range(9):
        # Its tail's feathers, each over the next from the middle out.
        out = (k - 4) / 4.0
        root, tip = (
            Vector((0.02 * out, 0.19, 0.0125 - 0.002 * abs(out))),
            Vector((0.066 * out, 0.345 - 0.022 * out * out, 0.0155 - 0.004 * abs(out))),
        )
        body.append(
            leaf(
                [root, root.lerp(tip, 0.45), root.lerp(tip, 0.85), root.lerp(tip, 0.97), tip],
                [0.008, 0.0125, 0.0135, 0.0095, 0.002],
                (0.0, 0.0, 1.0),
                0.0014,
            )
        )
    mesh(owner, "White", join(*body), 60.0)
    bill, eyes = gull_bill((0.0, -0.236, 0.034))
    feet = [
        swept(
            [(x, 0.07, -0.05), (x, 0.13, -0.0415), (x * 0.9, 0.19, -0.022)],
            [0.005, 0.0045, 0.004],
            6,
        )
        for x in (-0.022, 0.022)
    ]
    for x in (-0.02, 0.02):
        feet.append(
            leaf(
                [(x, 0.185, -0.0235), (x, 0.21, -0.019), (x, 0.235, -0.0135)],
                [0.004, 0.009, 0.0145],
                (0.0, 0.0, 1.0),
                0.0012,
            )
        )
    mesh(owner, "Lane", join(bill, *feet), 50.0)
    mesh(owner, "Iron", eyes, 60.0)


def wing(owner, outline, camber, feathers):
    """A wing out along X from its joint: (x, its front, its back) at each place, its mantle dark over it,
    white along its trailing edge and under it; and feathers past it: (root, tip, half width, dark)."""
    mantle, blade = [], []
    for x, front, back in outline:
        chord, lift = back - front, camber(x)
        thick = 0.0155 * chord / 0.2

        def at_(share, high, front=front, chord=chord, lift=lift, thick=thick, x=x):
            return Vector((x, front + share * chord, lift + high * thick))

        over = [
            at_(*p)
            for p in (
                (0.0, 0.0),
                (0.05, 0.62),
                (0.18, 1.0),
                (0.4, 0.86),
                (0.62, 0.55),
                (0.82, 0.27),
            )
        ]
        under = [at_(*p) for p in ((0.7, 0.0), (0.35, -0.1), (0.06, -0.24))]
        blade.append([*over, at_(0.93, 0.12), at_(1.0, 0.0), *under])
        skin = Vector((0.0, 0.0, 0.0009))
        mantle.append([p + skin for p in over] + [p - skin for p in reversed(over)])
    up = Vector((0.0, 0.0, 1.0))
    dark, pale = [loft(mantle)], [loft(blade)]
    for root, tip, half, black in feathers:
        root, tip = Vector(root), Vector(tip)
        line = [root, root.lerp(tip, 0.4), root.lerp(tip, 0.8), root.lerp(tip, 0.95), tip]
        (dark if black else pale).append(
            leaf(line, [half * 0.7, half, half * 0.95, half * 0.6, half * 0.12], up, 0.0013)
        )
    mesh(owner, "Iron", join(*dark), 60.0)
    mesh(owner, "White", join(*pale), 60.0)


def gull_wing(at):
    """The inner wing, shoulder to wrist: its secondaries along its trailing edge."""
    owner = part("gull_wing", at)

    def camber(x):
        return 0.22 * x - 0.28 * x * x

    outline = [
        (0.0, -0.1, 0.1),
        (0.05, -0.113, 0.103),
        (0.1, -0.12, 0.101),
        (0.16, -0.128, 0.094),
        (0.22, -0.135, 0.085),
        (0.28, -0.1385, 0.073),
        (0.34, -0.14, 0.06),
    ]
    feathers = []
    for k in range(10):
        x = 0.017 + 0.0335 * k
        back = 0.103 - 0.036 * (x / 0.34) ** 1.6
        feathers.append(
            (
                (x, back - 0.05, camber(x) + 0.0005),
                (x + 0.012, back + 0.017, camber(x) - 0.0015),
                0.0185,
                False,
            )
        )
    wing(owner, outline, camber, feathers)


def gull_wing_tip(at):
    """The hand, wrist to tip: its primaries spread, the outer ones black."""
    owner = part("gull_wing_tip", at)

    def camber(x):
        return -0.12 * x * x

    outline = [
        (0.0, -0.14, 0.06),
        (0.07, -0.1285, 0.058),
        (0.14, -0.11, 0.052),
        (0.21, -0.085, 0.042),
        (0.27, -0.0585, 0.026),
        (0.32, -0.032, 0.012),
        (0.35, -0.013, 0.004),
    ]
    feathers = []
    for k in range(6):
        x = 0.012 + 0.03 * k
        feathers.append(
            (
                (x, 0.02, camber(x) + 0.0005),
                (x + 0.03 + 0.004 * k, 0.076 + 0.003 * k, camber(x + 0.03) - 0.001),
                0.018,
                False,
            )
        )
    for k in range(6):
        # The five longest and the one that leads, each longer than the last to the wing's point.
        share = k / 5
        root = (0.2 + 0.105 * share, 0.012 - 0.04 * share, camber(0.2 + 0.105 * share) + 0.001 * k)
        tip = (
            0.278 + 0.162 * share,
            0.107 - 0.052 * share,
            camber(0.278 + 0.162 * share) - 0.001 + 0.0008 * k,
        )
        feathers.append((root, tip, 0.0165 - 0.004 * share, True))
    wing(owner, outline, camber, feathers)


def gull_perched(at):
    """A gull stood on Z = 0, its bill toward -Y: its wings folded, their tips crossed over its tail."""
    owner = part("gull_perched", at)
    # The head and the neck rise from its breast: each ring stands square to the line of them.
    spine = spline(
        [
            (0.0, -0.232, 0.337),
            (0.0, -0.224, 0.339),
            (0.0, -0.185, 0.342),
            (0.0, -0.152, 0.322),
            (0.0, -0.132, 0.284),
            (0.0, -0.1, 0.24),
            (0.0, -0.04, 0.209),
            (0.0, 0.04, 0.194),
            (0.0, 0.12, 0.186),
            (0.0, 0.2, 0.181),
        ],
        2,
    )
    wides = [
        0.004,
        0.02,
        0.0345,
        0.0395,
        0.0405,
        0.0385,
        0.0375,
        0.0415,
        0.049,
        0.0585,
        0.068,
        0.0745,
        0.0775,
        0.076,
        0.07,
        0.061,
        0.0495,
        0.038,
        0.027,
    ]
    highs = [
        0.005,
        0.021,
        0.0355,
        0.0405,
        0.041,
        0.039,
        0.0385,
        0.0445,
        0.054,
        0.0655,
        0.0755,
        0.081,
        0.0815,
        0.0775,
        0.068,
        0.056,
        0.0425,
        0.029,
        0.0165,
    ]
    rows = []
    for index, point in enumerate(spine):
        ahead = (spine[min(index + 1, len(spine) - 1)] - spine[max(index - 1, 0)]).normalized()
        up = Vector((1.0, 0.0, 0.0)).cross(ahead).normalized()
        up = up if up.z > 0 or up.y < 0 else -up
        rows.append(
            [
                point
                + Vector((wides[index] * math.cos(a), 0.0, 0.0))
                + up * highs[index] * math.sin(a)
                for a in (2 * math.pi * k / 18 for k in range(18))
            ]
        )
    white = [loft(rows)]
    for k in range(5):
        out = (k - 2) / 2.0
        root, tip = (
            Vector((0.012 * out, 0.17, 0.182)),
            Vector((0.027 * out, 0.292, 0.1735 - 0.002 * abs(out))),
        )
        white.append(
            leaf(
                [root, root.lerp(tip, 0.5), root.lerp(tip, 0.9), tip],
                [0.009, 0.0125, 0.0115, 0.003],
                (0.0, 0.0, 1.0),
                0.0014,
            )
        )
    dark = []
    for side in (-1, 1):
        shell = []
        for y, x, z, wide, high in (
            (-0.098, 0.05, 0.247, 0.006, 0.012),
            (-0.085, 0.059, 0.243, 0.014, 0.034),
            (-0.05, 0.066, 0.232, 0.0175, 0.053),
            (0.0, 0.0675, 0.222, 0.0185, 0.059),
            (0.06, 0.063, 0.213, 0.018, 0.0545),
            (0.12, 0.052, 0.206, 0.0165, 0.044),
            (0.18, 0.0385, 0.201, 0.014, 0.0315),
            (0.24, 0.0245, 0.199, 0.0105, 0.021),
            (0.3, 0.0085, 0.199, 0.007, 0.012),
            (0.345, -0.006, 0.2, 0.004, 0.0065),
            (0.36, -0.0115, 0.2, 0.0012, 0.002),
        ):
            shell.append(
                [
                    (
                        side * (x + wide * math.cos(a) - 0.18 * high * math.sin(a)),
                        y,
                        z + high * math.sin(a),
                    )
                    for a in (2 * math.pi * k / 12 for k in range(12))
                ]
            )
        dark.append(loft(shell))
        # The white lip of its folded secondaries, and the spots on its black tips.
        lip = [
            (side * 0.0735, -0.03, 0.176),
            (side * 0.0765, 0.03, 0.17),
            (side * 0.069, 0.09, 0.168),
            (side * 0.055, 0.145, 0.172),
        ]
        white.append(
            leaf(
                spline(lip, 2),
                [0.004, 0.0085, 0.0105, 0.011, 0.0105, 0.0085, 0.003],
                (side * 0.9, 0.0, -0.45),
                0.0022,
            )
        )
    mantle = (
        (-0.085, 0.272, 0.02, 0.006),
        (-0.07, 0.274, 0.045, 0.017),
        (-0.03, 0.271, 0.0575, 0.022),
        (0.03, 0.262, 0.0585, 0.0225),
        (0.09, 0.246, 0.05, 0.0205),
        (0.15, 0.226, 0.036, 0.016),
        (0.2, 0.211, 0.02, 0.009),
    )
    dark.append(loft(oval_rows(mantle, 14)))
    mesh(owner, "White", join(*white), 60.0)
    bill, eyes = gull_bill((0.0, -0.176, 0.342))
    mesh(owner, "Iron", join(*dark, eyes), 60.0)
    legs = [bill]
    for x in (-0.03, 0.03):
        legs.append(
            swept(
                [
                    (x * 0.9, 0.03, 0.15),
                    (x, 0.0265, 0.1),
                    (x, 0.0195, 0.082),
                    (x, 0.0165, 0.04),
                    (x, 0.0165, 0.006),
                ],
                [0.0085, 0.0062, 0.0062, 0.0045, 0.005],
                8,
            )
        )
        for toe in (-0.42, 0.0, 0.42):
            tip = Vector((x + 0.056 * math.sin(toe), 0.0165 - 0.056 * math.cos(toe), 0.0028))
            legs.append(
                swept(
                    [(x, 0.0165, 0.0065), Vector((x, 0.0165, 0.0065)).lerp(tip, 0.55), tip],
                    [0.0042, 0.0034, 0.0016],
                    6,
                )
            )
        web = [
            (x, 0.0125),
            (x - 0.0215, -0.031),
            (x - 0.0115, -0.0295),
            (x, -0.0365),
            (x + 0.0115, -0.0295),
            (x + 0.0215, -0.031),
        ]
        legs.append(move(prism(web, 0.0022, "Z"), (0.0, 0.0, 0.0028)))
        legs.append(swept([(x, 0.0165, 0.007), (x, 0.0315, 0.0045)], [0.0035, 0.0014], 5))
    mesh(owner, "Lane", join(*legs), 50.0)


clear()
stage()
places = (
    (barrel, (0.0, 0.0, 0.0)),
    (fish_boxes, (2.2, 0.0, 0.0)),
    (luggage, (4.4, 0.0, 0.0)),
    (folded_chairs, (6.6000000000000005, 0.0, 0.0)),
    (steamer_chair, (8.8, 0.0, 0.0)),
    (mop_bucket, (11.0, 0.0, 0.0)),
    (trawl_net, (0.0, -3.0, 0.0)),
    (coal_sacks, (2.2, -3.0, 0.0)),
    (creels, (4.4, -3.0, 0.0)),
    (rope_hank, (6.6000000000000005, -3.0, 0.0)),
    (rope_fender, (8.8, -3.0, 0.0)),
    (ensign_staff, (11.0, -3.0, 0.0)),
    (signal_mast, (0.0, -6.0, 0.0)),
    (search_light, (2.2, -6.0, 0.0)),
    (gull_body, (4.4, -6.0, 0.0)),
    (gull_wing, (6.6000000000000005, -6.0, 0.0)),
    (gull_wing_tip, (8.8, -6.0, 0.0)),
    (gull_perched, (11.0, -6.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("deck_life")
