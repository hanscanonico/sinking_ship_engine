"""The Titanic's washrooms, linen rooms and bakery furnished, built in Blender: exec this file in the
live Blender (it reads kit.py beside it), or run it headless, and it writes
art/models/furnishings/furnishings.blend, which tools/export_assets.py exports as
assets/models/furnishings.glb.

    blender -b --factory-startup -P tools/models/furnishings.py

A floor piece stands on its pivot, centred over it, its back to its wall along +Y and its front
toward -Y, made to the box its blocker is (the client scales it to the box: furniture_fittings):

water_closet  - 0.5 x 0.7 x 1.0: a glazed pan on its foot, a mahogany seat, a cistern on the wall
bathtub       - 1.7 x 0.75 x 0.6: a roll-top bath on four feet, its taps at its head
wash_basin    - 0.6 x 0.5 x 1.0: a glazed basin on its pedestal, a tiled splashback, two taps
linen_shelves - 1.0 x 0.5 x 1.15: an open press of deal, its shelves stacked with folded linen
bake_oven     - 1.6 x 1.2 x 1.2: a baker's oven, its iron front, two doors and their handles
gym_rower     - 2.0 x 0.7 x 0.6: a rowing machine, its sliding seat between two sculls
gym_cycle     - 1.5 x 0.5 x 1.2: a cycle racing machine on its stand, a dial before the rider
gym_horse     - 1.2 x 0.6 x 1.15: an electric horse, a saddle on a ram over its motor's housing

A wall piece has the wall's face as Y = 0 and stands out of it toward -Y:

wall_shelf    - 1.0 long, 0.25 out, 0.4 high: a shelf on two brackets, tins and jars on it
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    box,
    clear,
    cylinder,
    hexagon,
    join,
    lathe,
    mesh,
    move,
    part,
    stage,
    triangles,
    tube,
)

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(REPO, "art", "models", "furnishings", "furnishings.blend")

# How far apart the parts stand in the file, to be seen side by side.
SPACING = 2.0


def slab(x0, x1, y0, y1, z0, z1, bevel=0.0, segments=2):
    """A box between two corners."""
    return box(
        (x1 - x0, y1 - y0, z1 - z0),
        ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2),
        bevel,
        segments,
    )


def ring(outer_x, outer_y, inner_x, inner_y, z0, z1, bevel=0.0):
    """A rectangular frame round a middle: four slabs."""
    return join(
        slab(-outer_x, outer_x, -outer_y, -inner_y, z0, z1, bevel),
        slab(-outer_x, outer_x, inner_y, outer_y, z0, z1, bevel),
        slab(-outer_x, -inner_x, -inner_y, inner_y, z0, z1, bevel),
        slab(inner_x, outer_x, -inner_y, inner_y, z0, z1, bevel),
    )


def squashed(bm, across, deep):
    """A form turned about Z drawn out to other measures across (X) and deep (Y)."""
    bmesh.ops.scale(bm, vec=(across, deep, 1.0), verts=bm.verts)
    return bm


def tap(at, turned=0.0):
    """A pillar tap of nickel: its body, its spout out toward -Y, its cross head."""
    x, y, z = at
    body = cylinder(0.018, 0.07, 12, base=0.0)
    spout = tube([(0.0, 0.0, 0.05), (0.0, -0.05, 0.05), (0.0, -0.06, 0.035)], 0.008, 8)
    head = join(
        slab(-0.03, 0.03, -0.005, 0.005, 0.075, 0.085),
        slab(-0.005, 0.005, -0.03, 0.03, 0.075, 0.085),
        cylinder(0.006, 0.02, 8, base=0.065),
    )
    whole = join(body, spout, head)
    bmesh.ops.rotate(
        whole, cent=(0.0, 0.0, 0.0), matrix=Matrix.Rotation(turned, 3, "Z"), verts=whole.verts
    )
    return move(whole, (x, y, z))


def water_closet(at):
    """A glazed pan on its foot, a mahogany seat and lid raised against a low cistern, a flush pipe."""
    owner = part("water_closet", at)
    # The pan: a foot widening to a bowl, an oval under its rim, its back at the wall.
    pan = lathe(
        [
            (0.0, 0.0),
            (0.12, 0.0),
            (0.11, 0.06),
            (0.1, 0.18),
            (0.15, 0.32),
            (0.18, 0.38),
            (0.0, 0.38),
        ],
        24,
    )
    squashed(pan, 1.0, 1.35)
    move(pan, (0.0, -0.107, 0.0))
    trap = slab(-0.07, 0.07, 0.05, 0.3, 0.0, 0.3, 0.02)
    mesh(owner, "White", join(pan, trap), 40.0)
    # A seat: an oval ring of mahogany over the rim; its lid raised to lean on the cistern.
    seat = lathe([(0.12, 0.38), (0.19, 0.38), (0.19, 0.405), (0.12, 0.405), (0.12, 0.38)], 24)
    squashed(seat, 1.0, 1.3)
    move(seat, (0.0, -0.107, 0.0))
    lid = slab(-0.19, 0.19, 0.17, 0.2, 0.42, 0.9, 0.01)
    cistern = slab(-0.25, 0.25, 0.2, 0.35, 0.72, 1.0, 0.012)
    mesh(owner, "Wood", join(seat, lid, cistern), 40.0)
    # The flush pipe down from the cistern into the pan's back; the cistern's handle.
    pipe = tube([(0.0, 0.27, 0.72), (0.0, 0.27, 0.45), (0.0, 0.12, 0.36)], 0.018, 10)
    handle = tube([(0.18, 0.2, 0.95), (0.18, 0.15, 0.95), (0.18, 0.14, 0.9)], 0.007, 6)
    mesh(owner, "Bright", join(pipe, handle), 40.0)
    return owner


def bathtub(at):
    """A roll-top bath of enamelled iron on four feet, its taps on its rim at its head (+X)."""
    owner = part("bathtub", at)
    half_x, half_y = 0.85, 0.375
    wall = 0.05
    shell = ring(half_x - 0.01, half_y - 0.01, half_x - wall, half_y - wall, 0.12, 0.48, 0.008)
    bottom = slab(-(half_x - 0.04), half_x - 0.04, -(half_y - 0.04), half_y - 0.04, 0.12, 0.2, 0.01)
    rim = ring(half_x, half_y, half_x - wall - 0.01, half_y - wall - 0.01, 0.47, 0.515, 0.015)
    mesh(owner, "White", join(shell, bottom, rim), 35.0)
    feet = []
    for x in (-1, 1):
        for y in (-1, 1):
            foot = lathe([(0.0, 0.0), (0.045, 0.0), (0.03, 0.04), (0.035, 0.13), (0.0, 0.13)], 12)
            feet.append(move(foot, (x * (half_x - 0.12), y * (half_y - 0.08), 0.0)))
    mesh(owner, "Brass", join(*feet), 40.0)
    taps = [tap((half_x - 0.035, y * 0.1, 0.515), -math.pi / 2) for y in (-1, 1)]
    mesh(owner, "Bright", join(*taps), 40.0)
    return owner


def wash_basin(at):
    """A glazed basin on its pedestal, a splashback of tile behind it, its two taps."""
    owner = part("wash_basin", at)
    pedestal = lathe(
        [(0.0, 0.0), (0.12, 0.0), (0.11, 0.04), (0.07, 0.1), (0.06, 0.6), (0.1, 0.72), (0.0, 0.72)],
        20,
    )
    move(pedestal, (0.0, 0.05, 0.0))
    walls = ring(0.28, 0.25, 0.24, 0.21, 0.72, 0.86, 0.02)
    basin = slab(-0.25, 0.25, -0.22, 0.22, 0.72, 0.78, 0.02)
    back = slab(-0.3, 0.3, 0.22, 0.25, 0.72, 1.0, 0.008)
    mesh(owner, "White", join(pedestal, walls, basin, back), 40.0)
    taps = [tap((x * 0.12, 0.2, 0.86)) for x in (-1, 1)]
    mesh(owner, "Bright", join(*taps), 40.0)
    return owner


def linen_shelves(at):
    """An open press of scrubbed deal, three shelves, folded linen stacked on each."""
    owner = part("linen_shelves", at)
    half_x, half_y, top = 0.5, 0.25, 1.15
    sides = [
        slab(x * half_x - (0.02 if x > 0 else -0.02), x * half_x, -half_y, half_y, 0.0, top)
        for x in (-1, 1)
    ]
    back = slab(-half_x, half_x, half_y - 0.015, half_y, 0.0, top)
    boards = [
        slab(-half_x + 0.02, half_x - 0.02, -half_y, half_y - 0.015, z, z + 0.025)
        for z in (0.06, 0.4, 0.75, top - 0.025)
    ]
    plinth = slab(-half_x + 0.02, half_x - 0.02, -half_y, -half_y + 0.02, 0.0, 0.06)
    mesh(owner, "Tread", join(*sides, back, *boards, plinth), 40.0)
    stacks = []
    for index, z in enumerate((0.085, 0.425, 0.775)):
        for column in range(3):
            x = -0.3 + column * 0.3
            high = (0.16, 0.22, 0.12, 0.2, 0.25, 0.18, 0.14, 0.2, 0.23)[index * 3 + column]
            for fold in range(int(high / 0.04)):
                z0 = z + fold * 0.04
                stacks.append(
                    slab(x - 0.13, x + 0.13, -0.2, 0.18, z0 + 0.002, z0 + 0.038, 0.008, 1)
                )
    mesh(owner, "Linen", join(*stacks), 40.0)
    return owner


def bake_oven(at):
    """A baker's oven: an iron body, its front plated with two doors on their hinges, brass handles."""
    owner = part("bake_oven", at)
    half_x, half_y, top = 0.8, 0.6, 1.2
    body = slab(-half_x, half_x, -half_y + 0.04, half_y, 0.1, top - 0.04, 0.01)
    plinth = slab(-half_x + 0.03, half_x - 0.03, -half_y + 0.06, half_y - 0.03, 0.0, 0.1)
    crown = slab(-half_x, half_x, -half_y, half_y, top - 0.06, top, 0.012)
    mesh(owner, "Iron", join(body, plinth, crown), 40.0)
    front = slab(-half_x, half_x, -half_y, -half_y + 0.04, 0.1, top - 0.06, 0.006)
    doors = [
        slab(x - 0.3, x + 0.3, -half_y - 0.02, -half_y, 0.45, 0.9, 0.008) for x in (-0.38, 0.38)
    ]
    ash = slab(-0.5, 0.5, -half_y - 0.015, -half_y, 0.15, 0.3, 0.006)
    mesh(owner, "Plate", join(front, *doors, ash), 40.0)
    handles = [
        tube(
            [
                (x - 0.2, -half_y - 0.02, 0.8),
                (x - 0.2, -half_y - 0.06, 0.8),
                (x + 0.2, -half_y - 0.06, 0.8),
                (x + 0.2, -half_y - 0.02, 0.8),
            ],
            0.01,
            8,
        )
        for x in (-0.38, 0.38)
    ]
    mesh(owner, "Brass", join(*handles), 40.0)
    return owner


