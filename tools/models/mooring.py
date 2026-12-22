"""What she is moored and anchored by, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/mooring/mooring.blend, which tools/export_assets.py
exports as assets/models/mooring.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/mooring.py

Laid on the open deck at her ends by rules on her data (`mooring_fittings`), none of it in her data's
blockers: so all of it lies under a step over its deck, where bodies walk. Each pivot is on the deck.

  mooring_bitts  a pair of cast-iron bitts on their base plate, the two posts along X, waisted, their
                 heads flared under a cap (0.84 by 0.3, BITTS_TALL)
  rope_coil      a coil of laid mooring line flaked down in turns on the deck, its end led off toward +X
                 (0.81 by 0.59, 0.14), the coil's middle at the pivot
  deck_pipe      the mouth of a hawse or spurling pipe: a cast-iron flange bolted to the deck round its
                 dark bore, its lip and the eye its cover's chain is shackled to (radius PIPE_RADIUS,
                 PIPE_RISE tall); scaled across for a smaller one
  chain_cable    a fathom of studded anchor cable lying on the deck along X, CHAIN_LENGTH long from its
                 pivot, its links flat and on edge by turns, each LINK long; so many laid end to end make
                 a cable, the last drawn short
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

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
    rounded,
    save,
    slab,
    stage,
    strand,
    triangles,
    tube,
)

BITTS_TALL = 0.3
PIPE_RADIUS = 0.2
PIPE_RISE = 0.07
CHAIN_LENGTH = 1.0
LINK = 0.25
LINK_BAR = 0.022


def mooring_bitts(at):
    owner = part("mooring_bitts", at)
    iron = [
        move(
            prism(rounded(-0.42, -0.15, 0.42, 0.15, 0.05, 5), 0.026, "Z", 0.006, 1),
            (0.0, 0.0, 0.013),
        )
    ]
    post = [
        (0.142, 0.024),
        (0.13, 0.042),
        (0.112, 0.06),
        (0.103, 0.09),
        (0.1, 0.14),
        (0.102, 0.19),
        (0.112, 0.225),
        (0.13, 0.243),
        (0.14, 0.252),
        (0.14, 0.273),
        (0.134, 0.283),
        (0.112, 0.291),
        (0.06, 0.298),
        (0.0, BITTS_TALL),
    ]
    for x in (-0.25, 0.25):
        iron.append(move(lathe(post, 40), (x, 0.0, 0.0)))
        # A norman pin through each, so a turn cannot ride up.
        iron.append(move(cylinder(0.0125, 0.3, 12, "Y", 0.003, -0.148), (x, 0.0, 0.205)))
    iron.append(slab(-0.2, 0.2, -0.018, 0.018, 0.036, 0.085, 0.008))
    for x in (-0.385, 0.0, 0.385):
        for y in (-0.1, 0.1):
            iron.append(nut_on((x, y, 0.026), 0.032, 0.009))
    mesh(owner, "Iron", join(*iron), 42.0)
    return owner


def rope_coil(at):
    owner = part("rope_coil", at)
    rope = 0.0225
    lines, steps = [], 28
    # Turns flaked one in another, then a second tier over them, its end led away along the deck.
    turns, points = 5, []
    for k in range(turns * steps + 1):
        share = k / steps
        radius, angle = 0.262 - 0.0385 * share, 2.0 * math.pi * share
        z = rope + 0.005 * math.sin(angle * 2.0) + 0.002 * share + 0.0035
        points.append((radius * math.cos(angle) - 0.013, radius * math.sin(angle) * 1.05, z))
    lines.append(strand(points, rope, 9.0, 12))
    upper = []
    for k in range(4 * steps + 1):
        share = k / steps
        radius, angle = 0.115 + 0.036 * share, 2.0 * math.pi * share
        z = rope * 3.0 + 0.004 + 0.0045 * math.sin(angle * 3.0 + 1.0)
        upper.append((radius * math.cos(angle), -radius * math.sin(angle) * 1.05, z))
    # Off the coil's last turn: over the one under it, down to the deck and away.
    upper += [
        Vector(p)
        for p in (
            (0.262, -0.052, rope * 3.0),
            (0.305, -0.072, rope * 2.3),
            (0.36, -0.078, rope * 1.25),
            (0.42, -0.07, rope),
            (0.5, -0.06, rope),
        )
    ]
    lines.append(strand(upper, rope, 9.0, 12))
    # A stop of small stuff round the coil's side, its ends in a reef knot.
    for angle in (2.3, 4.4):
        hold = []
        for k in range(12):
            a = 2 * math.pi * k / 12
            hold.append(
                (
                    (0.23 + 0.061 * math.cos(a)) * math.cos(angle),
                    (0.23 + 0.061 * math.cos(a)) * 1.05 * math.sin(angle),
                    0.0445 + 0.0405 * math.sin(a),
                )
            )
        lines.append(tube(hold, 0.004, 5, closed=True))
    mesh(owner, "Canvas", join(*lines), 65.0)
    return owner


def deck_pipe(at):
    owner = part("deck_pipe", at)
    r, rise = PIPE_RADIUS, PIPE_RISE
    line = [
        (r, 0.0),
        (r, 0.012),
        (r - 0.004, 0.017),
        (r * 0.86, 0.021),
        (r * 0.79, 0.03),
        (r * 0.755, 0.044),
        (r * 0.752, 0.056),
        (r * 0.74, 0.065),
        (r * 0.71, rise),
        (r * 0.67, rise - 0.002),
        (r * 0.635, 0.06),
        (r * 0.612, 0.04),
        (r * 0.605, 0.004),
    ]
    iron = [lathe(line, 48)]
    for k in range(8):
        angle = 2.0 * math.pi * k / 8 + math.pi / 8
        iron.append(
            nut_on((r * 0.905 * math.cos(angle), r * 0.905 * math.sin(angle), 0.018), 0.026, 0.007)
        )
    eye = [
        (r * 0.875 + 0.0, 0.026 * math.cos(a), 0.031 + 0.022 * math.sin(a))
        for a in (2 * math.pi * k / 14 for k in range(14))
    ]
    iron.append(tube(eye, 0.0065, 8, closed=True))
    bore = lathe([(0.0, 0.004), (r * 0.62, 0.004)], 36)
    mesh(owner, "Iron", join(*iron), 42.0)
    mesh(owner, "Bore", bore, 40.0)
    return owner


def link(centre, on_edge):
    """One studded link: an oval of round bar about a centre, swelling where it bears, its stud across it."""
    half_l, half_w = LINK * 0.8, LINK * 0.34
    count, sides, rows = 26, 9, []
    for k in range(count):
        angle = 2.0 * math.pi * k / count
        c, s = math.cos(angle), math.sin(angle)
        x = (half_l - half_w) * math.copysign(abs(c) ** 0.35, c) * 0.82 + half_w * c * 1.09
        point = Vector((x, half_w * s, 0.0))
        out = Vector((c * 0.8, s, 0.0)).normalized()
        thick = LINK_BAR * (1.0 + 0.08 * abs(c) ** 3)
        rows.append(
            [
                point + thick * (math.cos(a) * out + math.sin(a) * Vector((0.0, 0.0, 1.0)))
                for a in (2 * math.pi * j / sides for j in range(sides))
            ]
        )
    ring = loft([*rows, rows[0]], first=False, last=False)
    stud = lathe(
        [
            (0.0225, -half_w + LINK_BAR * 0.7),
            (0.0145, -half_w + LINK_BAR * 1.5),
            (0.0135, 0.0),
            (0.0145, half_w - LINK_BAR * 1.5),
            (0.0225, half_w - LINK_BAR * 0.7),
        ],
        10,
        "Y",
    )
    whole = join(ring, stud)
    if on_edge:
        move(whole, matrix=Matrix.Rotation(math.pi / 2, 4, "X"))
    return move(whole, centre)


def chain_cable(at):
    owner = part("chain_cable", at)
    links, half_w = [], LINK * 0.34
    for k in range(round(CHAIN_LENGTH / LINK)):
        # A link on edge stands on the deck; the flat links lie over its ends, through it.
        on_edge = k % 2 == 1
        z = (half_w + LINK_BAR) if on_edge else LINK_BAR * 2.2
        links.append(link((LINK * (k + 0.5), 0.0, z), on_edge))
    mesh(owner, "Iron", join(*links), 50.0)
    return owner


clear()
stage()
places = (
    (mooring_bitts, (0.0, 0.0, 0.0)),
    (rope_coil, (0.0, 0.8, 0.0)),
    (deck_pipe, (1.5, 0.0, 0.0)),
    (chain_cable, (1.62, 0.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("mooring")
