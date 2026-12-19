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
wicker_chair  - 0.8 x 0.8 x 0.45 to its seat, its back to 0.9: a café's basket chair facing -Y, woven
                cane round a drum, a rolled rim to its back and arms, a green cushion
barber_chair  - 0.66 x 0.87 x 1.16: a barber's chair facing -Y, leather on an enamelled foot, its
                arms, its head rest, a nickel foot rest before it and its lever at its side

A wall piece has the wall's face as Y = 0 and stands out of it toward -Y:

wall_shelf    - 1.0 long, 0.25 out, 0.4 high: a shelf on two brackets, tins and jars on it
greatcoat     - 0.5 wide, 0.98 to 1.79 high, 0.11 out: a bridge coat hung on a brass hook, its skirt
                in folds, its sleeves at its sides, two rows of brass buttons (its pivot on the floor)
trellis       - 1.0 wide, 0.1 to 2.1 high, 0.05 out: a café's wall panel, to stand side by side: a
                lattice of green laths in its frame, ivy climbing it (its pivot on the floor)
brine_coil    - 1.0 wide, 0.5 high, 0.13 out: five brine pipes one over another on an iron bracket,
                hung high on a wall side by side, its pipes running on from one to the next (its
                pivot at its foot on the wall)
hung_carcass  - 0.36 wide, 0.22 deep, hanging 1.26 from its hook: a carcass of mutton in its muslin,
                its hind legs spread on a gambrel (its pivot at the top of its hook)
