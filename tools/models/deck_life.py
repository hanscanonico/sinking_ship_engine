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
    box,
    clear,
    cylinder,
    join,
    lathe,
    mesh,
    move,
    part,
    prism,
    stage,
    triangles,
    tube,
)

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(REPO, "art", "models", "deck_life", "deck_life.blend")
SPACING = 2.2


def slab(x0, x1, y0, y1, z0, z1, bevel=0.0, segments=1):
    """A box between two corners."""
    return box(
        (x1 - x0, y1 - y0, z1 - z0),
        ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2),
        bevel,
        segments,
    )


def turned(bm, degrees, axis="Z", about=(0.0, 0.0, 0.0)):
    bmesh.ops.rotate(
        bm,
        cent=about,
        matrix=Matrix.Rotation(math.radians(degrees), 3, axis),
        verts=bm.verts,
    )
    return bm


def lumpy(bm, by, seed):
    """Every corner pushed about by up to so much: cloth, net and coal lie unevenly."""
    rng = random.Random(seed)
    for vert in bm.verts:
        vert.co += Vector([rng.uniform(-by, by) for _ in range(3)])
    return bm


def sack(size, at, lean, seed):
    """A full sack: a ball squared toward a bag and flattened where it lies, its neck tied."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=3, radius=0.5)
    for vert in bm.verts:
        square = 0.5 / sum(abs(axis) ** 3.5 for axis in vert.co) ** (1 / 3.5)
        x, y, z = vert.co * square
        fat = 1.0 - 0.16 * abs(2 * x) ** 3 + 0.04 * math.sin(9.0 * x + seed)
        vert.co = Vector((x * size[0], y * size[1] * fat, max(z, -0.36) * size[2] * fat / 0.86))
    lumpy(bm, 0.007, seed)
    neck = cylinder(0.045, 0.12, 10, "X", base=size[0] * 0.44)
    whole = turned(join(bm, neck), lean, "Z")
    low = min(vert.co.z for vert in whole.verts)
    return move(whole, (at[0], at[1], at[2] - low))


def barrel(at):
    owner = part("barrel", at)
    tall, belly, head = 0.84, 0.29, 0.245
    rings = [
        (head + (belly - head) * math.sin(math.pi * step / 10), tall * step / 10)
        for step in range(11)
    ]
    cask = lathe(
        [
            (0.0, 0.03),
            (head - 0.02, 0.03),
            (head - 0.02, 0.0),
            *rings,
            (head - 0.02, tall),
            (head - 0.02, tall - 0.03),
            (0.0, tall - 0.03),
        ],
        24,
    )
    mesh(owner, "Tread", move(cask, (0.0, -belly, 0.0)), 30.0)
    hoops = []
    for share in (0.04, 0.2, 0.36, 0.64, 0.8, 0.96):
        radius = head + (belly - head) * math.sin(math.pi * share) + 0.004
        hoops.append(lathe([(radius, tall * share - 0.02), (radius, tall * share + 0.02)], 24))
    mesh(owner, "Iron", move(join(*hoops), (0.0, -belly, 0.0)), 30.0)


def deal_box(size, wall=0.016):
    """An open box of boards, its sides of two each with a gap between."""
    x, y, z = (size[0] / 2, size[1] / 2, size[2])
    boards = [slab(-x, x, -y, y, 0.0, wall)]
    for low, high in ((0.008, z * 0.47), (z * 0.53, z)):
        boards += [
            slab(-x, x, -y, -y + wall, low, high),
            slab(-x, x, y - wall, y, low, high),
            slab(-x, -x + wall, -y + wall, y - wall, low, high),
            slab(x - wall, x, -y + wall, y - wall, low, high),
        ]
    for sx in (-1, 1):
        for sy in (-1, 1):
            a, b = sx * (x - wall * 1.6), sy * (y - wall * 1.6)
            boards.append(slab(a - 0.012, a + 0.012, b - 0.012, b + 0.012, 0.0, z))
    return join(*boards)


def fish(length, at, way):
    """A cod laid flat: a body drawn to its tail."""
    stations = [(0.0, 0.1), (0.12, 0.6), (0.3, 1.0), (0.55, 0.8), (0.82, 0.25), (0.88, 0.2)]
    bm = lathe([(0.0, 0.0), *[(0.13 * r * length, s * length) for s, r in stations[1:]]], 8, "X")
    tail = prism([(0.0, 0.0), (0.16 * length, 0.1 * length), (0.16 * length, -0.1 * length)], 0.006)
    move(tail, (0.84 * length, 0.0, 0.0))
    turned(tail, 90.0, "X")
    whole = join(bm, tail)
    bmesh.ops.scale(whole, vec=(1.0, 1.0, 0.62), verts=whole.verts)
    return move(turned(whole, way, "Z"), at)


def fish_boxes(at):
    owner = part("fish_boxes", at)
    size = (0.7, 0.4, 0.2)
    boxes = []
    for level, (askew, shift) in enumerate(((1.5, 0.0), (-3.0, 0.02), (4.0, -0.01))):
        one = turned(deal_box(size), askew)
        boxes.append(move(one, (shift, -0.235, level * 0.205)))
    mesh(owner, "Tread", join(*boxes), 30.0)
    rng = random.Random(7)
    catch = [
        fish(
            rng.uniform(0.25, 0.3),
            (-0.31 + 0.033 * k, -0.235 + rng.uniform(-0.09, 0.09), 0.575),
            rng.uniform(-12.0, 12.0),
        )
        for k in range(9)
    ]
    mesh(owner, "Bright", join(*catch), 60.0)
    bed = slab(-0.33, 0.33, -0.19, 0.19, 0.0, 0.14)
    mesh(owner, "Ice", move(turned(bed, 4.0), (-0.01, -0.235, 0.42)), 30.0)


def luggage(at):
    owner = part("luggage", at)
    trunk = slab(-0.48, 0.48, -0.5, -0.02, 0.02, 0.5, 0.018, 2)
    case = turned(slab(-0.33, 0.33, -0.17, 0.17, 0.0, 0.2, 0.025, 2), 7.0)
    move(case, (-0.1, -0.26, 0.5))
    mesh(owner, "Leather", join(trunk, case), 40.0)
    slats = [slab(-0.485, 0.485, -0.506, -0.496, z, z + 0.035) for z in (0.12, 0.36)]
    slats += [slab(x - 0.02, x + 0.02, -0.506, -0.015, 0.495, 0.506) for x in (-0.3, 0.3)]
    slats += [slab(x - 0.02, x + 0.02, -0.508, -0.496, 0.02, 0.5) for x in (-0.3, 0.3)]
    mesh(owner, "Tread", join(*slats), 30.0)
    brass = []
    for x in (-0.48, 0.48):
        for z in (0.03, 0.49):
            brass.append(slab(x - 0.03, x + 0.03, -0.51, -0.44, z - 0.03, z + 0.03, 0.008))
    brass.append(slab(-0.045, 0.045, -0.515, -0.5, 0.36, 0.43, 0.004))
    clasps = [slab(x - 0.02, x + 0.02, -0.185, -0.168, 0.09, 0.13) for x in (-0.2, 0.2)]
    brass.append(move(turned(join(*clasps), 7.0), (-0.1, -0.26, 0.5)))
    mesh(owner, "Brass", join(*brass), 40.0)
    handle = tube(
        [(-0.07, -0.18, 0.1), (-0.06, -0.22, 0.1), (0.06, -0.22, 0.1), (0.07, -0.18, 0.1)], 0.01, 6
    )
    move(turned(handle, 7.0), (-0.1, -0.26, 0.5))
    hats = join(
        cylinder(0.15, 0.2, 24, bevel=0.008),
        lathe([(0.0, 0.215), (0.156, 0.215), (0.156, 0.16)], 24),
    )
    mesh(owner, "Upholstery", move(hats, (-0.08, -0.24, 0.7)), 40.0)
    mesh(owner, "Iron", handle, 40.0)


def chair_frame(width=0.56):
    """A deck chair's two frames and its slats, folded flat in the plane Y = 0, foot at Z = 0."""
    half = width / 2
    bars = []
    for x in (-half, half):
        bars.append(slab(x - 0.014, x + 0.014, -0.018, 0.018, 0.0, 1.12, 0.004))
        inner = x * 0.86
        bars.append(slab(inner - 0.012, inner + 0.012, -0.05, -0.02, 0.05, 0.98, 0.004))
    for z in (0.16, 0.5, 1.08):
        bars.append(slab(-half, half, -0.012, 0.012, z, z + 0.035, 0.003))
    for k in range(6):
        z = 0.58 + 0.075 * k
        bars.append(slab(-half * 0.95, half * 0.95, -0.01, 0.004, z, z + 0.05, 0.002))
    return join(*bars)


