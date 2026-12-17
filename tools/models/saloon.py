"""Her saloons laid for dinner and her pictures framed, built in Blender: exec this file in the live
Blender (it reads kit.py beside it), or run it headless, and it writes art/models/saloon/saloon.blend,
which tools/export_assets.py exports as assets/models/saloon.glb.

    blender -b --factory-startup -P tools/models/saloon.py

table_laid    - what stands on a dining table (props.glb's dining_table, in that part's own space, its
                cloth's top at 0.75): four covers of china, silver, a goblet and a folded napkin
                each, and a vase of carnations in the middle
picture_0..7  - a seascape in a gilt frame, 0.30 x 0.24 x 0.02 about its middle as cabins.glb's
                `picture` is, its back the wall's face at Y = 0: one to each cell of the atlas
                assets/textures/paintings (tools/paint_pictures.py)
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import box, clear, join, lathe, mesh, move, part, stage, triangles, tube  # noqa: E402

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(REPO, "art", "models", "saloon", "saloon.blend")

# The cloth's top on the table, and how far from its middle a plate lies.
TOP = 0.751
PLATE_OFF = 0.36

PICTURES = 8
COLUMNS = 4
ROWS = 2
HALF_WIDE = 0.15
HALF_HIGH = 0.12
# The frame's own width, round the canvas.
FRAME = 0.024


def turned(bm, degrees):
    matrix = Matrix.Rotation(math.radians(degrees), 4, "Z")
    return move(bm, matrix=matrix)


def plate(radius, rise):
    """A soup plate's section: foot, well, rim."""
    return lathe(
        [
            (0.0, 0.004),
            (radius * 0.55, 0.004),
            (radius * 0.66, rise * 0.75),
            (radius, rise),
            (radius * 0.99, rise + 0.003),
            (radius * 0.64, rise * 0.75 + 0.004),
            (radius * 0.54, 0.008),
            (0.0, 0.008),
        ],
        20,
    )


def rim(radius, rise):
    """The gilt line on a plate's rim."""
    return lathe([(radius * 0.93, rise + 0.0031), (radius * 0.985, rise + 0.0042)], 20)


def goblet():
    """A silver goblet: foot, stem and bowl."""
    return lathe(
        [
            (0.0, 0.0),
            (0.032, 0.0),
            (0.03, 0.003),
            (0.004, 0.008),
            (0.004, 0.07),
            (0.02, 0.082),
            (0.034, 0.105),
            (0.035, 0.13),
            (0.03, 0.15),
            (0.028, 0.15),
            (0.0, 0.09),
        ],
        14,
    )


def napkin():
    """A napkin folded to a mitre."""
    return lathe([(0.036, 0.0), (0.04, 0.02), (0.026, 0.07), (0.0, 0.12)], 5)


def fork(x):
    handle = box((0.008, 0.1, 0.003), (x, -0.035, 0.004), 0.001, 1)
    neck = box((0.02, 0.035, 0.003), (x, 0.03, 0.005), 0.001, 1)
    tines = [box((0.003, 0.04, 0.002), (x + o, 0.065, 0.005)) for o in (-0.0075, 0.0, 0.0075)]
    return join(handle, neck, *tines)


def knife(x):
    return join(
        box((0.011, 0.08, 0.005), (x, -0.045, 0.004), 0.0015, 1),
        box((0.014, 0.11, 0.002), (x, 0.05, 0.004), 0.0008, 1),
    )