meat_rail     - 1.0 long, 0.2 down from the deckhead: an iron bar on two hangers for the hooks of
                hung meat (its pivot under the bar's middle)
switchboard   - 1.0 wide, 2.0 high, 0.2 out: a panel of her main switchboard, to stand side by side:
                marble in an iron frame stood off the wall, two meters, three double-pole knife
                switches, four fuses, a rheostat's wheel, bus bars behind its foot (its pivot on the floor)
"""

import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    arc,
    box,
    clear,
    cylinder,
    hexagon,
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


def barber_chair(at):
    """A barber's chair facing -Y: a leather seat, back and head rest on an enamelled foot, its arms,
    a nickel foot rest out before it, the lever that raises it at its side."""
    owner = part("barber_chair", at)
    mid = 0.04
    lean = -0.2
    foot = lathe(
        [
            (0.0, 0.0),
            (0.27, 0.0),
            (0.27, 0.025),
            (0.2, 0.06),
            (0.11, 0.1),
            (0.085, 0.16),
            (0.085, 0.3),
            (0.11, 0.34),
            (0.0, 0.34),
        ],
        28,
    )
    move(foot, (0.0, mid, 0.0))
    pan = slab(-0.255, 0.255, mid - 0.25, mid + 0.25, 0.44, 0.5, 0.015)
    frame = slab(-0.255, 0.255, 0.035, 0.07, -0.03, 0.5, 0.012)
    move(turned(frame, lean, "X"), (0.0, mid + 0.22, 0.56))
    mesh(owner, "White", join(foot, pan, frame), 40.0)

    ram = move(cylinder(0.05, 0.14, 18, base=0.32), (0.0, mid, 0.0))
    collar = move(cylinder(0.07, 0.03, 18, bevel=0.006, base=0.41), (0.0, mid, 0.0))
    bars = []
    for x in (-1, 1):
        bars.append(
            tube(
                [
                    (x * 0.16, mid - 0.24, 0.46),
                    (x * 0.16, mid - 0.34, 0.36),
                    (x * 0.16, mid - 0.4, 0.2),
                ],
                0.012,
                8,
            )
        )
        bars.append(
            tube(
                [
                    (x * 0.29, mid - 0.1, 0.47),
                    (x * 0.29, mid - 0.2, 0.6),
                    (x * 0.29, mid - 0.17, 0.765),
                ],
                0.015,
                8,
            )
        )
        bars.append(tube([(x * 0.29, mid + 0.17, 0.47), (x * 0.29, mid + 0.21, 0.765)], 0.015, 8))
    rest = slab(-0.2, 0.2, mid - 0.47, mid - 0.37, 0.17, 0.2, 0.006)
    lip = slab(-0.2, 0.2, mid - 0.47, mid - 0.455, 0.2, 0.225, 0.004)
    lever = tube([(0.24, mid + 0.1, 0.45), (0.31, mid + 0.1, 0.52), (0.31, mid, 0.69)], 0.011, 8)
    post = tube([(0.0, mid + 0.335, 1.0), (0.0, mid + 0.35, 1.09)], 0.012, 8)
    mesh(owner, "Bright", join(ram, collar, *bars, rest, lip, lever, post), 40.0)

    seat = slab(-0.24, 0.24, mid - 0.265, mid + 0.2, 0.495, 0.6, 0.035, 3)
    back = slab(-0.23, 0.23, -0.05, 0.04, 0.0, 0.5, 0.035, 3)
    move(turned(back, lean, "X"), (0.0, mid + 0.22, 0.56))
    head = slab(-0.1, 0.1, mid + 0.31, mid + 0.385, 1.06, 1.16, 0.03, 3)
    mesh(owner, "Leather", join(seat, back, head), 40.0)

    arms = [
        slab(x * 0.29 - 0.04, x * 0.29 + 0.04, mid - 0.22, mid + 0.25, 0.76, 0.8, 0.015, 3)
        for x in (-1, 1)
    ]
    knob = move(
        lathe([(0.0, 0.0), (0.016, 0.006), (0.02, 0.022), (0.012, 0.04), (0.0, 0.044)], 12),
        (0.31, mid, 0.68),
    )
    mesh(owner, "Wood", join(*arms, knob), 40.0)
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


# The greatcoat's cloth: columns across its front, rows from its hem to its collar.
COAT_COLUMNS = 32
COAT_ROWS = 20
COAT_WALL = 0.012


def coat_front(u, v):
    """A point of the coat's front: u from -1 (its left edge) to 1, v from 0 (its hem) to 1."""
    top = 1.752 - 0.085 * abs(u) ** 1.6
    hem = 0.985 + 0.012 * math.sin(7.3 * u + 0.6) + 0.01 * u * u
    half = 0.2 + 0.04 * (1.0 - v) ** 1.5
    swell = (0.045 + 0.02 * math.sin(math.pi * v)) * max(0.0, 1.0 - u * u) ** 0.6
    folds = 0.014 * (1.0 - v) ** 1.3 * math.sin(4.5 * math.pi * u + 1.3 * math.sin(2.1 * u))
    # Its left front lies over its right, as a man's coat buttons.
    lap = 0.006 * min(1.0, max(0.0, (u - 0.06) / 0.04))
    out = max(COAT_WALL, COAT_WALL + swell + folds + lap)
    return (half * u, -out, hem + (top - hem) * v)


def coat_at(x, z):
    """The coat's front under a place on it, for what is sewn there."""
    u, v = x / 0.21, 0.5
    for _ in range(12):
        px, _, pz = coat_front(u, v)
        u -= (px - x) / 0.21
        v -= (pz - z) / 0.77
    return coat_front(u, v)


def cloth(point, columns, rows, back):
    """A sheet of cloth as one closed piece: point(a, b) over 0 to 1, its edges turned in to back."""
    bm = bmesh.new()
    grid = [
        [bm.verts.new(point(column / columns, row / rows)) for column in range(columns + 1)]
        for row in range(rows + 1)
    ]
    for row in range(rows):
        for column in range(columns):
            bm.faces.new(
                (
                    grid[row][column],
                    grid[row][column + 1],
                    grid[row + 1][column + 1],
                    grid[row + 1][column],
                )
            )
    middle = sum((vert.co.x for vert in bm.verts), 0.0) / len(bm.verts)
    edge = [e for e in bm.edges if e.is_boundary]
    turned = bmesh.ops.extrude_edge_only(bm, edges=edge)["geom"]
    for vert in (item for item in turned if isinstance(item, bmesh.types.BMVert)):
        vert.co.x = middle + (vert.co.x - middle) * 0.96
        vert.co.y = back(vert.co)
    rim = [item for item in turned if isinstance(item, bmesh.types.BMEdge) and item.is_boundary]
    bmesh.ops.holes_fill(bm, edges=rim, sides=0)
    return bm


def coat_body():
    """Its front, turned back at its edges to a flat back on the wall."""
    return cloth(
        lambda a, b: coat_front(-1.0 + 2.0 * a, b), COAT_COLUMNS, COAT_ROWS, lambda at: -0.003
    )


def coat_flap(x, z, wide=0.12, high=0.045):
    """A pocket's flap lying on the cloth under it."""

    def point(a, b):
        px, py, pz = coat_at(x + (a - 0.5) * wide, z - b * high)
        return (px, py - 0.005 + 0.002 * b, pz)

    return cloth(point, 8, 3, lambda at: at.y + 0.004)


def coat_sleeve_at(side, t):
    """A sleeve's middle, how far across and how deep it is, t from its shoulder to its cuff."""
    cap = math.sqrt(min(1.0, t / 0.1))
    elbow = math.exp(-(((t - 0.52) / 0.09) ** 2))
    cuff = 0.004 if t > 0.86 else 0.0
    across = (0.05 - 0.011 * t + 0.003 * math.sin(23.0 * t) + 0.004 * elbow) * cap + cuff
    deep = (0.033 - 0.006 * t + 0.003 * math.sin(19.0 * t + 1.0) - 0.004 * elbow) * cap + cuff
    x = side * (0.178 + 0.03 * cap + 0.035 * t - 0.022 * t * t)
    y = -(0.045 + 0.016 * math.sin(math.pi * t) + 0.004 * elbow)
    z = 1.668 - 0.012 * cap - 0.585 * t
    return x, y, z, across, deep


def coat_sleeve(side):
    """A sleeve hung at the coat's side: rounded to its shoulder, creased at its elbow, cuffed."""
    rings, sides = 16, 10
    bm = bmesh.new()
    made = []
    for ring_ in range(rings):
        x, y, z, across, deep = coat_sleeve_at(side, ring_ / (rings - 1))
        made.append(
            [
                bm.verts.new(
                    (
                        x + across * math.cos(2 * math.pi * k / sides),
                        min(-0.004, y + deep * math.sin(2 * math.pi * k / sides)),
                        z,
                    )
                )
                for k in range(sides)
            ]
        )
    for lower, upper in zip(made, made[1:]):
        for k in range(sides):
            after = (k + 1) % sides
            bm.faces.new((lower[k], lower[after], upper[after], upper[k]))
    bm.faces.new(made[0])
    bm.faces.new(list(reversed(made[-1])))
    return bm


def greatcoat(at):
    """A bridge coat hung on a brass hook: its skirt in folds, its sleeves at its sides."""
    owner = part("greatcoat", at)
    brass = [
        tube([(0.0, -0.002, 1.765), (0.0, -0.04, 1.765), (0.0, -0.055, 1.785)], 0.006, 8),
        slab(-0.015, 0.015, -0.006, 0.0, 1.745, 1.79, 0.002, 1),
    ]
    for x in (-0.05, 0.05):
        for z in (1.54, 1.43, 1.32, 1.21):
            _, y, _ = coat_at(x, z)
            brass.append(move(cylinder(0.012, 0.007, 12, "-Y", 0.003), (x, y + 0.001, z)))
    for side in (-1, 1):
        for t in (0.9, 0.94, 0.98):
            x, y, z, across, deep = coat_sleeve_at(side, t)
            brass.append(
                move(
                    cylinder(0.006, 0.005, 8, "-Y", 0.002),
                    (x + side * 0.55 * across, y - 0.82 * deep, z),
                )
            )
    mesh(owner, "Brass", join(*brass), 35.0)
    serge = [coat_body(), coat_sleeve(-1), coat_sleeve(1)]
    serge += [coat_flap(side * 0.125, 1.2) for side in (-1, 1)]
    # Its lapels turned back on its chest, and its collar laid over them round the hook.
    for side in (-1, 1):
        lapel = prism(
            [
                (side * 0.012, 1.6),
                (side * 0.078, 1.665),
                (side * 0.102, 1.702),
                (side * 0.086, 1.727),
                (side * 0.03, 1.742),
            ]
            if side > 0
            else [
                (side * 0.03, 1.742),
                (side * 0.086, 1.727),
                (side * 0.102, 1.702),
                (side * 0.078, 1.665),
                (side * 0.012, 1.6),
            ],
            0.007,
            "-Y",
            0.003,
            1,
        )
        serge.append(move(lapel, (0.0, -0.078 - (0.006 if side > 0 else 0.0), 0.0)))
    collar = prism(
        [
            (-0.104, 1.7),
            (-0.062, 1.713),
            (0.0, 1.732),
            (0.062, 1.713),
            (0.104, 1.7),
            (0.094, 1.732),
            (0.07, 1.759),
            (0.036, 1.775),
            (0.0, 1.78),
            (-0.036, 1.775),
            (-0.07, 1.759),
            (-0.094, 1.732),
        ],
        0.008,
        "-Y",
        0.003,
        1,
    )
    serge.append(move(collar, (0.0, -0.09, 0.0)))
    mesh(owner, "Serge", join(*serge), 40.0)
    return owner


def wicker_chair(at):
    """A basket chair of woven cane: a drum to its seat, a back curving round into its arms."""
    owner = part("wicker_chair", at)
    drum = lathe([(0.0, 0.0), (0.33, 0.0), (0.36, 0.03), (0.385, 0.4), (0.0, 0.4)], 20)
    # The back and arms: a wall round the seat, open to the front, highest behind the sitter.
    wall = bmesh.new()
    steps = 24
    rings = []
    for step in range(steps + 1):
        turned = math.radians(-35.0 + 250.0 * step / steps)
        behind = 0.5 + 0.5 * math.sin(turned)
        top = 0.62 + 0.28 * behind**1.5
        lean = 1.0 + 0.06 * behind
        rings.append(
            [
                wall.verts.new((radius * math.cos(turned), radius * math.sin(turned), height))
                for radius, height in (
                    (0.385, 0.38),
                    (0.4 * lean, top),
                    (0.365 * lean, top),
                    (0.35, 0.38),
                )
            ]
        )
    for before, after in zip(rings, rings[1:]):
        for index in range(4):
            beyond = (index + 1) % 4
            wall.faces.new((before[index], after[index], after[beyond], before[beyond]))
    wall.faces.new(rings[0])
    wall.faces.new(list(reversed(rings[-1])))
    rim = tube(
        [
            (
                0.383 * (1.0 + 0.06 * (0.5 + 0.5 * math.sin(turned))) * math.cos(turned),
                0.383 * (1.0 + 0.06 * (0.5 + 0.5 * math.sin(turned))) * math.sin(turned),
                0.62 + 0.28 * (0.5 + 0.5 * math.sin(turned)) ** 1.5,
            )
            for turned in (math.radians(-35.0 + 250.0 * step / steps) for step in range(steps + 1))
        ],
        0.024,
        6,
    )
    mesh(owner, "Canvas", join(drum, wall, rim), 50.0)
    hoops = [
        tube(arc((0.0, 0.0, z), 0.34 + 0.115 * z, 0.0, 360.0, 20, "XY")[:-1], 0.009, 4, closed=True)
        for z in (0.07, 0.2, 0.33)
    ]
    mesh(owner, "Hemp", join(*hoops), 40.0)
    cushion = lathe(
        [(0.0, 0.4), (0.33, 0.4), (0.345, 0.42), (0.345, 0.45), (0.32, 0.47), (0.0, 0.47)], 20
    )
    mesh(owner, "Baize", cushion, 50.0)
    return owner


# The trellis's lattice: its laths' pitch across, and the box they are cut to.
LATH_PITCH = 0.24
LATTICE = (-0.48, 0.48, 0.12, 2.08)


def lath(low, high, rising):
    """A lath from x = low to high, climbing at 45 degrees or falling, through (low, its z there)."""
    (xa, za), (xb, zb) = low, high
    length = math.hypot(xb - xa, zb - za)
    made = slab(-length / 2, length / 2, -0.009, -0.002, -0.0125, 0.0125)
    turned = -math.pi / 4 if rising else math.pi / 4
    bmesh.ops.rotate(
        made, cent=(0.0, 0.0, 0.0), matrix=Matrix.Rotation(turned, 3, "Y"), verts=made.verts
    )
    return move(made, ((xa + xb) / 2, 0.0, (za + zb) / 2))


def lattice():
    """Laths crossing at right angles, cut to the box: a whole number of them across a panel."""
    x0, x1, z0, z1 = LATTICE
    laths = []
    steps = int((x1 - x0 + z1 - z0) / LATH_PITCH) + 2
    for step in range(-steps, steps + 1):
        cut = (step + 0.5) * LATH_PITCH
        # Rising: z = x - cut. Falling: z = cut - x.
        low, high = max(x0, z0 + cut), min(x1, z1 + cut)
        if high - low > 0.03:
            laths.append(lath((low, low - cut), (high, high - cut), True))
        low, high = max(x0, cut - z1), min(x1, cut - z0)
        if high - low > 0.03:
            laths.append(lath((low, cut - low), (high, cut - high), False))
    return laths


def ivy_leaf(at, size, turned, tipped):
    """A leaf lying nearly flat on the lattice: its stalk at `at`, its tip `turned` round from up."""
    outline = [(0.0, 0.0), (0.45, 0.3), (0.3, 0.75), (0.0, 1.0), (-0.3, 0.75), (-0.45, 0.3)]
    leaf = prism([(a * size, b * size) for a, b in outline], 0.004, "-Y")
    place = (
        Matrix.Translation(at) @ Matrix.Rotation(turned, 4, "Y") @ Matrix.Rotation(tipped, 4, "X")
    )
    return move(leaf, matrix=place)


def trellis(at):
    """A café's wall panel: green laths crossed in a frame, a stem of ivy climbing it in leaf."""
    owner = part("trellis", at)
    frame = [
        slab(-0.5, -0.47, -0.014, 0.0, 0.1, 2.1),
        slab(0.47, 0.5, -0.014, 0.0, 0.1, 2.1),
        slab(-0.47, 0.47, -0.014, 0.0, 0.1, 0.13),
        slab(-0.47, 0.47, -0.014, 0.0, 2.07, 2.1),
    ]
    mesh(owner, "Celadon", join(*frame, *lattice()), 40.0)
    # The same leaves every time: a seed of its own.
    chance = random.Random(11)
    climb = []
    leaves = []
    for step in range(13):
        along = step / 12.0
        x = 0.24 * math.sin(2.3 * math.pi * along + 0.5) - 0.06 * along
        climb.append((x, -0.02, 0.1 + 1.86 * along))
    for index in range(24):
        along = (index + chance.random() * 0.6) / 24.0
        spot = climb[min(int(along * 12.0), 11)]
        side = 1.0 if index % 2 else -1.0
        reach = 0.03 + 0.09 * chance.random()
        at_leaf = (
            spot[0] + side * reach,
            -0.028 - 0.012 * chance.random(),
            spot[2] + 0.1 * chance.random(),
        )
        leaves.append(
            ivy_leaf(
                at_leaf,
                0.075 + 0.045 * chance.random(),
                side * (0.5 + 1.4 * chance.random()),
                0.35 * (chance.random() - 0.5),
            )
        )
    mesh(owner, "Tread", tube(climb, 0.007, 5), 40.0)
    mesh(owner, "Baize", join(*leaves), 40.0)
    return owner


def brine_coil(at):
    """Five brine pipes one over another on an iron bracket, a flanged joint in every other one."""
    owner = part("brine_coil", at)
    pipes = []
    iron = [slab(-0.025, 0.025, -0.05, 0.0, 0.0, 0.5), slab(-0.03, 0.03, -0.13, -0.05, 0.0, 0.03)]
    for row in range(5):
        z = 0.08 + 0.09 * row
        pipes.append(tube([(-0.5, -0.085, z), (0.5, -0.085, z)], 0.024, 8))
        iron.append(slab(-0.02, 0.02, -0.115, -0.05, z - 0.032, z - 0.024))
        joint = -0.27 if row % 2 else 0.27
        pipes.append(move(cylinder(0.04, 0.03, 10, "X"), (joint - 0.015, -0.085, z)))
    mesh(owner, "White", join(*pipes), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def hung_carcass(at):
    """A carcass in muslin hung by its hind legs: a hook, a gambrel, two shanks and the body."""
    owner = part("hung_carcass", at)
    flat = Matrix.Diagonal((1.0, 0.62, 1.0, 1.0))
    body = lathe(
        [
            (0.0, -0.4),
            (0.085, -0.42),
            (0.14, -0.52),
            (0.17, -0.7),
            (0.175, -0.9),
            (0.15, -1.06),
            (0.1, -1.18),
            (0.045, -1.25),
            (0.0, -1.26),
        ],
        12,
    )
    cloth = [move(body, matrix=flat)]
    for side in (-1.0, 1.0):
        leg = lathe([(0.0, 0.0), (0.024, 0.0), (0.036, -0.14), (0.062, -0.34), (0.0, -0.36)], 8)
        lean = Matrix.Translation((side * 0.125, 0.0, -0.16)) @ Matrix.Rotation(
            side * math.radians(11.0), 4, "Y"
        )
        cloth.append(move(move(leg, matrix=flat), matrix=lean))
    mesh(owner, "Linen", join(*cloth), 50.0)
    ties = [move(cylinder(0.03, 0.02, 8), (side * 0.118, 0.0, -0.215)) for side in (-1.0, 1.0)]
    mesh(owner, "Hemp", join(*ties), 40.0)
    hook = tube(
        [
            (0.0, 0.03, -0.05),
            (0.0, 0.03, -0.015),
            (0.0, 0.0, 0.0),
            (0.0, -0.022, -0.02),
            (0.0, 0.0, -0.06),
            (0.0, 0.0, -0.15),
        ],
        0.006,
        5,
    )
    gambrel = tube([(-0.15, 0.0, -0.15), (0.15, 0.0, -0.15)], 0.009, 5)
    mesh(owner, "Iron", join(hook, gambrel), 40.0)
    return owner


def meat_rail(at):
    """A flat iron bar on edge, hung from the deckhead by two straps."""
    owner = part("meat_rail", at)
    iron = [slab(-0.5, 0.5, -0.005, 0.005, 0.0, 0.045)]
    for x in (-0.3, 0.3):
        iron.append(slab(x - 0.016, x + 0.016, -0.004, 0.004, 0.04, 0.2))
        iron.append(slab(x - 0.04, x + 0.04, -0.03, 0.03, 0.194, 0.2))
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def meter(x, z, front, lean):
    """A round meter standing out of a panel's face: its rim, its dial, its scale and its needle."""
    rim = move(
        lathe(
            [
                (0.082, 0.0),
                (0.1, 0.0),
                (0.1, 0.04),
                (0.094, 0.048),
                (0.082, 0.048),
                (0.082, 0.0),
            ],
            16,
            "-Y",
        ),
        (x, front, z),
    )
    hub = move(cylinder(0.008, 0.012, 8, "-Y"), (x, front - 0.026, z - 0.03))
    dial = move(cylinder(0.083, 0.026, 16, "-Y"), (x, front, z))
    scale = tube(arc((x, front - 0.027, z - 0.03), 0.07, 40.0, 140.0, 6), 0.0025, 3)
    needle = slab(-0.003, 0.003, -0.002, 0.002, 0.0, 0.074)
    bmesh.ops.rotate(
        needle, cent=(0.0, 0.0, 0.0), matrix=Matrix.Rotation(lean, 3, "Y"), verts=needle.verts
    )
    move(needle, (x, front - 0.031, z - 0.03))
    return [rim, hub], [dial], [scale, needle]


def knife_switch(x, z, front):
    """A double-pole knife switch, shut: two blades in their clips, an ebonite bar and handle."""
    brass = []
    for pole in (-0.045, 0.045):
        at = x + pole
        brass.append(slab(at - 0.015, at + 0.015, front - 0.034, front, z - 0.11, z - 0.07))
        brass.append(slab(at - 0.015, at + 0.015, front - 0.034, front, z + 0.07, z + 0.11))
        brass.append(slab(at - 0.005, at + 0.005, front - 0.05, front - 0.02, z - 0.095, z + 0.135))
    bar = slab(x - 0.068, x + 0.068, front - 0.062, front - 0.036, z + 0.118, z + 0.142)
    handle = move(cylinder(0.013, 0.09, 8, "-Y"), (x, front - 0.058, z + 0.13))
    return brass, [bar, handle]


def switchboard(at):
    """A panel of her main switchboard: marble in an iron frame stood off its wall, two meters over
    three knife switches, a row of fuses and a rheostat's wheel; two bus bars run behind its foot."""
    owner = part("switchboard", at)
    front = -0.1
    face = front - 0.03
    iron = [
        slab(-0.5, -0.46, front, 0.0, 0.0, 2.0),
        slab(0.46, 0.5, front, 0.0, 0.0, 2.0),
        slab(-0.46, 0.46, front, 0.0, 1.96, 2.0),
        slab(-0.46, 0.46, front, 0.0, 0.4, 0.44),
        slab(-0.46, 0.46, front, 0.0, 0.0, 0.05),
    ]
    white = [slab(-0.46, 0.46, face, front + 0.005, 0.44, 1.96, 0.004, 1)]
    brass = []
    for x, lean in ((-0.23, 0.5), (0.23, -0.3)):
        rims, dials, marks = meter(x, 1.72, face, lean)
        brass += rims
        white += dials
        iron += marks
        brass.append(slab(x - 0.06, x + 0.06, face - 0.005, face, 1.555, 1.585))
    for x in (-0.29, 0.0, 0.29):
        blades, grips = knife_switch(x, 1.27, face)
        brass += blades
        iron += grips
    for x in (-0.33, -0.11, 0.11, 0.33):
        iron.append(slab(x - 0.035, x + 0.035, face - 0.03, face, 0.87, 1.01))
        for z in (0.885, 0.97):
            brass.append(slab(x - 0.02, x + 0.02, face - 0.04, face - 0.03, z, z + 0.025))
    wheel = (0.0, face - 0.06, 0.64)
    iron.append(move(cylinder(0.11, 0.008, 16, "-Y"), (0.0, face, 0.64)))
    brass.append(move(cylinder(0.02, 0.07, 8, "-Y"), (0.0, face, 0.64)))
    brass.append(tube(arc(wheel, 0.085, 0.0, 360.0, 16)[:-1], 0.008, 6, closed=True))
    for spoke in range(4):
        turned = math.radians(45.0 + 90.0 * spoke)
        rim = (0.085 * math.cos(turned), wheel[1], 0.64 + 0.085 * math.sin(turned))
        brass.append(tube([wheel, rim], 0.005, 4))
    for x in (-0.42, 0.42):
        for z in (0.5, 1.9):
            brass.append(move(hexagon(0.022, 0.012, "-Y"), (x, face, z)))
    for z in (0.16, 0.28):
        brass.append(tube([(-0.5, -0.05, z), (0.5, -0.05, z)], 0.012, 6))
        for x in (-0.3, 0.3):
            white.append(move(cylinder(0.02, 0.04, 6, "-Y"), (x, 0.0, z)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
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
            greatcoat,
            barber_chair,
            switchboard,
            trellis,
            wicker_chair,
            brine_coil,
            hung_carcass,
            meat_rail,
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