def folded_chairs(at):
    owner = part("folded_chairs", at)
    stack = []
    for k, aside in enumerate((0.0, 0.025, -0.02)):
        one = turned(chair_frame(), -8.0, "X")
        stack.append(move(one, (aside, -0.3 + 0.055 * k, 0.0)))
    mesh(owner, "Wood", join(*stack), 40.0)


def steamer_chair(at):
    """Set along the wall: its head toward +X, its foot rest toward -X."""
    owner = part("steamer_chair", at)
    y0, y1 = -0.56, -0.04
    bars = []
    for y in (y0 + 0.02, y1 - 0.02):
        bars += [
            tube([(-0.2, y, 0.34), (0.32, y, 0.3), (0.74, y, 0.86)], 0.017, 6),
            tube([(-0.2, y, 0.34), (-0.74, y, 0.2)], 0.015, 6),
            tube([(-0.16, y, 0.36), (0.42, y, 0.0)], 0.016, 6),
            tube([(0.36, y, 0.34), (-0.3, y, 0.0)], 0.016, 6),
            tube([(-0.7, y, 0.21), (-0.66, y, 0.0)], 0.014, 6),
            tube([(-0.12, y, 0.56), (0.5, y, 0.56)], 0.022, 6),
            tube([(-0.08, y, 0.56), (-0.02, y, 0.33)], 0.013, 6),
        ]
    for k in range(7):
        share = k / 6
        x, z = -0.17 + 0.47 * share, 0.35 - 0.035 * share
        bars.append(slab(x - 0.03, x + 0.03, y0, y1, z, z + 0.014, 0.002))
    for k in range(6):
        share = k / 5
        x, z = -0.25 - 0.45 * share, 0.335 - 0.12 * share
        bars.append(slab(x - 0.028, x + 0.028, y0, y1, z, z + 0.014, 0.002))
    for k in range(8):
        share = k / 7
        x, z = 0.37 + 0.35 * share, 0.37 + 0.47 * share
        slat = turned(slab(-0.026, 0.026, y0, y1, 0.0, 0.014, 0.002), -53.0, "Y")
        bars.append(move(slat, (x, 0.0, z)))
    mesh(owner, "Wood", join(*bars), 40.0)
    # A rug over its foot, hanging down its outer side.
    cloth = bmesh.new()
    across = [(-0.02, 0.37), (-0.3, 0.375), (-0.555, 0.365), (-0.585, 0.3), (-0.59, 0.16)]
    rows = []
    for k in range(9):
        x = -0.62 + 0.62 * k / 8
        sag = 0.015 * math.sin(k * 1.9)
        fall = -0.1 * (1 - k / 8)
        rows.append([cloth.verts.new((x, y + sag, z + fall + sag * 0.6)) for y, z in across])
    for near, far in zip(rows, rows[1:]):
        for a in range(len(across) - 1):
            cloth.faces.new((near[a], near[a + 1], far[a + 1], far[a]))
    bmesh.ops.solidify(cloth, geom=cloth.faces[:], thickness=0.012)
    mesh(owner, "Upholstery", cloth, 60.0)


