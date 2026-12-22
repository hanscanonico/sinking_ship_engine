"""Her ventilators, built in Blender: exec this file in the live Blender (it reads kit.py beside it), or
run it headless, and it writes art/models/vents/vents.blend, which tools/export_assets.py exports as
assets/models/vents.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/vents.py

cowl_vent: a cowl ventilator of 1912: a round steel trunk out of the deck on a flanged foot, a turning
ring half way with its grab handles, bent over at its head in gores into a cowl that flares to a rolled
bell mouth, painted white without and red-lead dark within. Made for a trunk RADIUS round standing TALL
over the deck; the game sets it down for any other trunk scaled across to its radius and up to its
height. Its pivot is on the deck at the trunk's axis; its mouth faces -Y, the way a part stands out of a
wall (the game turns it to face forward). Nothing of it reaches further than REACH past the trunk's side,
or higher than TALL.

mushroom_vent: a low mushroom-topped ventilator over a small trunk: the trunk, a spun cap spread over it
on a gap, its screw spindle and wheel on top. Made for a trunk MUSHROOM round, MUSHROOM_TALL over the
deck.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    bolted,
    clear,
    handwheel,
    join,
    lathe,
    loft,
    mesh,
    move,
    part,
    save,
    slab,
    spline,
    stage,
    triangles,
    tube,
)

RADIUS = 0.3
TALL = 2.5
REACH = 0.75
BEND = 0.42
FLARE = 1.75

MUSHROOM = 0.25
MUSHROOM_TALL = 0.8

SIDES = 44
ALONG = 21

FOOT = TALL - BEND - RADIUS * FLARE - 0.02


def ring_frame(theta):
    """The bend's centre line at an angle theta from upright toward -Y, and its tangent."""
    centre = Vector((0.0, -BEND * (1.0 - math.cos(theta)), FOOT + BEND * math.sin(theta)))
    return centre, Vector((0.0, -math.sin(theta), math.cos(theta)))


def ring_at(centre, tangent, radius):
    side = Vector((1.0, 0.0, 0.0))
    other = tangent.cross(side).normalized()
    return [
        centre + radius * (math.cos(a) * side + math.sin(a) * other)
        for a in (2.0 * math.pi * k / SIDES for k in range(SIDES))
    ]


def swell(share):
    """The cowl's radius along the bend: slow out of the trunk, a bell at its mouth."""
    return RADIUS * (1.0 + (FLARE - 1.0) * share**3.4)


def skin(inset):
    """The trunk and cowl as one surface, drawn in by an inset for its inside."""
    up = Vector((0.0, 0.0, 1.0))
    rings = [ring_at(Vector((0.0, 0.0, z)), up, RADIUS - inset) for z in (0.0, FOOT * 0.5, FOOT)]
    # Never out past the mouth: a ring wider than its bend is round would fold over the lip.
    mouth = -BEND + (0.0 if inset else 0.006)
    for step in range(1, ALONG + 1):
        share = step / ALONG
        ring = ring_at(*ring_frame(share * math.pi * 0.5), swell(share) - inset)
        rings.append([Vector((x, max(y, mouth), z)) for x, y, z in ring])
    return loft(rings, first=False, last=False)


