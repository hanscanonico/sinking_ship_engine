"""The bonuses aboard, one model to each kind, built in Blender: exec this file in the live
Blender (it reads kit.py beside it), or run it headless, and it writes
art/models/bonuses/bonuses.blend, which tools/export_assets.py exports as assets/models/bonuses.glb.

    blender -b --factory-startup -P tools/models/bonuses.py

A part is named bonus_ICON for the icon of the kind it draws (data/bonuses/NAME.json's "icon"):
the client draws a kind by the part of its icon, fitted into the kind's size (its radius round,
its height up), and a kind whose icon has none as the plain cylinder it was. Each stands on its
pivot, the deck under the bonus's spot, about 30 cm each way. Its Glow pieces are painted at run
time in the kind's mark and lit by it, so the kinds still read by their colours across a deck.

bonus_heart  - Double life: a cork life jacket of 1912, its blocks in white canvas, its tapes red
bonus_jump   - High jump: a coiled steel spring between a wooden foot and a painted cap
bonus_anchor - Steady: an Admiralty anchor stood on its crown, its palms painted
bonus_arm    - Strong arms: a ball dumbbell lying on the deck, gold bands on its grip and bells
bonus_foot   - Sure footing: a laced leather boot on a dark sole, its laces green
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
    arc,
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
OUT = os.path.join(REPO, "art", "models", "bonuses", "bonuses.blend")

# How far apart the parts stand in the file, to be seen side by side.
SPACING = 0.45


def loft(sections, caps=True):
    """A solid through closed sections of as many points each, one after another."""
    bm = bmesh.new()
    rings = [[bm.verts.new(point) for point in section] for section in sections]
    count = len(sections[0])
    for lower, upper in zip(rings, rings[1:]):
        for index in range(count):
            after = (index + 1) % count
            bm.faces.new((lower[index], lower[after], upper[after], upper[index]))
    if caps:
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
    return bm


def placed(bm, x_axis, y_axis, z_axis, at):
    """A form made about the origin laid along other axes, its origin at a point."""
    frame = Matrix(
        (
            (x_axis[0], y_axis[0], z_axis[0], at[0]),
            (x_axis[1], y_axis[1], z_axis[1], at[1]),
            (x_axis[2], y_axis[2], z_axis[2], at[2]),
            (0.0, 0.0, 0.0, 1.0),
        )
    )
    return move(bm, matrix=frame)


def ball(radius, centre, rings=10, segments=20):
    """A sphere."""
    profile = [
        (radius * math.sin(math.pi * k / rings), -radius * math.cos(math.pi * k / rings))
        for k in range(rings + 1)
    ]
    return move(lathe(profile, segments, "Z"), centre)


def life_jacket(at):
    """Two panels of cork blocks, a chest's depth apart, joined over the shoulders by tapes and
    tied about the waist: the jacket as it hangs on its wearer, nobody in it."""
    owner = part("bonus_heart", at)
    blocks = []
    rows = (0.045, 0.125, 0.205)
    for depth in (-0.065, 0.065):
        for x in (-0.058, 0.058):
            for z in rows:
                blocks.append(
                    box((0.104, 0.05, 0.074), (x, depth, z + 0.0), bevel=0.012, segments=3)
                )
    # The collar's blocks over the top row, narrower, leaving the neck between them.
    for depth in (-0.065, 0.065):
        for x in (-0.07, 0.07):
            blocks.append(box((0.07, 0.048, 0.05), (x, depth, 0.268), bevel=0.012, segments=3))
    mesh(owner, "Linen", join(*blocks))

    tapes = []
    # Over each shoulder, from the front collar to the back.
    for x in (-0.07, 0.07):
        tapes.append(tube(arc((x, 0.0, 0.285), 0.07, 0.0, 180.0, 14, plane="YZ"), 0.01, 8))
    # About the waist, outside both panels, and its bow's two loops at the front.
    waist = [
        Vector((0.118 * math.cos(a), 0.098 * math.sin(a), 0.165))
        for a in (2.0 * math.pi * k / 40 for k in range(40))
    ]
    tapes.append(tube(waist, 0.009, 8, closed=True))
    for side in (-1.0, 1.0):
        loop = [
            Vector(
                (
                    side * (0.006 + 0.028 * (1 - math.cos(a))),
                    -0.105 - 0.004 * math.sin(a),
                    0.165 + 0.02 * math.sin(a),
                )
            )
            for a in (2.0 * math.pi * k / 16 for k in range(16))
        ]
        tapes.append(tube(loop, 0.006, 6, closed=True))
    mesh(owner, "Glow", join(*tapes))
    return owner


def spring(at):
    """A compression spring of round bar, its ends ground flat, on a turned wooden foot and under
    a painted cap."""
    owner = part("bonus_jump", at)
    mesh(owner, "Wood", cylinder(0.12, 0.03, 32, bevel=0.006))
    turns, low, high, coil, bar = 5.0, 0.03 + 0.013, 0.255 - 0.013, 0.085, 0.013
    steps = int(turns * 24)
    points = []
    for step in range(steps + 1):
        share = step / steps
        angle = 2.0 * math.pi * turns * share
        # The first and last quarter turn lie level: a spring's closed ends.
        rise = min(max((share * turns - 0.25) / (turns - 0.5), 0.0), 1.0)
        points.append(
            Vector((coil * math.cos(angle), coil * math.sin(angle), low + (high - low) * rise))
        )
    mesh(owner, "Bright", tube(points, bar, 10))
    mesh(owner, "Glow", cylinder(0.105, 0.03, 32, bevel=0.008, base=0.255))
    return owner


def anchor(at):
    """An Admiralty anchor stood on its crown: its shank up to the ring, the stock across it
    near the top, the arms swept up either side to their palms."""
    owner = part("bonus_anchor", at)
    bar = 0.017
    # The arms' arc, its foot on the deck.
    centre, sweep = Vector((0.0, 0.0, 0.117)), 0.1
    arms = arc(centre, sweep, 200.0, 340.0, 20, plane="XZ")
    iron = [
        tube(arms, bar, 10),
        lathe([(0.0, 0.02), (0.021, 0.02), (0.018, 0.12), (0.014, 0.25), (0.0, 0.258)], 14, "Z"),
        tube([Vector((0.0, -0.11, 0.228)), Vector((0.0, 0.11, 0.228))], 0.0095, 10),
        ball(0.017, (0.0, -0.112, 0.228), 8, 12),
        ball(0.017, (0.0, 0.112, 0.228), 8, 12),
        tube(
            arc((0.0, 0.0, 0.277), 0.022, 0.0, 360.0, 24, plane="XZ")[:-1], 0.0075, 8, closed=True
        ),
        ball(0.026, (0.0, 0.0, 0.026), 8, 14),
    ]
    mesh(owner, "Iron", join(*iron))
    palms = []
    for end in (200.0, 340.0):
        angle = math.radians(end)
        tip = centre + Vector((sweep * math.cos(angle), 0.0, sweep * math.sin(angle)))
        # Along the arm toward its tip, across the arm's plane, and out of the palm's face.
        along = Vector((-math.sin(angle), 0.0, math.cos(angle))) * (1.0 if end > 270.0 else -1.0)
        across = Vector((0.0, 1.0, 0.0))
        face = along.cross(across)
        outline = [
            (-0.04, 0.0),
            (0.0, 0.042),
            (0.048, 0.022),
            (0.068, 0.0),
            (0.048, -0.022),
            (0.0, -0.042),
        ]
        palm = prism(outline, 0.012, "Z", bevel=0.003, segments=1)
        palms.append(placed(palm, along, across, face, tip - along * 0.012))
    mesh(owner, "Glow", join(*palms))
    return owner


def dumbbell(at):
    """A ball dumbbell lying on the deck: two cast bells on a steel bar, the grip and a band
    round each bell painted."""
    owner = part("bonus_arm", at)
    bell, reach, band = 0.058, 0.1, 0.006
    # It lies on its bands, which stand a little proud of the bells.
    lift = bell + band * 0.5
    iron = [ball(bell, (side * reach, 0.0, lift), 12, 24) for side in (-1.0, 1.0)]
    iron += [
        lathe([(0.0, 0.0), (0.024, 0.0), (0.024, 0.012), (0.0, 0.012)], 20, "X") for _ in (0, 1)
    ]
    move(iron[2], (reach - bell - 0.006, 0.0, lift))
    move(iron[3], (-reach + bell - 0.006, 0.0, lift))
    mesh(owner, "Iron", join(*iron))
    mesh(
        owner,
        "Bright",
        move(
            lathe([(0.0, -0.06), (0.013, -0.06), (0.013, 0.06), (0.0, 0.06)], 16, "X"),
            (0.0, 0.0, lift),
        ),
    )
    bands = [
        move(
            lathe([(0.0, -0.035), (0.016, -0.035), (0.016, 0.035), (0.0, 0.035)], 16, "X"),
            (0.0, 0.0, lift),
        )
    ]
    for side in (-1.0, 1.0):
        band_ = tube(
            arc((0.0, 0.0, 0.0), bell - band * 0.5, 0.0, 360.0, 32, plane="YZ")[:-1],
            band,
            8,
            closed=True,
        )
        bands.append(move(band_, (side * reach, 0.0, lift)))
    mesh(owner, "Glow", join(*bands))
    return owner


# A boot's last, heel to toe: (x, half width, height of the upper over the sole).
LAST = [
    (-0.128, 0.022, 0.045),
    (-0.124, 0.033, 0.066),
    (-0.112, 0.041, 0.078),
    (-0.085, 0.044, 0.082),
    (-0.045, 0.043, 0.085),
    (-0.005, 0.045, 0.075),
    (0.035, 0.050, 0.058),
    (0.075, 0.052, 0.048),
    (0.105, 0.050, 0.042),
    (0.125, 0.043, 0.036),
    (0.14, 0.032, 0.029),
    (0.149, 0.016, 0.018),
]
SOLE = 0.024
SHAFT_AT, SHAFT_TOP = -0.074, 0.215


def boot(at):
    """A laced leather boot of a deckhand's on a thick dark sole, its shaft up over the ankle."""
    owner = part("bonus_foot", at)
    outline = [(x, -(w + 0.006)) for x, w, _ in LAST] + [
        (x, w + 0.006) for x, w, _ in reversed(LAST)
    ]
    sole = prism(outline, SOLE, "Z", bevel=0.004, segments=2)
    mesh(owner, "Coal", move(sole, (0.0, 0.0, SOLE / 2)))

    sections = []
    for x, w, h in LAST:
        section = []
        for k in range(17):
            t = math.pi * k / 16
            c, s = math.cos(t), math.sin(t)
            section.append(
                (x, w * math.copysign(abs(c) ** 0.6, c), SOLE - 0.002 + h * abs(s) ** 0.8)
            )
        sections.append(section)
    upper = loft(sections)
    shaft = lathe(
        [
            (0.0, 0.03),
            (0.046, 0.03),
            (0.047, 0.12),
            (0.045, SHAFT_TOP),
            (0.039, SHAFT_TOP),
            (0.039, SHAFT_TOP - 0.025),
            (0.0, SHAFT_TOP - 0.025),
        ],
        20,
        "Z",
    )
    move(
        shaft,
        matrix=Matrix.Translation((SHAFT_AT, 0.0, 0.0)) @ Matrix.Diagonal((1.0, 0.92, 1.0, 1.0)),
    )
    heel_tab = box((0.012, 0.022, 0.04), (SHAFT_AT - 0.047, 0.0, SHAFT_TOP - 0.004), bevel=0.004)
    mesh(owner, "Leather", join(upper, shaft, heel_tab))

    # The laces crossed up the shaft's front and over the instep, and a bow at the top.
    front = SHAFT_AT + 0.046
    eyelets = [
        (front + 0.004 + 0.016 * (5 - k) / 5 * 1.4, 0.019, 0.1 + 0.022 * k) for k in range(6)
    ]
    laces = []
    for (x0, y0, z0), (x1, y1, z1) in zip(eyelets, eyelets[1:]):
        laces.append(tube([Vector((x0, -y0, z0)), Vector((x1, y1, z1))], 0.0035, 6))
        laces.append(tube([Vector((x0, y0, z0)), Vector((x1, -y1, z1))], 0.0035, 6))
    tongue_top = eyelets[-1]
    for side in (-1.0, 1.0):
        loop = [
            Vector(
                (
                    tongue_top[0] + 0.006 + 0.012 * math.sin(a),
                    side * (0.012 + 0.014 * (1 - math.cos(a))),
                    tongue_top[2] + 0.012 * math.sin(a),
                )
            )
            for a in (2.0 * math.pi * k / 14 for k in range(14))
        ]
        laces.append(tube(loop, 0.0035, 6, closed=True))
    mesh(owner, "Glow", join(*laces))
    return owner


def build():
    clear()
    for index, make in enumerate((life_jacket, spring, anchor, dumbbell, boot)):
        make((index * SPACING, 0.0, 0.0))
    stage()
    print("bonuses: triangles", triangles())


build()
if bpy.data.filepath != OUT:
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("bonuses: saved", OUT)