def mop_bucket(at):
    owner = part("mop_bucket", at)
    pail = lathe(
        [
            (0.0, 0.015),
            (0.1, 0.015),
            (0.1, 0.0),
            (0.145, 0.27),
            (0.135, 0.27),
            (0.1, 0.06),
            (0, 0.06),
        ],
        20,
    )
    ears = tube(
        [
            (0.14 * math.cos(a), 0.14 * math.sin(a), 0.27 - 0.03 * math.sin(a))
            for a in [math.pi * k / 10 for k in range(11)]
        ],
        0.005,
        6,
    )
    mesh(owner, "Iron", move(join(pail, ears), (-0.1, -0.17, 0.0)), 40.0)
    pole = tube([(0.15, -0.2, 0.1), (0.17, -0.02, 1.33)], 0.013, 8)
    mesh(owner, "Tread", pole, 40.0)
    rng = random.Random(3)
    strands = []
    for k in range(16):
        a = 2 * math.pi * k / 16
        r = rng.uniform(0.07, 0.11)
        strands.append(
            tube(
                [
                    (0.15, -0.2, 0.17),
                    (0.15 + r * 0.6 * math.cos(a), -0.2 + r * 0.6 * math.sin(a), 0.1),
                    (0.15 + r * math.cos(a), -0.2 + r * math.sin(a), 0.012),
                ],
                0.011,
                5,
            )
        )
    mesh(owner, "Linen", join(*strands), 60.0)


