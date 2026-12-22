"""Her rigging, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/rigging/rigging.blend, which tools/export_assets.py
exports as assets/models/rigging.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/rigging.py

Each part is a line of her rigging drawn between two points the game works out from her data
(`rig_fittings`): its pivot at the line's first end, the line along +X a metre long, set down drawn out to
its length and across to its thickness; so what is on it is made narrow along X, and what is at its ends
is modelled at its end.

  rig_rope        a laid rope of hemp or manila, LINE_RADIUS round: a halyard, a runner
  rig_wire        a wire rope, LINE_RADIUS round, tarred dark: a stay, a topping lift, an aerial's wire
  derrick_boom    a cargo derrick's boom of pitch pine, BOOM_RADIUS round at its middle and tapered to its
                  ends, hooped at its heel, its middle and its head, an eye at each end
  hook_block      the runner's hook block: a cheeked block about its sheave over its swivelled hook,
                  HOOK_TALL long down -X from its pivot, BLOCK_RADIUS round
  gooseneck_band  the band a boom heels on, round the mast, BAND_TALL tall along +X, its pinned lug out
                  toward -Y; made for a mast BAND_RADIUS round
  aerial_spreader the wireless aerial's spreader: a spar athwart a masthead, its wires' ribbed insulators
                  hung under it at their places
"""

import math
import os
import sys

import bpy
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    clear,
    cylinder,
    join,
    lathe,
    loft,
    mesh,
    move,
    nut_on,
    part,
    prism,
    rivet,
    save,
    side_prism,
    slab,
    spline,
    stage,
    swept,
    triangles,
)

LINE_RADIUS = 0.0125
BOOM_RADIUS = 0.07
HOOK_TALL = 0.25
BLOCK_RADIUS = 0.06
BAND_TALL = 0.16
BAND_RADIUS = 0.2
SPREADER_RADIUS = 0.04


def rig_rope(at):
    owner = part("rig_rope", at)
    # Laid up tight, for it is drawn out to many times its length.
    turns, rings, sides, rows = 14, 6, 9, []
    for step in range(turns * rings + 1):
        x = step / (turns * rings)
        row = []
        for side in range(sides):
            angle = 2.0 * math.pi * side / sides
            out = LINE_RADIUS * (0.86 + 0.14 * math.cos(3.0 * angle))
            twist = angle + 2.0 * math.pi * turns * x
            row.append((x, out * math.cos(twist), out * math.sin(twist)))
        rows.append(row)
    mesh(owner, "Canvas", loft(rows), 65.0)
    return owner


def rig_wire(at):
    owner = part("rig_wire", at)
    mesh(owner, "Iron", cylinder(LINE_RADIUS, 1.0, 12, "X", 0.0, 0.0), 60.0)
    return owner