def table_laid(at):
    owner = part("table_laid", at)
    china, gilt, silver, linen = [], [], [], []
    for side in range(4):
        turn = side * 90

        def put(bm, x, y, bag, turn=turn):
            bag.append(turned(move(bm, (x, y, TOP)), turn))

        put(plate(0.12, 0.018), 0.0, -PLATE_OFF, china)
        put(rim(0.12, 0.018), 0.0, -PLATE_OFF, gilt)
        put(plate(0.065, 0.01), -0.2, -PLATE_OFF + 0.06, china)
        put(rim(0.065, 0.01), -0.2, -PLATE_OFF + 0.06, gilt)
        put(move(napkin(), (0.0, 0.0, 0.009)), 0.0, -PLATE_OFF, linen)
        put(fork(-0.143), 0.0, -PLATE_OFF, silver)
        put(knife(0.143), 0.0, -PLATE_OFF, silver)
        put(knife(0.165), 0.0, -PLATE_OFF, silver)
        put(goblet(), 0.15, -PLATE_OFF + 0.15, silver)
    vase = lathe(
        [(0.0, 0.0), (0.034, 0.0), (0.03, 0.008), (0.014, 0.03), (0.02, 0.07), (0.016, 0.11)]
        + [(0.024, 0.135), (0.02, 0.134), (0.0, 0.11)],
        18,
    )
    silver.append(move(vase, (0.0, 0.0, TOP)))
    stems, reds, whites = [], [], []
    for index in range(9):
        around = index * 2.399
        out = 0.018 + 0.011 * math.sqrt(index) * 1.6
        high = 0.235 - out * 0.9 + 0.012 * (index % 3)
        x, y = math.cos(around) * out, math.sin(around) * out
        stems.append(
            tube([(x * 0.2, y * 0.2, TOP + 0.1), (x * 0.8, y * 0.8, TOP + high - 0.02)], 0.0018, 4)
        )
        bloom = lathe(
            [(0.004, -0.012), (0.012, 0.0), (0.021, 0.006), (0.016, 0.012), (0.018, 0.017)]
            + [(0.009, 0.02), (0.0, 0.018)],
            9,
        )
        (whites if index % 3 == 1 else reds).append(move(bloom, (x, y, TOP + high)))
    for index in range(6):
        around = index * 1.05 + 0.4
        x, y = math.cos(around), math.sin(around)
        leaf = [(x * r, y * r, TOP + z) for r, z in ((0.01, 0.13), (0.04, 0.165), (0.068, 0.15))]
        stems.append(tube(leaf, 0.004, 4))
    mesh(owner, "White", join(*china), 40.0)
    mesh(owner, "Brass", join(*gilt), 40.0)
    mesh(owner, "Silver", join(*silver), 40.0)
    mesh(owner, "Linen", join(*linen, *whites), 25.0)
    mesh(owner, "Baize", join(*stems), 40.0)
    mesh(owner, "Upholstery", join(*reds), 25.0)
    return owner


def frame():
    """A moulded frame, mitred: its section (in from the edge, out from the wall) run round."""
    section = [(0.0, 0.0), (0.0, 0.011), (0.004, 0.017), (0.009, 0.02), (0.013, 0.016)]
    section += [(0.017, 0.015), (0.02, 0.011), (FRAME, 0.009), (FRAME, 0.004)]
    bm = bmesh.new()
    rings = []
    for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        rings.append(
            [
                bm.verts.new((sx * (HALF_WIDE - into), -out, sz * (HALF_HIGH - into)))
                for into, out in section
            ]
        )
    for corner in range(4):
        here, there = rings[corner], rings[(corner + 1) % 4]
        for step in range(len(section) - 1):
            bm.faces.new((here[step], there[step], there[step + 1], here[step + 1]))
    return bm


def picture(index, at):
    owner = part("picture_%d" % index, at)
    mesh(owner, "Brass", frame(), 30.0)
    wide, high = HALF_WIDE - FRAME + 0.001, HALF_HIGH - FRAME + 0.001
    bm = bmesh.new()
    layer = bm.loops.layers.uv.verify()
    corners = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    face = bm.faces.new([bm.verts.new((x * wide, -0.005, z * high)) for x, z in corners])
    column, row = index % COLUMNS, index // COLUMNS
    for loop, (x, z) in zip(face.loops, corners):
        # A hair inside its cell, so a smaller copy takes nothing of its neighbour.
        u, v = 0.5 + x * 0.485, 0.5 + z * 0.485
        loop[layer].uv = ((column + u) / COLUMNS, 1.0 - (row + 1.0 - v) / ROWS)
    made = mesh(owner, "Painting", bm, 40.0, uv=False)
    # A lone face has no inside to be turned out of: the canvas looks out into the room.
    if made.data.polygons[0].normal.y > 0.0:
        made.data.flip_normals()
    return owner


def build():
    clear()
    table_laid((0.0, 0.0, 0.0))
    for index in range(PICTURES):
        picture(index, (1.5 + index * 0.5, 0.0, 0.0))
    stage()
    print("saloon: triangles", triangles())


build()
if bpy.data.filepath != OUT:
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("saloon: saved", OUT)