def cowl_vent(at):
    owner = part("cowl_vent", at)
    white = [skin(0.0)]
    # The gores' laps round the bend, a hair proud, riveted by the seam.
    for step in (3, 6, 9, 12):
        rings = []
        for shift, proud in ((-0.18, 0.0), (-0.16, 0.0032), (0.16, 0.0032), (0.18, 0.0)):
            share = (step + shift) / ALONG
            rings.append(ring_at(*ring_frame(share * math.pi * 0.5), swell(share) + proud))
        white.append(loft(rings, first=False, last=False))
    # The mouth's lip, rolled over a wire.
    centre, tangent = ring_frame(math.pi * 0.5)
    white.append(tube(ring_at(centre, tangent, RADIUS * FLARE - 0.001), 0.015, 10, closed=True))
    # The coaming it stands in and the ring it turns on, its handles.
    r = RADIUS
    foot = [
        (r + 0.06, 0.0),
        (r + 0.06, 0.014),
        (r + 0.057, 0.018),
        (r + 0.016, 0.02),
        (r + 0.01, 0.028),
        (r + 0.01, 0.36),
        (r + 0.016, 0.366),
        (r + 0.016, 0.392),
        (r + 0.01, 0.398),
        (r, 0.4),
    ]
    white.append(lathe(foot, SIDES))
    white.append(bolted(16, r + 0.04, (0.0, 0.0, 0.018), 0.02, "Z", 0.011))
    for z in (FOOT * 0.55, FOOT - 0.03):
        white.append(
            lathe(
                [(r, z - 0.02), (r + 0.006, z - 0.017), (r + 0.006, z + 0.017), (r, z + 0.02)],
                SIDES,
            )
        )
    for side in (-1, 1):
        z = FOOT * 0.72
        grip = spline(
            [
                (r - 0.002, 0.0, z - 0.07),
                (r + 0.035, 0.0, z - 0.066),
                (r + 0.045, 0.0, z - 0.04),
                (r + 0.045, 0.0, z + 0.04),
                (r + 0.035, 0.0, z + 0.066),
                (r - 0.002, 0.0, z + 0.07),
            ],
            3,
        )
        handle = tube(grip, 0.0095, 8)
        pads = [
            slab(r - 0.004, r + 0.005, -0.022, 0.022, z + d - 0.02, z + d + 0.02, 0.002)
            for d in (-0.07, 0.07)
        ]
        white.append(
            move(join(handle, *pads), matrix=Matrix.Rotation(0.0 if side > 0 else math.pi, 4, "Z"))
        )
    mesh(owner, "White", join(*white), 50.0)
    mesh(owner, "Iron", skin(0.012), 50.0, inward=True)
    return owner


def mushroom_vent(at):
    owner = part("mushroom_vent", at)
    r, tall = MUSHROOM, MUSHROOM_TALL
    lip = tall - 0.2
    trunk = [
        (r + 0.05, 0.0),
        (r + 0.05, 0.014),
        (r + 0.047, 0.018),
        (r + 0.012, 0.021),
        (r + 0.004, 0.032),
        (r, 0.05),
        (r, lip - 0.05),
    ]
    trunk += [
        (r + 0.008, lip - 0.045),
        (r + 0.008, lip - 0.012),
        (r + 0.012, lip),
        (r - 0.006, lip),
        (r - 0.01, lip - 0.08),
    ]
    white = [lathe(trunk, SIDES), bolted(10, r + 0.031, (0.0, 0.0, 0.017), 0.018, "Z", 0.01)]
    # The cap: spun, domed to a boss, its rim rolled under; the spindle, the wheel that screws it down.
    wide = r * 1.45
    cap = [
        (0.0, tall - 0.052),
        (0.04, tall - 0.052),
        (0.05, tall - 0.06),
        (r * 0.7, tall - 0.066),
        (r * 1.1, tall - 0.08),
        (r * 1.34, tall - 0.1),
        (wide - 0.006, tall - 0.13),
    ]
    cap += [
        (wide, tall - 0.144),
        (wide, tall - 0.156),
        (wide - 0.006, tall - 0.162),
        (wide - 0.018, tall - 0.158),
        (r * 1.2, tall - 0.12),
        (0.03, tall - 0.095),
    ]
    white.append(lathe(cap, SIDES))
    iron = [
        lathe(
            [
                (0.0, tall - 0.012),
                (0.012, tall - 0.013),
                (0.014, tall - 0.018),
                (0.014, lip - 0.06),
                (0.0, lip - 0.06),
            ],
            14,
        )
    ]
    for k in range(3):
        angle = 2 * math.pi * k / 3 + 0.5
        arm = slab(0.0, r - 0.004, -0.012, 0.012, lip - 0.05, lip - 0.04, 0.002)
        iron.append(move(arm, matrix=Matrix.Rotation(angle, 4, "Z")))
    rim, arms, hub = handwheel(0.085, 4, 0.0075)
    lift = Matrix.Translation((0.0, 0.0, tall - 0.0085))
    iron += [move(bit, matrix=lift) for bit in (rim, *arms, hub)]
    mesh(owner, "White", join(*white), 50.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    return owner


clear()
stage()
cowl_vent((0.0, 0.0, 0.0))
mushroom_vent((1.5, 0.0, 0.0))
print(triangles())
if bpy.app.background:
    save("vents")
