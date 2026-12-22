"""Her companionway stairs, built in Blender: exec this file in the live Blender (it reads kit.py
beside it), or run it headless, and it writes art/models/stairs/stairs.blend, which
tools/export_assets.py exports as assets/models/stairs.glb. Carried over from the Unity repo and made
again here (ADR 0328).

    blender -b --factory-startup -P tools/models/stairs.py

A stair is put together by the game for each ramp of her data (`stair_fittings`) from these parts, to
the ramp's own rise, run and width; each is set down over a thousand times, so each is lean:

  stair_tread        a wooden tread a metre wide: a plank with a rounded nosing, a reeded brass strip
                     let into it. Pivot: the end of its front top edge; it runs back toward +Y, DEPTH
                     deep behind a NOSING, and is drawn out to the stair's width.
  stair_plate_tread  the same in chequer plate, its front turned down: an engine room's.
  stair_riser        a metre square of the board that closes a step. Pivot: its lower corner.
  stair_stringer     a metre of the channel a stair's side is, lying level: the game leans it to the
                     stair's pitch by shearing it, so its ends stay plumb. Pivot: on the pitch line,
                     at the stair's edge; the stair is toward -Y.
  stair_stanchion    a handrail's stanchion, bolted to the stringer: a ball where each rail passes,
                     MID and TOP over the pitch line. Pivot as the stringer's.
  stair_rail         a metre of handrail. Pivot: the middle of its end.
"""

import math
import os
import sys

import bpy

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
    prism,
    save,
    slab,
    stage,
    triangles,
    tube,
)

DEPTH, NOSING, THICK = 0.25, 0.03, 0.04
WEB, UNDER, OVER = 0.055, 0.20, 0.05
POST = 0.028
MID, TOP = 0.45, 0.90


def stair_tread(at):
    owner = part("stair_tread", at)
    # Its nosing a full round, a cove under it where it meets the riser.
    section = [(0.0, DEPTH), (0.0, -0.012)]
    for step in range(1, 6):
        angle = math.radians(180 * step / 6)
        section.append((0.0135 - 0.0135 * math.cos(angle), -0.0155 - 0.0145 * math.sin(angle)))
    section += [(0.027, -0.012), (0.031, -0.0045), (THICK, 0.0), (THICK, DEPTH)]
    mesh(owner, "Tread", move(prism(section, 1.0, "X"), (0.5, 0.0, 0.0)))
    # Prism's first axis runs down: a strip's reeds stand a millimetre over the plank.
    strip = [(0.0008, 0.056), (0.0008, 0.012)]
    for index in range(4):
        y = 0.014 + index * 0.0105
        strip += [(-0.0025, y), (-0.0025, y + 0.0055), (-0.0008, y + 0.0075)]
    mesh(owner, "Brass", move(prism(strip, 1.0, "X"), (0.5, 0.0, 0.0)), 40.0)
    return owner


def stair_plate_tread(at):
    owner = part("stair_plate_tread", at)
    plate = join(
        box((1.0, DEPTH + 0.012, 0.006), (0.5, DEPTH / 2 - 0.006, -0.003)),
        box((1.0, 0.006, 0.03), (0.5, DEPTH - 0.003, -0.015)),
    )
    mesh(owner, "Plate", plate)
    nose = [slab(0.0, 1.0, -0.015, -0.008, -0.046, 0.0, 0.002)]
    nose.append(move(cylinder(0.008, 1.0, 8, "X"), (0.0, -0.011, -0.001)))
    # The bearers it is riveted to at each end.
    for x in (0.0, 0.965):
        nose.append(slab(x, x + 0.035, 0.0, DEPTH - 0.006, -0.012, -0.006, 0.001))
        for y in (0.05, 0.19):
            head = lathe([(0.0085, 0.0), (0.0065, 0.0032), (0.0, 0.0045)], 6, "Z")
            nose.append(move(head, (x + 0.0175, y, 0.0)))
    mesh(owner, "Iron", join(*nose))
    return owner


def stair_riser(at):
    owner = part("stair_riser", at)
    mesh(owner, "Tread", box((1.0, 0.018, 1.0), (0.5, 0.009, 0.5)))
    return owner


def stair_stringer(at):
    owner = part("stair_stringer", at)
    # A rolled channel: its flanges taper from the root to a rounded toe.
    low, high, web = -UNDER, OVER, -WEB - 0.005
    section = [
        (web, low),
        (0.0, low),
        (0.0, low + 0.006),
        (-0.042, low + 0.0095),
        (-0.047, low + 0.015),
    ]
    section += [
        (-0.05, low + 0.021),
        (-0.05, high - 0.021),
        (-0.047, high - 0.015),
        (-0.042, high - 0.0095),
    ]
    section += [(0.0, high - 0.006), (0.0, high), (web, high)]
    turned_up = [(-z, y) for y, z in section]
    mesh(owner, "White", move(prism(turned_up, 1.0, "X"), (0.5, 0.0, 0.0)), 40.0)
    return owner


def stair_stanchion(at):
    owner = part("stair_stanchion", at)
    bits = []
    # Drawn between its balls, each on a collar.
    post = [(0.0165, -0.13), (0.0165, 0.04), (0.0135, 0.06), (0.0125, 0.25), (0.0135, MID - 0.035)]
    bits.append(move(lathe(post, 8), (0.0, -POST, 0.0)))
    upper = [(0.0135, MID + 0.03), (0.0115, 0.68), (0.0125, TOP - 0.03)]
    bits.append(move(lathe(upper, 8), (0.0, -POST, 0.0)))
    ball = [
        (0.0135, -0.036),
        (0.018, -0.033),
        (0.018, -0.028),
        (0.0255, -0.017),
        (0.0285, 0.0),
        (0.0255, 0.017),
        (0.0145, 0.0265),
    ]
    bits.append(
        move(lathe([*ball, (0.018, 0.028), (0.018, 0.033), (0.0125, 0.036)], 10), (0.0, -POST, MID))
    )
    bits.append(move(lathe([*ball, (0.0, 0.030)], 10), (0.0, -POST, TOP)))
    bits.append(slab(-0.03, 0.03, -WEB + 0.001, -POST + 0.007, -0.14, 0.0, 0.004))
    for z in (-0.105, -0.035):
        bits.append(move(hexagon(0.02, 0.008, "Y", 0.0, 0.0015), (0.0, -POST + 0.007, z)))
    bits.append(
        move(lathe([(0.0225, 0.0), (0.0225, 0.007), (0.0165, 0.012)], 10), (0.0, -POST, OVER))
    )
    mesh(owner, "White", join(*bits), 55.0)
    return owner


def stair_rail(at):
    owner = part("stair_rail", at)
    mesh(owner, "White", tube([(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)], 0.019, 12, caps=True))
    return owner


clear()
stage()
makers = (stair_tread, stair_plate_tread, stair_riser, stair_stringer, stair_stanchion, stair_rail)
for index, make in enumerate(makers):
    make((index * 1.4, 5.0, 0.0))
print(triangles())
if bpy.app.background:
    save("stairs")