def derrick_boom(at):
    owner = part("derrick_boom", at)
    profile = [(0.0, 0.0), (BOOM_RADIUS * 0.68, 0.0)]
    for step in range(17):
        share = step / 16
        profile.append(
            (BOOM_RADIUS * (0.7 + 0.3 * math.sin(math.pi * share) ** 0.8), 0.001 + 0.998 * share)
        )
    profile += [(BOOM_RADIUS * 0.68, 1.0), (0.0, 1.0)]
    iron = []
    for share in (0.004, 0.03, 0.965, 0.988):
        r = BOOM_RADIUS * (0.7 + 0.3 * math.sin(math.pi * share) ** 0.8)
        line = [
            (r - 0.004, share),
            (r + 0.004, share),
            (r + 0.0055, share + 0.0008),
            (r + 0.0055, share + 0.0072),
            (r + 0.004, share + 0.008),
            (r - 0.004, share + 0.008),
        ]
        iron.append(lathe(line, 28, "X"))
    for share in (0.034, 0.969):
        for side in (-1.0, 1.0):
            # An eye either side of a hoop, for the guys and the topping lift.
            iron.append(
                slab(
                    share - 0.0018,
                    share + 0.0018,
                    side * 0.056 - 0.013,
                    side * 0.056 + 0.013,
                    -0.011,
                    0.011,
                    0.0008,
                )
            )
    mesh(owner, "Wood", lathe(profile, 28, "X"), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def hook_block(at):
    owner = part("hook_block", at)
    iron, bright = [], []
    middle = -BLOCK_RADIUS
    for side in (-1.0, 1.0):
        # A cheek, drawn down to the crosshead the hook swivels in.
        plate = [
            (BLOCK_RADIUS * math.sin(a) * 0.98, middle + BLOCK_RADIUS * 0.98 * math.cos(a))
            for a in (math.radians(d) for d in range(-110, 111, 20))
        ]
        plate += [(0.03, -0.128), (0.024, -0.142), (-0.024, -0.142), (-0.03, -0.128)]
        cheek = [(x, z) for z, x in plate]
        iron.append(move(prism(cheek, 0.007, "-Y", 0.002, 1), (0.0, side * 0.0185, 0.0)))
        iron.append(nut_on((middle, side * 0.022, 0.0), 0.024, 0.008, "Y" if side > 0 else "-Y"))
        iron.append(nut_on((-0.13, side * 0.022, 0.0), 0.014, 0.005, "Y" if side > 0 else "-Y"))
    sheave = [
        (0.0, -0.013),
        (0.052, -0.013),
        (0.053, -0.011),
        (0.043, -0.003),
        (0.043, 0.003),
        (0.053, 0.011),
        (0.052, 0.013),
        (0.0, 0.013),
    ]
    bright.append(move(lathe(sheave, 28, "Y"), (middle, 0.0, 0.0)))
    iron.append(slab(-0.145, -0.118, -0.017, 0.017, -0.02, 0.02, 0.004))
    iron.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.013, 0.0),
                    (0.015, 0.003),
                    (0.015, 0.012),
                    (0.011, 0.016),
                    (0.0, 0.016),
                ],
                16,
                "X",
            ),
            (-0.161, 0.0, 0.0),
        )
    )
    line = spline(
        [
            (-0.156, 0.0, 0.0),
            (-0.172, 0.0, -0.002),
            (-0.19, 0.0, -0.016),
            (-0.215, 0.0, -0.022),
            (-0.236, 0.0, -0.008),
            (-0.24, 0.0, 0.016),
            (-0.226, 0.0, 0.037),
            (-0.202, 0.0, 0.041),
            (-0.186, 0.0, 0.034),
        ],
        3,
    )
    thick = [0.0095, 0.0098, 0.0105, 0.012, 0.0135, 0.0125, 0.0105, 0.0075, 0.003]
    girths = []
    for k in range(len(line)):
        share = k / (len(line) - 1) * (len(thick) - 1)
        low = min(int(share), len(thick) - 2)
        girths.append(thick[low] + (thick[low + 1] - thick[low]) * (share - low))
    iron.append(swept(line, girths, 12))
    mesh(owner, "Iron", join(*iron), 42.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def gooseneck_band(at):
    owner = part("gooseneck_band", at)
    r, tall = BAND_RADIUS, BAND_TALL
    line = [
        (r - 0.004, 0.0),
        (r + 0.018, 0.0),
        (r + 0.024, 0.005),
        (r + 0.024, 0.016),
        (r + 0.018, 0.021),
        (r + 0.018, tall - 0.021),
        (r + 0.024, tall - 0.016),
        (r + 0.024, tall - 0.005),
        (r + 0.018, tall),
        (r - 0.004, tall),
    ]
    iron = [lathe(line, 44, "X")]
    middle = tall / 2
    # The pad on the band, the fork out of it, and the gooseneck's pin down through the fork.
    iron.append(slab(0.018, tall - 0.018, -r - 0.03, -r + 0.01, -0.05, 0.05, 0.006))
    for x in (middle - 0.036, middle + 0.036):
        ear = [
            (-r - 0.02, -0.034),
            (-r - 0.06, -0.03),
            (-r - 0.078, -0.018),
            (-r - 0.084, 0.0),
            (-r - 0.078, 0.018),
            (-r - 0.06, 0.03),
            (-r - 0.02, 0.034),
        ]
        iron.append(side_prism(ear, 0.016, x, 0.003))
    iron.append(move(cylinder(0.0145, 0.116, 16, "X", 0.003), (middle - 0.058, -r - 0.056, 0.0)))
    iron.append(nut_on((middle + 0.044, -r - 0.056, 0.0), 0.034, 0.01, "X"))
    for x in (0.034, tall - 0.034):
        for z in (-0.036, 0.036):
            iron.append(nut_on((x, -r - 0.03, z), 0.018, 0.006, "-Y"))
    for step in range(10):
        # Round the band but where its pad is.
        around = Matrix.Rotation(math.radians(126.0 + 32.0 * step), 4, "X")
        dome = rivet((0.0, 0.0, r + 0.0175), 0.0085, "Z")
        iron.append(move(dome, matrix=Matrix.Translation((middle, 0.0, 0.0)) @ around))
    mesh(owner, "Iron", join(*iron), 42.0)
    return owner


def aerial_spreader(at):
    owner = part("aerial_spreader", at)
    r = SPREADER_RADIUS
    line = [
        (0.0, 0.0),
        (r * 0.6, 0.0),
        (r * 0.72, 0.003),
        (r * 0.9, 0.2),
        (r, 0.4),
        (r, 0.6),
        (r * 0.9, 0.8),
        (r * 0.72, 0.997),
        (r * 0.6, 1.0),
        (0.0, 1.0),
    ]
    white, iron = [], []
    for share in (0.1, 0.37, 0.63, 0.9):
        hang = r * (0.8 if share in (0.1, 0.9) else 0.97)
        iron.append(
            lathe(
                [
                    (hang * 0.9, share - 0.0045),
                    (hang + 0.0035, share - 0.0045),
                    (hang + 0.0035, share + 0.0045),
                    (hang * 0.9, share + 0.0045),
                ],
                20,
                "X",
            )
        )
        cup = [
            (0.0, 0.0),
            (0.0075, 0.0),
            (0.0075, 0.006),
            (0.016, 0.0085),
            (0.018, 0.0125),
            (0.0105, 0.0165),
            (0.0105, 0.0215),
            (0.021, 0.0245),
            (0.0225, 0.029),
            (0.0115, 0.0335),
            (0.0115, 0.0385),
            (0.0185, 0.0415),
            (0.0195, 0.0455),
            (0.0085, 0.05),
            (0.006, 0.06),
            (0.0, 0.06),
        ]
        white.append(move(lathe(cup, 16, "-Z"), (share, 0.0, -hang)))
    mesh(owner, "Wood", lathe(line, 20, "X"), 40.0)
    mesh(owner, "White", join(*white), 45.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


clear()
stage()
places = (
    (rig_rope, (0.0, 0.0, 1.0)),
    (rig_wire, (0.0, 0.3, 1.0)),
    (derrick_boom, (0.0, 0.8, 1.0)),
    (hook_block, (1.5, 0.0, 1.0)),
    (gooseneck_band, (2.0, 0.0, 1.0)),
    (aerial_spreader, (2.5, 0.0, 1.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("rigging")
