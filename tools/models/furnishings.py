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
        (water_closet, bathtub, wash_basin, linen_shelves, bake_oven, wall_shelf)
    ):
        make((index * SPACING, 0.0, 0.0))
    stage()
    print("furnishings: triangles", triangles())


build()
if bpy.data.filepath != OUT:
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("furnishings: saved", OUT)