def turned(bm, angle, axis, about=(0.0, 0.0, 0.0)):
    """A form turned by an angle about an axis through a point."""
    bmesh.ops.rotate(bm, cent=about, matrix=Matrix.Rotation(angle, 3, axis), verts=bm.verts)
    return bm


def wheel(radius, tyre, spokes, hub=0.03):
    """A wheel about Y: its rim, its hub and its spokes."""
    rim = lathe(
        [
            (radius - tyre, -tyre / 2),
            (radius, -tyre / 2),
            (radius, tyre / 2),
            (radius - tyre, tyre / 2),
            (radius - tyre, -tyre / 2),
        ],
        32,
        "Y",
    )
    core = move(cylinder(hub, 0.08, 12, "Y", 0.004), (0.0, -0.04, 0.0))
    bars = []
    for index in range(spokes):
        angle = 2 * math.pi * index / spokes
        out = (math.cos(angle) * (radius - tyre / 2), 0.0, math.sin(angle) * (radius - tyre / 2))
        bars.append(tube([(0.0, 0.0, 0.0), out], 0.004, 5))
    return rim, join(core, *bars)


def gym_rower(at):
    """A rowing machine: two ash rails on iron feet, a sliding seat, a stretcher, two sculls on their riggers."""
    owner = part("gym_rower", at)
    rails = [slab(-1.0, 1.0, y - 0.03, y + 0.03, 0.14, 0.2, 0.006) for y in (-0.13, 0.13)]
    stretcher = turned(slab(0.5, 0.54, -0.2, 0.2, 0.2, 0.52, 0.006), -0.45, "Y", (0.52, 0.0, 0.2))
    deck = slab(-0.5, -0.14, -0.16, 0.16, 0.235, 0.26, 0.006)
    handles = [tube([(0.12, y * 0.33, 0.46), (-0.3, y * 0.12, 0.583)], 0.017, 10) for y in (-1, 1)]
    mesh(owner, "Tread", join(*rails, stretcher, deck, *handles), 40.0)
    feet = [slab(x - 0.035, x + 0.035, -0.35, 0.35, 0.0, 0.14, 0.012) for x in (-0.9, 0.9)]
    riggers = []
    for y in (-1, 1):
        riggers.append(
            tube([(0.12, y * 0.16, 0.2), (0.12, y * 0.33, 0.3), (0.12, y * 0.33, 0.48)], 0.012, 8)
        )
        riggers.append(tube([(0.4, y * 0.16, 0.2), (0.12, y * 0.33, 0.3)], 0.009, 6))
        riggers.append(slab(0.42, 0.62, y * 0.17 - 0.05, y * 0.17 + 0.05, 0.3, 0.32, 0.004))
    mesh(owner, "Iron", join(*feet, *riggers), 40.0)
    rams = []
    for y in (-1, 1):
        rams.append(tube([(0.8, y * 0.13, 0.23), (0.45, y * 0.25, 0.36)], 0.022, 10))
        rams.append(tube([(0.45, y * 0.25, 0.36), (0.16, y * 0.32, 0.44)], 0.008, 6))
    runners = [
        move(cylinder(0.02, 0.04, 10, "Y", 0.003), (x, y * 0.13 - 0.02, 0.22))
        for x in (-0.45, -0.19)
        for y in (-1, 1)
    ]
    mesh(owner, "Bright", join(*rams, *runners), 40.0)
    pad = slab(-0.48, -0.16, -0.15, 0.15, 0.26, 0.31, 0.02, 3)
    straps = [
        turned(
            slab(0.47, 0.5, y * 0.1 - 0.045, y * 0.1 + 0.045, 0.3, 0.42, 0.004),
            -0.45,
            "Y",
            (0.52, 0.0, 0.2),
        )
        for y in (-1, 1)
    ]
    mesh(owner, "Leather", join(pad, *straps), 40.0)
    return owner