def trawl_net(at):
    owner = part("trawl_net", at)
    rng = random.Random(11)
    coils = []
    for k in range(22):
        z = 0.03 + 0.32 * (k / 22)
        shrink = 1.0 - 0.55 * (k / 22)
        cx, cy = rng.uniform(-0.12, 0.12), rng.uniform(-0.03, 0.03)
        points = []
        for step in range(14):
            a = 2 * math.pi * step / 14
            wobble = 1.0 + rng.uniform(-0.13, 0.13)
            points.append(
                (
                    cx + 0.66 * shrink * wobble * math.cos(a),
                    -0.3 + cy + 0.235 * shrink * wobble * math.sin(a),
                    z + rng.uniform(-0.015, 0.03),
                )
            )
        coils.append(tube(points, rng.uniform(0.022, 0.034), 5, closed=True))
    heap = bmesh.new()
    bmesh.ops.create_icosphere(heap, subdivisions=3, radius=1.0)
    for vert in heap.verts:
        x, y, z = vert.co
        vert.co = Vector((x * 0.62, -0.3 + y * 0.22, max(z, 0.0) * 0.33))
    coils.append(lumpy(heap, 0.012, 5))
    mesh(owner, "Baize", join(*coils), 60.0)
    floats = []
    for x, y, z in (
        (-0.42, -0.45, 0.2),
        (-0.15, -0.35, 0.36),
        (0.2, -0.42, 0.3),
        (0.48, -0.3, 0.2),
    ):
        ball = bmesh.new()
        bmesh.ops.create_icosphere(ball, subdivisions=3, radius=0.075)
        floats.append(move(ball, (x, y, z)))
    mesh(owner, "Celadon", join(*floats), 60.0)
    rope = [
        (-0.6 + 0.1 * k, -0.48 + 0.07 * math.sin(k * 1.3), 0.14 + 0.1 * math.sin(math.pi * k / 12))
        for k in range(13)
    ]
    mesh(owner, "Hemp", tube(rope, 0.014, 6), 60.0)


def coal_sacks(at):
    owner = part("coal_sacks", at)
    heap = [
        sack((0.62, 0.4, 0.27), (-0.22, -0.26, 0.0), 4.0, 1),
        sack((0.6, 0.4, 0.26), (0.3, -0.25, 0.0), -175.0, 2),
        sack((0.62, 0.38, 0.25), (0.02, -0.24, 0.22), 9.0, 3),
    ]
    mesh(owner, "Hemp", join(*heap), 60.0)


