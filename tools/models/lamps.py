"""Her lamp fittings, built in Blender: exec this file in the live Blender (it reads kit.py beside it),
or run it headless, and it writes art/models/lamps/lamps.blend, which tools/export_assets.py exports
as assets/models/lamps.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/lamps.py

bulkhead_light: a caged well-glass fitting of cast iron, as her working spaces have: a flanged base
bolted to the plate, a screwed gallery, a ribbed well glass over a filament lamp in a brass holder, and
a wire guard hinged over it. Its pivot is the middle of its mounting face; it stands out of the wall
toward -Y (the game turns it down from a deckhead). The lamp's middle is LIGHT_OUT from the face.

deckhead_light: a moulded brass gallery under the deckhead holding an opal globe by three thumbscrews,
as her accommodation has. Its pivot is the middle of its base on the
deckhead; it hangs toward -Z, the globe's middle GLOBE_DROP under it.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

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
    save,
    stage,
    triangles,
    tube,
    turn,
)

LIGHT_OUT = 0.115
GLOBE_DROP = 0.159


def bulkhead_light(at):
    owner = part("bulkhead_light", at)
    iron = []

    # The base: a flange on the plate, a boss, and the screwed gallery the glass sits in.
    iron.append(
        lathe(
            [
                (0.0, 0.0),
                (0.083, 0.0),
                (0.086, 0.003),
                (0.086, 0.010),
                (0.083, 0.013),
                (0.072, 0.014),
                (0.066, 0.018),
                (0.063, 0.030),
                (0.063, 0.034),
                (0.069, 0.035),
                (0.070, 0.037),
                (0.070, 0.041),
                (0.068, 0.042),
                (0.068, 0.045),
                (0.070, 0.046),
                (0.070, 0.050),
                (0.069, 0.052),
                (0.060, 0.053),
                (0.057, 0.050),
                (0.057, 0.040),
                (0.0, 0.040),
            ],
            28,
        )
    )
    for step in range(3):
        angle = math.radians(90 + 120 * step + 60)
        iron.append(
            move(
                hexagon(0.014, 0.007, "Z", 0.013),
                (0.076 * math.cos(angle), 0.076 * math.sin(angle), 0.0),
            )
        )
        iron.append(
            move(
                cylinder(0.0105, 0.002, 12, "Z", 0.0, 0.0125),
                (0.076 * math.cos(angle), 0.076 * math.sin(angle), 0.0),
            )
        )

    # The cable's way in: a boss on the base's upper side and its gland nut.
    entry = join(
        cylinder(0.016, 0.030, 16, "Z", 0.002, 0.050),
        hexagon(0.036, 0.012, "Z", 0.078),
        cylinder(0.0125, 0.012, 12, "Z", 0.001, 0.090),
    )
    move(
        entry, matrix=Matrix.Translation((0.0, 0.0, 0.024)) @ Matrix.Rotation(-math.pi / 2, 4, "X")
    )
    iron.append(entry)

    # The guard: a ring round the gallery, six wires over the glass to a small ring at its end, a hoop half way.
    wire = 0.0032
    cage = 0.067
    foot, shoulder, end, eye = 0.056, 0.148, 0.222, 0.015
    iron.append(tube(arc((0, 0, foot), cage, 0, 360, 24, "XY")[:-1], wire * 1.25, 7, closed=True))
    iron.append(tube(arc((0, 0, 0.108), cage, 0, 360, 24, "XY")[:-1], wire, 6, closed=True))
    iron.append(tube(arc((0, 0, end), eye, 0, 360, 14, "XY")[:-1], wire, 6, closed=True))
    for step in range(6):
        angle = math.radians(30 + 60 * step)
        line = [Vector((cage, 0.0, foot)), Vector((cage, 0.0, 0.10)), Vector((cage, 0.0, shoulder))]
        for bend in range(1, 10):
            sweep = math.radians(90 * bend / 9)
            line.append(
                Vector(
                    (
                        eye + (cage - eye) * math.cos(sweep),
                        0.0,
                        shoulder + (end - shoulder) * math.sin(sweep),
                    )
                )
            )
        wires = tube(line, wire, 6)
        move(wires, matrix=Matrix.Rotation(angle, 4, "Z"))
        iron.append(wires)

    # Its hinge and its catch, on the base ring, across from each other.
    hinge = join(
        box((0.022, 0.010, 0.012), (0.0, cage + 0.005, foot - 0.004), 0.0015),
        move(cylinder(0.0035, 0.028, 8, "X", 0.0, -0.014), (0.0, cage + 0.010, foot + 0.002)),
    )
    iron.append(hinge)
    catch = join(
        box((0.014, 0.012, 0.012), (0.0, -cage - 0.006, foot - 0.004), 0.0015),
        move(cylinder(0.006, 0.010, 12, "-Y", 0.001, 0.0), (0.0, -cage - 0.012, foot - 0.004)),
    )
    iron.append(catch)
    iron_mesh = join(*iron)
    # The hinge pin lies along X at the hinge block.
    turn(iron_mesh, "-Y")
    mesh(owner, "Iron", iron_mesh)

    # The well glass: a thick rim in the gallery, straight sides, a rounded end.
    glass_profile = [(0.050, 0.046), (0.056, 0.047), (0.056, 0.054), (0.0535, 0.058)]
    for ridge in range(5):
        low = 0.062 + ridge * 0.0135
        glass_profile += [
            (0.0523, low),
            (0.0541, low + 0.0045),
            (0.0541, low + 0.0078),
            (0.0523, low + 0.0123),
        ]
    glass_profile.append((0.0535, 0.130))
    for bend in range(1, 9):
        sweep = math.radians(90 * bend / 8)
        glass_profile.append((0.0535 * math.cos(sweep), 0.130 + 0.078 * math.sin(sweep)))
    glass = lathe(glass_profile, 28)
    turn(glass, "-Y")
    mesh(owner, "Glass", glass, 50.0)

    # The lamp in its holder.
    holder = join(
        cylinder(0.019, 0.024, 12, "Z", 0.002, 0.038),
        cylinder(0.0155, 0.014, 12, "Z", 0.001, 0.060),
    )
    turn(holder, "-Y")
    mesh(owner, "Brass", holder)
    bulb_profile = [(0.013, 0.070), (0.014, 0.080), (0.020, 0.092), (0.027, 0.104), (0.030, 0.116)]
    for bend in range(1, 9):
        sweep = math.radians(90 * bend / 8)
        bulb_profile.append((0.030 * math.cos(sweep), 0.116 + 0.034 * math.sin(sweep)))
    bulb = lathe(bulb_profile, 20)
    turn(bulb, "-Y")
    mesh(owner, "Glow", bulb, 60.0)
    return owner


def deckhead_light(at):
    owner = part("deckhead_light", at)
    brass = []

    # The base on the deckhead, a neck, and the gallery the globe's neck sits in.
    brass.append(
        lathe(
            [
                (0.0, 0.0),
                (0.088, 0.0),
                (0.090, 0.002),
                (0.090, 0.005),
                (0.087, 0.007),
                (0.082, 0.008),
                (0.079, 0.0105),
                (0.0755, 0.0125),
                (0.071, 0.0125),
                (0.0675, 0.0155),
                (0.0615, 0.0225),
                (0.0535, 0.0275),
                (0.046, 0.030),
                (0.0405, 0.0315),
                (0.036, 0.0345),
                (0.032, 0.040),
                (0.032, 0.050),
                (0.035, 0.053),
                (0.035, 0.056),
                (0.032, 0.058),
                (0.036, 0.064),
                (0.050, 0.070),
                (0.058, 0.074),
                (0.060, 0.078),
                (0.060, 0.090),
                (0.0615, 0.092),
                (0.0615, 0.095),
                (0.0595, 0.097),
                (0.056, 0.097),
                (0.056, 0.078),
                (0.0, 0.076),
            ],
            40,
        )
    )
    for step in range(3):
        angle = math.radians(90 + 120 * step)
        screw = join(
            cylinder(0.003, 0.016, 8, "X", 0.0, 0.052),
            lathe(
                [
                    (0.0, 0.066),
                    (0.007, 0.066),
                    (0.0085, 0.0675),
                    (0.0085, 0.072),
                    (0.007, 0.0735),
                    (0.0, 0.0735),
                ],
                12,
                "X",
            ),
        )
        move(screw, matrix=Matrix.Rotation(angle, 4, "Z") @ Matrix.Translation((0.0, 0.0, 0.086)))
        brass.append(screw)
    brass_mesh = join(*brass)
    turn(brass_mesh, "-Z")
    mesh(owner, "Brass", brass_mesh)

    # The opal globe: a lipped neck up in the gallery, and the ball.
    radius, neck = 0.085, 0.050
    middle = 0.090 + math.sqrt(radius * radius - neck * neck)
    profile = [
        (0.046, 0.080),
        (0.053, 0.080),
        (0.054, 0.082),
        (0.054, 0.086),
        (0.050, 0.088),
        (0.050, 0.090),
    ]
    start = math.degrees(math.asin(neck / radius))
    for bend in range(1, 17):
        sweep = math.radians(start + (180.0 - start) * bend / 16)
        profile.append((radius * math.sin(sweep), middle - radius * math.cos(sweep)))
    globe = lathe(profile, 40)
    turn(globe, "-Z")
    mesh(owner, "Opal", globe, 60.0)
    return owner


clear()
stage()
bulkhead_light((0.0, 0.0, 0.0))
deckhead_light((0.5, 0.0, 0.0))
print(triangles())
if bpy.app.background:
    save("lamps")