def gym_cycle(at):
    """A cycle racing machine: a road frame on an iron stand, its wheel free to spin, a dial before the rider."""
    owner = part("gym_cycle", at)
    crank, hub, head, saddle = (
        (0.0, 0.0, 0.42),
        (-0.42, 0.0, 0.42),
        (0.42, 0.0, 0.9),
        (-0.14, 0.0, 0.9),
    )
    rim, spokes = wheel(0.33, 0.03, 16)
    move(rim, hub)
    move(spokes, hub)
    frame = [
        tube([crank, saddle, (-0.16, 0.0, 0.98)], 0.016, 10),
        tube([saddle, head], 0.016, 10),
        tube([head, crank], 0.018, 10),
        tube([(0.44, 0.0, 0.84), (0.46, 0.0, 1.02)], 0.02, 10),
    ]
    for y in (-0.05, 0.05):
        frame.append(tube([crank, (hub[0], y, hub[2])], 0.01, 8))
        frame.append(tube([saddle, (hub[0], y, hub[2])], 0.009, 8))
        frame.append(tube([(0.44, y, 0.86), (0.52, y, 0.5), (0.56, y, 0.06)], 0.011, 8))
    bars = tube(
        [
            (0.6, -0.2, 0.92),
            (0.62, -0.2, 1.0),
            (0.54, -0.19, 1.06),
            (0.5, -0.06, 1.06),
            (0.5, 0.06, 1.06),
            (0.54, 0.19, 1.06),
            (0.62, 0.2, 1.0),
            (0.6, 0.2, 0.92),
        ],
        0.011,
        8,
    )
    stem = tube([(0.46, 0.0, 1.02), (0.5, 0.0, 1.06)], 0.013, 8)
    ring = move(cylinder(0.1, 0.008, 24, "Y"), (0.0, -0.06, 0.42))
    cranks = [
        tube([(0.0, -0.07, 0.42), (0.12, -0.07, 0.31), (0.12, -0.11, 0.31)], 0.009, 6),
        tube([(0.0, 0.07, 0.42), (-0.12, 0.07, 0.53), (-0.12, 0.11, 0.53)], 0.009, 6),
        tube([(0.0, -0.075, 0.42), (0.0, 0.075, 0.42)], 0.014, 8),
    ]
    mesh(owner, "Bright", join(rim, spokes, bars, stem, ring, *cranks), 40.0)
    mesh(owner, "Signal", join(*frame), 40.0)
    stand = [slab(-0.75, 0.75, y - 0.03, y + 0.03, 0.0, 0.05, 0.008) for y in (-0.22, 0.22)] + [
        slab(x - 0.03, x + 0.03, -0.25, 0.25, 0.0, 0.06, 0.008) for x in (-0.66, 0.0, 0.66)
    ]
    props = [
        tube([(hub[0], y * 0.07, hub[2]), (hub[0] - 0.14, y * 0.22, 0.05)], 0.012, 8)
        for y in (-1, 1)
    ] + [
        tube([(hub[0], y * 0.07, hub[2]), (hub[0] + 0.14, y * 0.22, 0.05)], 0.012, 8)
        for y in (-1, 1)
    ]
    post = tube([(0.66, 0.0, 0.05), (0.66, 0.0, 1.02)], 0.014, 8)
    pedals = [
        slab(0.07, 0.17, -0.19, -0.11, 0.3, 0.32, 0.004),
        slab(-0.17, -0.07, 0.11, 0.19, 0.52, 0.54, 0.004),
    ]
    mesh(owner, "Iron", join(*stand, *props, post, *pedals), 40.0)
    seat = slab(-0.3, -0.04, -0.07, 0.07, 0.98, 1.03, 0.022, 3)
    grips = [tube([(0.6, y * 0.2, 0.92), (0.615, y * 0.2, 0.98)], 0.015, 8) for y in (-1, 1)]
    mesh(owner, "Leather", join(seat, *grips), 40.0)
    # The dial faces the rider (-X): a white face in a brass rim, its two hands.
    face = move(cylinder(0.13, 0.012, 28, "X"), (0.648, 0.0, 1.06))
    mesh(owner, "White", face, 40.0)
    bezel = move(
        lathe([(0.125, 0.0), (0.14, 0.0), (0.14, 0.03), (0.125, 0.03), (0.125, 0.0)], 28, "X"),
        (0.64, 0.0, 1.06),
    )
    mesh(owner, "Brass", bezel, 40.0)
    hands = [
        tube([(0.645, 0.0, 1.06), (0.645, 0.07, 1.13)], 0.004, 5),
        tube([(0.645, 0.0, 1.06), (0.645, -0.09, 1.09)], 0.004, 5),
    ]
    mesh(owner, "Letters", join(*hands), 40.0)
    return owner