def creel(lift, askew):
    """A lobster creel: a flat base, three hoops, rails along it."""
    hoops = []
    for x in (-0.27, 0.0, 0.27):
        points = [(x, -0.19, 0.03)]
        points += [
            (x, -0.19 * math.cos(a), 0.14 + 0.19 * math.sin(a))
            for a in [math.pi * k / 8 for k in range(9)]
        ]
        points.append((x, 0.19, 0.03))
        hoops.append(tube(points, 0.011, 6))
    for y, z in ((-0.19, 0.14), (-0.13, 0.275), (0.0, 0.33), (0.13, 0.275), (0.19, 0.14)):
        hoops.append(tube([(-0.29, y, z), (0.29, y, z)], 0.008, 5))
    hoops += [slab(-0.3, 0.3, y - 0.025, y + 0.025, 0.0, 0.022) for y in (-0.17, -0.06, 0.06, 0.17)]
    mesh_ = []
    for k in range(13):
        x = -0.27 + 0.045 * k
        mesh_.append(
            tube(
                [
                    (x, -0.188 * math.cos(a), 0.14 + 0.188 * math.sin(a))
                    for a in [math.pi * j / 6 for j in range(7)]
                ],
                0.0035,
                3,
                caps=False,
            )
        )
    place = Matrix.Translation((0.0, -0.215, lift)) @ Matrix.Rotation(math.radians(askew), 4, "Z")
    return move(join(*hoops), matrix=place), move(join(*mesh_), matrix=place)


def creels(at):
    owner = part("creels", at)
    low, low_net = creel(0.0, 2.0)
    high, high_net = creel(0.345, -5.0)
    mesh(owner, "Tread", join(low, high), 50.0)
    mesh(owner, "Baize", join(low_net, high_net), 60.0)


def rope_hank(at):
    owner = part("rope_hank", at)
    pin = join(
        tube([(0.0, 0.0, 0.0), (0.0, -0.1, 0.012)], 0.014, 8),
        cylinder(0.03, 0.012, 10, "-Y", base=0.0),
    )
    mesh(owner, "Iron", pin, 40.0)
    loops = []
    for k in range(7):
        wide, long_ = 0.075 + 0.013 * k, 0.54 + 0.03 * ((k * 5) % 7)
        y = -0.022 - 0.008 * ((k * 3) % 7)
        points = [
            (
                wide * math.sin(a) * (0.55 + 0.45 * (1 - math.cos(a)) / 2 + 0.3),
                y,
                -0.5 * long_ * (1 - math.cos(a)) + 0.02,
            )
            for a in [2 * math.pi * s / 18 for s in range(18)]
        ]
        loops.append(tube(points, 0.0105, 6, closed=True))
    turns = [
        tube(
            [
                (0.045 * math.cos(a), -0.046 + 0.036 * math.sin(a), -0.13 - 0.022 * k)
                for a in [2 * math.pi * s / 10 for s in range(10)]
            ],
            0.0105,
            6,
            closed=True,
        )
        for k in range(3)
    ]
    mesh(owner, "Hemp", join(*loops, *turns), 60.0)


def rope_fender(at):
    owner = part("rope_fender", at)
    body = []
    for k in range(13):
        share = k / 12
        radius = 0.075 + 0.045 * math.sin(math.pi * share) ** 0.5
        z = -0.48 - 0.66 * share
        ring = [
            (radius * math.cos(a), -0.135 + radius * math.sin(a), z + 0.02 * math.cos(a))
            for a in [2 * math.pi * s / 14 for s in range(14)]
        ]
        body.append(tube(ring, 0.031, 6, closed=True))
    core = cylinder(0.09, 0.62, 12, base=-1.12)
    body.append(move(core, (0.0, -0.135, 0.0)))
    line = tube(
        [(0.0, 0.02, 0.0), (0.0, -0.05, -0.04), (0.0, -0.13, -0.3), (0.0, -0.135, -0.52)], 0.014, 6
    )
    mesh(owner, "Hemp", join(*body, line), 60.0)


