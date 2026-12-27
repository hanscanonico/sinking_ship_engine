"""Her propeller, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/propeller/propeller.blend, which tools/export_assets.py
exports as assets/models/propeller.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/propeller.py

propeller: a four-bladed bronze screw of 1912 on its boss: blades broad and rounded at the tip, raked and
twisted from a steep root to a fine tip, each on its own flange bolted to a boss that tapers aft to a
cone. Made for the steamer's (REACH 0.75 of blade beyond a boss HUB 0.13 round, each blade CHORD 0.34
wide at PITCH 0.45 rad); the game sets it down for any other ship scaled to her draft. Its pivot is the
boss's centre; its shaft runs along -Y, the way a part stands out of a wall, which the game turns to her
stern.

wing_propeller: its three-bladed fellow for a liner's wing shafts, the same boss and reach, one blade
upright and every blade WING_BROAD broader (ADR 0385). It is made for her starboard shaft; the game
mirrors it to port.

middle_propeller: the Titanic's middle screw, three-bladed too by her builders' own notebook, not
four-bladed as her sister's (ADR 0385): cast in one, so with no flanges, and its blades MIDDLE_BROAD
broader, half the disc between them.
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
    hexagon,
    join,
    lathe,
    loft,
    mesh,
    move,
    part,
    save,
    stage,
    triangles,
)

REACH = 0.75
HUB = 0.13
CHORD = 0.34
PITCH = 0.45
THICK = 0.05
BOSS = HUB * 3.0
WING_BROAD = 1.3
MIDDLE_BROAD = 1.85

ACROSS = 13


def chord(share):
    """A blade's breadth at a share of its reach: narrow at its root, widest two thirds out, round at
    its tip."""
    if share < 0.64:
        rise = share / 0.64
        return CHORD * (0.52 + 0.63 * (3.0 * rise**2 - 2.0 * rise**3))
    return CHORD * 1.15 * math.sqrt(max(0.0, 1.0 - ((share - 0.64) / 0.36) ** 2.15))


def blade(turn_, broad):
    """One blade: cambered, its section thick at a third of its breadth and drawn fine at its edges."""
    rows = []
    shares = [
        0.0,
        0.05,
        0.12,
        0.22,
        0.32,
        0.42,
        0.52,
        0.62,
        0.71,
        0.79,
        0.86,
        0.91,
        0.95,
        0.975,
        0.988,
        0.995,
        0.999,
    ]
    for share in shares:
        reach = HUB * 0.86 + (REACH + HUB * 0.14) * share
        half = max(chord(share) * broad, 0.008) / 2
        # The pitch is one length for the whole blade, so its angle fines with its reach.
        pitch = PITCH + 0.42 * (1.0 - share) ** 1.6
        thick = THICK * (1.0 - 0.93 * share) + 0.002
        skew, rake = -0.05 * share**2, -0.03 * share
        face, back = [], []
        for k in range(ACROSS):
            t = -math.cos(math.pi * k / (ACROSS - 1))
            fair = (1.0 - t * t) ** 0.62 * (1.0 - 0.22 * t)
            camber = 0.016 * (1.0 - t * t) * (1.0 - 0.6 * share)
            face.append((t * half, camber - thick * 0.22 * fair))
            back.append((t * half, camber + thick * 0.7 * fair))
        row = []
        for u, v in [*face, *reversed(back[1:-1])]:
            u += skew
            x = u * math.cos(pitch) - v * math.sin(pitch)
            y = u * math.sin(pitch) + v * math.cos(pitch) + rake
            # Wrapped on its own radius, as a blade is cast.
            angle = x / max(reach, 0.2)
            row.append((reach * math.sin(angle), y, reach * math.cos(angle)))
        rows.append(row)
    return move(loft(rows), matrix=Matrix.Rotation(turn_, 4, "Y"))


def screw(name, at, blades, first, broad, bolted=True):
    """A screw of so many blades, the first of them turned so far (a share of a blade's turn) from upright."""
    owner = part(name, at)
    pieces = []
    # The boss: round forward where the shaft comes in, a cone aft (-Y), a fairing plate between.
    boss = [
        (0.0, -BOSS * 0.5),
        (HUB * 0.72, -BOSS * 0.5),
        (HUB * 0.8, -BOSS * 0.485),
        (HUB * 0.98, -BOSS * 0.3),
        (HUB * 1.03, -BOSS * 0.1),
        (HUB * 1.03, BOSS * 0.08),
        (HUB * 0.99, BOSS * 0.2),
        (HUB * 0.9, BOSS * 0.3),
        (HUB * 0.89, BOSS * 0.306),
    ]
    boss += [
        (HUB * 0.89, BOSS * 0.318),
        (HUB * 0.84, BOSS * 0.33),
        (HUB * 0.7, BOSS * 0.45),
        (HUB * 0.46, BOSS * 0.575),
        (HUB * 0.2, BOSS * 0.645),
        (0.0, BOSS * 0.66),
    ]
    pieces.append(lathe(boss, 48, "-Y"))
    for k in range(blades):
        turn_ = 2.0 * math.pi * (k + first) / blades
        pieces.append(blade(turn_, broad))
        if not bolted:
            continue
        way = Matrix.Rotation(turn_, 4, "Y")
        flange = lathe(
            [
                (0.088, HUB * 0.86),
                (0.088, HUB * 1.02),
                (0.083, HUB * 1.05),
                (0.06, HUB * 1.075),
                (0.0, HUB * 1.1),
            ],
            28,
        )
        pieces.append(move(flange, matrix=way))
        for j in range(6):
            angle = 2 * math.pi * j / 6
            pieces.append(
                move(
                    hexagon(0.019, 0.011, "Z", HUB * 1.045, 0.002),
                    matrix=way
                    @ Matrix.Translation((0.073 * math.cos(angle), 0.073 * math.sin(angle), 0.0)),
                )
            )
    # Dulled by the sea: as polished brass it shone gold through it.
    mesh(owner, "Bronze", join(*pieces), 42.0)
    return owner


def propeller(at):
    return screw("propeller", at, 4, 0.5, 1.0)


def wing_propeller(at):
    return screw("wing_propeller", at, 3, 0.0, WING_BROAD)


def middle_propeller(at):
    return screw("middle_propeller", at, 3, 0.0, MIDDLE_BROAD, bolted=False)


clear()
stage()
places = (
    (propeller, (0.0, 0.0, 1.0)),
    (wing_propeller, (2.2, 0.0, 1.0)),
    (middle_propeller, (4.4, 0.0, 1.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("propeller")