def gym_horse(at):
    """An electric horse: a saddle on a ram over an iron housing, its motor beside, stirrups and a rein bar."""
    owner = part("gym_horse", at)
    foot = slab(-0.6, 0.6, -0.28, 0.28, 0.0, 0.07, 0.015)
    housing = slab(-0.26, 0.3, -0.2, 0.2, 0.07, 0.5, 0.02)
    cap = slab(-0.29, 0.33, -0.23, 0.23, 0.48, 0.53, 0.012)
    mesh(owner, "Iron", join(foot, housing, cap), 40.0)
    motor = move(cylinder(0.14, 0.26, 20, "X", 0.02), (-0.56, 0.0, 0.23))
    cradle = slab(-0.52, -0.34, -0.12, 0.12, 0.07, 0.12, 0.006)
    bolts = [move(hexagon(0.03, 0.012), (x, y, 0.07)) for x in (-0.53, 0.53) for y in (-0.23, 0.23)]
    mesh(owner, "Plate", join(motor, cradle, *bolts), 40.0)
    ram = cylinder(0.05, 0.36, 16, base=0.5)
    collar = cylinder(0.075, 0.05, 16, bevel=0.008, base=0.52)
    rein = tube([(0.33, 0.0, 0.5), (0.5, 0.0, 0.8), (0.5, 0.0, 1.131)], 0.016, 10)
    cross = tube([(0.5, -0.17, 1.131), (0.5, 0.17, 1.131)], 0.014, 10)
    irons = []
    for y in (-1, 1):
        irons.append(
            tube(
                [
                    (-0.07, y * 0.27, 0.36),
                    (-0.06, y * 0.27, 0.48),
                    (0.0, y * 0.27, 0.52),
                    (0.06, y * 0.27, 0.48),
                    (0.07, y * 0.27, 0.36),
                ],
                0.008,
                6,
            )
        )
        irons.append(slab(-0.075, 0.075, y * 0.27 - 0.03, y * 0.27 + 0.03, 0.345, 0.36, 0.003))
    mesh(owner, "Bright", join(ram, collar, rein, cross, *irons), 40.0)
    seat = lathe(
        [(0.0, 0.84), (0.2, 0.84), (0.27, 0.88), (0.26, 0.93), (0.16, 0.96), (0.0, 0.955)], 20
    )
    squashed(seat, 1.3, 0.62)
    pommel = move(
        lathe([(0.0, 0.0), (0.07, 0.0), (0.06, 0.1), (0.03, 0.15), (0.0, 0.155)], 14),
        (0.27, 0.0, 0.92),
    )
    cantle = slab(-0.36, -0.28, -0.13, 0.13, 0.92, 1.02, 0.03, 3)
    flaps = [
        slab(-0.16, 0.14, y * 0.165 - 0.012, y * 0.165 + 0.012, 0.62, 0.9, 0.01) for y in (-1, 1)
    ]
    leathers = [
        slab(-0.02, 0.02, y * 0.27 - 0.004, y * 0.27 + 0.004, 0.5, 0.86, 0.002) for y in (-1, 1)
    ]
    mesh(owner, "Leather", join(seat, pommel, cantle, *flaps, *leathers), 40.0)
    grips = [tube([(0.5, y * 0.17, 1.131), (0.5, y * 0.09, 1.131)], 0.019, 10) for y in (-1, 1)]
    mesh(owner, "Wood", join(*grips), 40.0)
    return owner