def ensign_staff(at):
    owner = part("ensign_staff", at)
    pole = lathe([(0.0, 0.0), (0.034, 0.0), (0.03, 1.4), (0.018, 2.52), (0.0, 2.52)], 10)
    mesh(owner, "Wood", pole, 40.0)
    truck = lathe([(0.0, 2.6), (0.028, 2.585), (0.04, 2.555), (0.028, 2.525), (0.0, 2.515)], 12)
    socket = lathe(
        [(0.0, 0.0), (0.07, 0.0), (0.07, 0.015), (0.045, 0.02), (0.045, 0.16), (0.0, 0.16)], 12
    )
    mesh(owner, "Brass", join(truck, socket), 40.0)


def signal_mast(at):
    owner = part("signal_mast", at)
    pole = lathe([(0.0, 0.0), (0.075, 0.0), (0.06, 2.6), (0.035, 4.2), (0.0, 4.2)], 12)
    yard = lathe([(0.0, -1.3), (0.02, -1.3), (0.035, 0.0), (0.02, 1.3), (0.0, 1.3)], 8, "X")
    move(yard, (0.0, -0.07, 3.1))
    foot = lathe(
        [(0.0, 0.0), (0.15, 0.0), (0.15, 0.02), (0.09, 0.03), (0.09, 0.12), (0.0, 0.12)], 14
    )
    mesh(owner, "White", join(pole, yard, foot), 40.0)
    truck = lathe([(0.0, 4.3), (0.05, 4.28), (0.065, 4.24), (0.05, 4.2), (0.0, 4.19)], 12)
    lamp = join(
        move(cylinder(0.075, 0.03, 12), (0.0, -0.14, 3.42)),
        move(cylinder(0.075, 0.05, 12, bevel=0.01), (0.0, -0.14, 3.6)),
        slab(-0.06, 0.06, -0.16, 0.0, 3.4, 3.42),
    )
    mesh(owner, "Brass", join(truck, lamp), 40.0)
    mesh(owner, "Glass", move(cylinder(0.06, 0.15, 12), (0.0, -0.14, 3.45)), 40.0)
    ropes = [
        tube([(x, -0.07, 3.1), (x * 0.14, 0.06, 0.9)], 0.005, 4) for x in (-1.2, -0.65, 0.65, 1.2)
    ]
    mesh(owner, "Canvas", join(*ropes), 60.0)


def search_light(at):
    owner = part("search_light", at)
    stand = join(
        lathe([(0.0, 0.0), (0.16, 0.0), (0.16, 0.02), (0.05, 0.05), (0.04, 0.4), (0.0, 0.4)], 16),
        tube(
            [
                (-0.26, 0.0, 0.68),
                (-0.26, 0.0, 0.46),
                (0.0, 0.0, 0.39),
                (0.26, 0.0, 0.46),
                (0.26, 0.0, 0.68),
            ],
            0.02,
            8,
        ),
        cylinder(0.03, 0.56, 10, "X", base=-0.28),
    )
    for vert in stand.verts:
        if vert.co.z < 0.04 and abs(vert.co.y) < 0.031 and abs(vert.co.x) > 0.17:
            vert.co.z += 0.68
    drum = lathe(
        [(0.0, -0.2), (0.12, -0.19), (0.2, -0.12), (0.215, 0.0), (0.215, 0.17), (0.2, 0.17)],
        24,
        "-Y",
    )
    move(drum, (0.0, 0.0, 0.7))
    mesh(owner, "Iron", join(stand, drum), 40.0)
    rim = lathe(
        [(0.195, 0.15), (0.225, 0.15), (0.225, 0.185), (0.195, 0.185), (0.195, 0.15)], 24, "-Y"
    )
    mesh(owner, "Brass", move(rim, (0.0, 0.0, 0.7)), 40.0)
    bowl = lathe([(0.0, -0.1), (0.1, -0.06), (0.17, 0.03), (0.2, 0.14)], 24, "-Y")
    mesh(owner, "Mirror", move(bowl, (0.0, 0.0, 0.7)), 60.0, inward=True)
    mesh(owner, "Glass", move(lathe([(0.0, 0.175), (0.2, 0.165)], 24, "-Y"), (0.0, 0.0, 0.7)), 60.0)