def wall_shelf(at):
    """A deal shelf on two iron brackets, tins and jars standing on it."""
    owner = part("wall_shelf", at)
    board = slab(-0.5, 0.5, -0.25, 0.0, 0.2, 0.225, 0.004)
    mesh(owner, "Tread", board, 40.0)
    brackets = []
    for x in (-0.38, 0.38):
        brackets.append(
            tube(
                [(x, -0.005, 0.0), (x, -0.005, 0.2), (x, -0.2, 0.2), (x, -0.005, 0.0)],
                0.008,
                6,
                closed=True,
            )
        )
    tins = [
        move(cylinder(r, h, 14, bevel=0.003), (x, -0.12, 0.225))
        for x, r, h in (
            (-0.4, 0.05, 0.14),
            (-0.27, 0.05, 0.14),
            (-0.12, 0.045, 0.1),
            (0.25, 0.055, 0.16),
        )
    ]
    mesh(owner, "Iron", join(*brackets, *tins), 40.0)
    jars = [
        move(cylinder(0.04, 0.17, 14, bevel=0.01), (x, -0.11, 0.225)) for x in (0.03, 0.13, 0.4)
    ]
    mesh(owner, "White", join(*jars), 40.0)
    return owner


def build():
    clear()
    for index, make in enumerate(
        (
            water_closet,
            bathtub,
            wash_basin,
            linen_shelves,
            bake_oven,
            wall_shelf,
            gym_rower,
            gym_cycle,
            gym_horse,
        )
    ):
        make((index * SPACING, 0.0, 0.0))
    stage()
    print("furnishings: triangles", triangles())


build()
if bpy.data.filepath != OUT:
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("furnishings: saved", OUT)