def loft(sections, sides=12, under=0.0):
    """Ovals (y, z, half width, half height) joined along Y: a bird's body."""
    bm = bmesh.new()
    rings = []
    for y, z, wide, high in sections:
        rings.append(
            [
                bm.verts.new(
                    (
                        wide * math.cos(a),
                        y,
                        z + high * math.sin(a) * (1.0 + under * (math.sin(a) < 0)),
                    )
                )
                for a in [2 * math.pi * k / sides for k in range(sides)]
            ]
        )
    for near, far in zip(rings, rings[1:]):
        for k in range(sides):
            after = (k + 1) % sides
            bm.faces.new((near[k], near[after], far[after], far[k]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    return bm


def gull_head(at):
    """A head, its bill and its eyes, the bill toward -Y."""
    head = bmesh.new()
    bmesh.ops.create_icosphere(head, subdivisions=3, radius=0.048)
    bmesh.ops.scale(head, vec=(0.85, 1.15, 0.95), verts=head.verts)
    bill = loft(
        [
            (-0.045, 0.0, 0.014, 0.017),
            (-0.085, -0.002, 0.011, 0.015),
            (-0.108, -0.008, 0.004, 0.008),
        ],
        8,
    )
    eyes = [cylinder(0.006, 0.01, 8, "X", base=x) for x in (0.032, -0.042)]
    for eye in eyes:
        move(eye, (0.0, -0.02, 0.012))
    return (move(head, at), move(bill, at), move(join(*eyes), at))


def gull_body(at):
    owner = part("gull_body", at)
    body = loft(
        [
            (-0.2, 0.02, 0.03, 0.032),
            (-0.15, 0.01, 0.052, 0.052),
            (-0.05, 0.0, 0.072, 0.072),
            (0.06, 0.0, 0.066, 0.06),
            (0.17, 0.008, 0.04, 0.03),
            (0.22, 0.012, 0.05, 0.012),
            (0.33, 0.014, 0.075, 0.005),
        ]
    )
    head, bill, eyes = gull_head((0.0, -0.24, 0.03))
    mesh(owner, "White", join(body, head), 60.0)
    mesh(owner, "Lane", bill, 60.0)
    mesh(owner, "Iron", eyes, 60.0)


def wing(outline, thick, camber):
    """A wing in plan, (x, front y, back y) out along X, its back pale along the trailing edge."""
    dark, pale = bmesh.new(), bmesh.new()
    top, edge = [], []
    for x, front, back in outline:
        chord = back - front
        rows = [(front, 0.0), (front + 0.22 * chord, thick), (front + 0.8 * chord, thick * 0.4)]
        lift = camber(x)
        top.append([dark.verts.new((x, y, z + lift)) for y, z in rows])
        edge.append(
            [
                pale.verts.new((x, y, z + lift))
                for y, z in ((front + 0.8 * chord, thick * 0.4), (back, 0.0))
            ]
        )
    under = [
        [
            pale.verts.new((x, y, camber(x) + z))
            for y, z in ((front, -0.001), (front + 0.4 * (back - front), -0.004), (back, -0.002))
        ]
        for x, front, back in outline
    ]
    for bm, rows in ((dark, top), (pale, edge), (pale, under)):
        for near, far in zip(rows, rows[1:]):
            for k in range(len(near) - 1):
                bm.faces.new((near[k], far[k], far[k + 1], near[k + 1]))
    return dark, pale


def flat(owner, finish_name, bm, up):
    """A sheet's mesh, its faces kept to look up or down: no outside for the kit to find."""
    made = mesh(owner, finish_name, bm, 180.0)
    data = made.data
    for polygon in data.polygons:
        want = up(polygon.center)
        if polygon.normal.z * want < 0:
            polygon.flip()
    data.update()


def winged(name, at, outline, camber):
    owner = part(name, at)
    dark, pale = wing(outline, 0.014, camber)
    flat(owner, "Iron", dark, lambda centre: 1)
    under = {round(camber(x), 4) for x, _, _ in outline}
    del under
    flat(owner, "White", pale, lambda centre: 1 if centre.z > camber(centre.x) else -1)


def gull_wing(at):
    winged(
        "gull_wing",
        at,
        [(0.0, -0.1, 0.1), (0.1, -0.12, 0.1), (0.22, -0.135, 0.085), (0.34, -0.14, 0.06)],
        lambda x: 0.22 * x - 0.28 * x * x,
    )


def gull_wing_tip(at):
    winged(
        "gull_wing_tip",
        at,
        [
            (0.0, -0.14, 0.06),
            (0.14, -0.11, 0.06),
            (0.28, -0.055, 0.065),
            (0.38, 0.0, 0.07),
            (0.44, 0.05, 0.075),
        ],
        lambda x: -0.12 * x * x,
    )


def gull_perched(at):
    owner = part("gull_perched", at)
    body = loft(
        [
            (-0.14, 0.27, 0.035, 0.04),
            (-0.1, 0.235, 0.062, 0.07),
            (0.0, 0.2, 0.076, 0.082),
            (0.1, 0.185, 0.06, 0.055),
            (0.2, 0.18, 0.035, 0.02),
            (0.29, 0.175, 0.04, 0.005),
        ]
    )
    neck = loft([(-0.1, 0.25, 0.045, 0.05), (-0.15, 0.31, 0.04, 0.045)], 12)
    head, bill, eyes = gull_head((0.0, -0.17, 0.335))
    mesh(owner, "White", join(body, neck, head), 60.0)
    wings = []
    for side in (-1, 1):
        one = loft(
            [
                (-0.08, 0.235, 0.012, 0.05),
                (0.02, 0.22, 0.02, 0.062),
                (0.16, 0.205, 0.016, 0.04),
                (0.36, 0.195, 0.004, 0.008),
            ],
            8,
        )
        wings.append(move(one, (side * 0.062, 0.0, 0.0)))
    mantle = loft(
        [(-0.06, 0.268, 0.05, 0.024), (0.05, 0.255, 0.056, 0.026), (0.18, 0.222, 0.03, 0.016)], 10
    )
    mesh(owner, "Iron", join(*wings, mantle, eyes), 60.0)
    legs = []
    for x in (-0.03, 0.03):
        legs.append(tube([(x, 0.02, 0.14), (x, 0.012, 0.006)], 0.005, 6))
        legs.append(prism([(x, 0.02), (x - 0.028, -0.045), (x + 0.028, -0.045)], 0.006, "Z"))
    mesh(owner, "Lane", join(bill, *legs), 60.0)


def build():
    clear()
    for index, make in enumerate(
        (
            barrel,
            fish_boxes,
            luggage,
            folded_chairs,
            steamer_chair,
            mop_bucket,
            trawl_net,
            coal_sacks,
            creels,
            rope_hank,
            rope_fender,
            ensign_staff,
            signal_mast,
            search_light,
            gull_body,
            gull_wing,
            gull_wing_tip,
            gull_perched,
        )
    ):
        make((index % 6 * SPACING, -(index // 6) * 3.0, 0.0))
    stage()
    print("deck_life: triangles", triangles())


build()
os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("deck_life: saved", OUT)
