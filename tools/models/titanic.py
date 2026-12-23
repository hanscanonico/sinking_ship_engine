"""What the Titanic alone carries, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/titanic/titanic.blend, which tools/export_assets.py
exports as assets/models/titanic.glb (ADR 0385). Drawn from Plates III to V of The Shipbuilder's
1911 number and from photographs of her and of the Olympic.

    blender -b --factory-startup -P tools/models/titanic.py

screen_window: a window of A deck's promenade screen, SCREEN wide and high in a wall WALL thick: a painted
iron rim over the plate's edge outside and in, a teak sash, its glass, a brass handle to wind it down.
Its pivot is the middle of the hole, halfway through the wall; it looks out toward -Y.

bridge_window: as it, of the bridge's front, BRIDGE wide and high, its sash let down by a strap.

wing_cab: the shelter on a wing of her bridge, CAB long (X), deep (Y) and high under its roof: matchboard
walls ahead, astern and outboard (-Y) with a window each, open inboard, a Morse lamp on the roof. Its
pivot is the middle of its floor. Alike fore and aft, so one serves either wing.

engine_telegraph: a brass drum on a white column, its two dials to port and starboard (X), a handle over
each, TELEGRAPH wide, deep and high. Its pivot is the middle of its foot; the officer stands at -Y.

ships_bell: a brass bell under an iron bracket, its lanyard hanging. Its pivot is on the wall at the
bracket's foot, standing out toward -Y; the bell's mouth is BELL_DROP under it.

crows_nest: the lookouts' iron tub on the mast's fore side, NEST high, round its front and open to the
mast behind, on two brackets, a bell over it. Its pivot is on the mast's fore face at the tub's floor;
it stands out toward -Y, its sides coming back NEST_BACK past the pivot, for a mast MAST round.

bower_anchor: a stockless anchor hove right up into its hawse, as she carried hers at sea: the crown
across the foot of the hawse's bolster and a fluke up either side of it, ANCHOR wide and high, the shank
gone up the pipe. Its pivot is the middle of the hawse on her plating; it stands out toward -Y.

letter_a to letter_v: the capitals of TITANIC and LIVERPOOL, cut thick and thin with serifs, a metre
high, LETTER_DEEP proud of her plating, which the game sets along her side at their size. Each one's
pivot is on the plating under its middle, at its foot; it is read from -Y.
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
    arc,
    band,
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
    side_prism,
    slab,
    spline,
    stage,
    strand,
    triangles,
    tube,
)

WALL = 0.2
SCREEN = (0.74, 0.98)
BRIDGE = (0.66, 0.8)

CAB = (2.1, 1.9, 2.125)
CAB_WALL = 0.05
CAB_LIGHT = (0.72, 1.14, 1.9)

TELEGRAPH = (0.34, 0.34, 1.25)
BELL_DROP = 0.42

NEST = 1.28
NEST_WIDE = 0.92
NEST_OUT = 1.22
NEST_BACK = 0.45
MAST = 0.33

ANCHOR = (2.16, 1.63)
HAWSE = (0.62, 0.52)

LETTER_DEEP = 0.07
THICK, THIN = 0.16, 0.055
SERIF, SERIF_OUT = 0.045, 0.085


def pane(x0, x1, z0, z1):
    """A sheet of glass in X and Z at Y 0, one face: what is seen through is drawn from both sides."""
    bm = bmesh.new()
    corners = ((x0, 0.0, z0), (x1, 0.0, z0), (x1, 0.0, z1), (x0, 0.0, z1))
    bm.faces.new([bm.verts.new(corner) for corner in corners])
    return bm


def ring(wide, high, inner, outer, low, back, corner):
    """A frame about a hole's edge: from so far inside it to so far outside, between two depths."""
    x, z = wide / 2, high / 2
    return band(
        rounded(-x + inner, -z + inner, x - inner, z - inner, max(corner - inner, 0.004), 4),
        rounded(-x - outer, -z - outer, x + outer, z + outer, corner + outer, 4),
        low,
        back,
        closed=True,
    )


def window(name, at, wide, high, handle):
    owner = part(name, at)
    face = WALL / 2
    # The rim of iron angle that covers the plate's edge, outside and in, and lines the hole.
    rim = [
        ring(wide, high, 0.018, 0.05, -face - 0.014, -face + 0.004, 0.05),
        ring(wide, high, 0.018, 0.0, -face, face, 0.05),
        ring(wide, high, 0.018, 0.045, face - 0.004, face + 0.012, 0.05),
    ]
    mesh(owner, "White", join(*rim), 40.0)
    # The sash, its inner edge eased to the glass.
    sash = [
        ring(wide, high, 0.066, -0.02, -0.03, 0.012, 0.045),
        ring(wide, high, 0.078, -0.03, -0.012, 0.004, 0.045),
        slab(-wide / 2 + 0.03, wide / 2 - 0.03, 0.012, 0.034, -high / 2 + 0.02, -high / 2 + 0.085),
    ]
    mesh(owner, "Wood", join(*sash), 40.0)
    mesh(owner, "Clear", pane(-wide / 2 + 0.07, wide / 2 - 0.07, -high / 2 + 0.07, high / 2 - 0.07))
    mesh(owner, "Brass", handle(wide, high, face), 40.0)
    return owner


def winder(wide, high, face):
    """The rose, crank and knob its sash is wound down by, and a catch either side."""
    z = -high / 2 - 0.028
    parts = [
        move(cylinder(0.026, 0.012, 16, "Y", 0.002), (0.0, face + 0.012, z)),
        tube(
            [
                (0.0, face + 0.02, z),
                (0.0, face + 0.046, z),
                (0.02, face + 0.05, z),
                (0.085, face + 0.05, z),
            ],
            0.006,
            6,
        ),
        move(cylinder(0.011, 0.04, 10, "Y", 0.003), (0.085, face + 0.048, z)),
    ]
    for side in (-1.0, 1.0):
        x = side * (wide / 2 - 0.045)
        parts.append(slab(x - 0.012, x + 0.012, 0.012, 0.03, 0.05, 0.12, 0.004))
    return join(*parts)


def strap_plate(wide, high, face):
    """Two finger pulls on the sash's foot and the studs its strap is held on."""
    parts = []
    for side in (-1.0, 1.0):
        x = side * wide * 0.24
        pull = [
            (x - 0.03, 0.034, -high / 2 + 0.052),
            (x - 0.03, 0.05, -high / 2 + 0.052),
            (x + 0.03, 0.05, -high / 2 + 0.052),
            (x + 0.03, 0.034, -high / 2 + 0.052),
        ]
        parts.append(tube(pull, 0.0045, 6))
    for z in (-0.05, -0.1):
        parts.append(
            move(cylinder(0.009, 0.02, 10, "Y", 0.003), (0.0, face + 0.012, -high / 2 + z))
        )
    return join(*parts)


def boarded(x0, x1, z0, z1, thick, board=0.09):
    """A matchboard wall in X and Z, thick about Y 0: boards with a V between each two."""
    count = max(1, round((x1 - x0) / board))
    wide = (x1 - x0) / count
    v = 0.006
    front, back = -thick / 2, thick / 2
    outline = [(x0, front + v)]
    for k in range(count):
        a, b = x0 + wide * k, x0 + wide * (k + 1)
        outline += [(a + v, front), (b - v, front), (b, front + v)]
    outline.append((x1, back - v))
    for k in reversed(range(count)):
        a, b = x0 + wide * k, x0 + wide * (k + 1)
        outline += [(b - v, back), (a + v, back), (a, back - v)]
    clean = []
    for point in outline:
        if not clean or math.dist(clean[-1], point) > 1e-6:
            clean.append(point)
    solid = prism(clean, z1 - z0, "Z")
    return move(solid, (0.0, 0.0, (z0 + z1) / 2))


def cab_wall(long):
    """One wall of the cab about X, its window cut in it: (white, teak, glass)."""
    wide, sill, head = CAB_LIGHT
    high, half, x = CAB[2], long / 2, wide / 2
    white = [
        boarded(-half, half, 0.0, sill, CAB_WALL),
        boarded(-half, -x, sill, head, CAB_WALL),
        boarded(x, half, sill, head, CAB_WALL),
        boarded(-half, half, head, high, CAB_WALL),
        slab(-half, half, -CAB_WALL / 2 - 0.012, CAB_WALL / 2 + 0.012, sill - 0.05, sill, 0.006),
        slab(-half, half, -CAB_WALL / 2 - 0.012, CAB_WALL / 2 + 0.012, 0.0, 0.11, 0.006),
    ]
    middle = (sill + head) / 2
    teak = [
        move(ring(wide, head - sill, 0.05, 0.0, -0.034, 0.034, 0.01), (0.0, 0.0, middle)),
        move(ring(wide, head - sill, 0.0, 0.05, -0.04, -0.025, 0.01), (0.0, 0.0, middle)),
        move(ring(wide, head - sill, 0.0, 0.05, 0.025, 0.04, 0.01), (0.0, 0.0, middle)),
    ]
    glass = pane(-x + 0.045, x - 0.045, sill + 0.045, head - 0.045)
    return join(*white), join(*teak), glass


def morse_lamp():
    """A signal lamp on a stem over the roof, all round: (white, brass, glass)."""
    white = [
        lathe(
            [(0.0, 0.0), (0.1, 0.0), (0.1, 0.02), (0.045, 0.035), (0.03, 0.05), (0.028, 0.3)], 20
        ),
    ]
    brass = [
        move(
            lathe(
                [(0.0, 0.0), (0.085, 0.0), (0.095, 0.012), (0.095, 0.035), (0.0, 0.036)],
                24,
            ),
            (0.0, 0.0, 0.3),
        ),
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.1, 0.0),
                    (0.102, 0.012),
                    (0.09, 0.03),
                    (0.05, 0.07),
                    (0.03, 0.08),
                    (0.03, 0.1),
                    (0.04, 0.106),
                    (0.0, 0.115),
                ],
                24,
            ),
            (0.0, 0.0, 0.53),
        ),
    ]
    for k in range(6):
        a = 2 * math.pi * k / 6
        x, y = 0.088 * math.cos(a), 0.088 * math.sin(a)
        brass.append(tube([(x, y, 0.33), (x, y, 0.535)], 0.005, 6))
    glass = move(
        lathe([(0.066, 0.0), (0.075, 0.03), (0.078, 0.1), (0.075, 0.17), (0.066, 0.2)], 24),
        (0.0, 0.0, 0.333),
    )
    return join(*white), join(*brass), glass


def wing_cab(at):
    owner = part("wing_cab", at)
    long, deep, high = CAB
    white, teak, glass = [], [], []
    side = CAB_WALL / 2
    walls = [
        (long, Matrix.Translation((0.0, -deep / 2 + side, 0.0))),
        (
            deep - CAB_WALL,
            Matrix.Translation((long / 2 - side, side, 0.0)) @ Matrix.Rotation(math.pi / 2, 4, "Z"),
        ),
        (
            deep - CAB_WALL,
            Matrix.Translation((-long / 2 + side, side, 0.0))
            @ Matrix.Rotation(-math.pi / 2, 4, "Z"),
        ),
    ]
    for wall, place in walls:
        for kept, piece in zip((white, teak, glass), cab_wall(wall)):
            kept.append(move(piece, matrix=place))
    # Its corner posts and the lintel over its open side.
    for x in (-1.0, 1.0):
        for y in (-1.0, 1.0):
            cx, cy = x * (long / 2 - 0.035), y * (deep / 2 - 0.035)
            white.append(slab(cx - 0.042, cx + 0.042, cy - 0.042, cy + 0.042, 0.0, high, 0.008))
    white.append(slab(-long / 2, long / 2, deep / 2 - 0.07, deep / 2 - 0.01, high - 0.13, high))
    # The roof, cambered athwart, its edge a moulding all round.
    over = 0.13
    x0, x1, y0, y1 = -long / 2 - over, long / 2 + over, -deep / 2 - over, deep / 2 + 0.06
    top = [(y0, high)]
    top += [(y0 + (y1 - y0) * k / 8, high + 0.07 + 0.05 * (1 - (k / 4 - 1) ** 2)) for k in range(9)]
    top.append((y1, high))
    white.append(side_prism(top, x1 - x0, 0.0, 0.006))
    white.append(
        slab(x0 - 0.014, x1 + 0.014, y0 - 0.014, y0 + 0.012, high - 0.012, high + 0.05, 0.007)
    )
    white.append(
        slab(x0 - 0.014, x1 + 0.014, y1 - 0.012, y1 + 0.014, high - 0.012, high + 0.05, 0.007)
    )
    for x in (x0, x1):
        white.append(slab(x - 0.014, x + 0.014, y0, y1, high - 0.012, high + 0.05, 0.007))
    lamp, brass, lens = (0.0, 0.1, high + 0.112), [], []
    for kept, piece in zip((white, brass, lens), morse_lamp()):
        kept.append(move(piece, lamp))
    # A teak grating to stand on, and the shelf under the window outboard.
    for k in range(9):
        y = -deep / 2 + 0.16 + k * 0.18
        teak.append(slab(-long / 2 + 0.1, long / 2 - 0.1, y, y + 0.1, 0.0, 0.028, 0.004))
    teak.append(
        slab(-long / 2 + 0.05, long / 2 - 0.05, -deep / 2 + 0.05, -deep / 2 + 0.24, 1.02, 1.05)
    )
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Wood", join(*teak), 40.0)
    mesh(owner, "Clear", join(*glass), 40.0)
    mesh(owner, "Glass", join(*lens), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def engine_telegraph(at):
    owner = part("engine_telegraph", at)
    axle = 1.0
    white, brass, wood, dial, iron = [], [], [], [], []
    foot = [
        (0.0, 0.0),
        (0.15, 0.0),
        (0.152, 0.014),
        (0.146, 0.03),
        (0.11, 0.045),
        (0.1, 0.06),
        (0.0, 0.062),
    ]
    brass.append(lathe(foot, 28))
    for k in range(4):
        a = math.pi / 4 + math.pi / 2 * k
        brass.append(nut_on((0.128 * math.cos(a), 0.128 * math.sin(a), 0.03), 0.02, 0.008))
    column = [
        (0.092, 0.05),
        (0.075, 0.09),
        (0.062, 0.16),
        (0.056, 0.4),
        (0.052, 0.7),
        (0.056, 0.76),
    ]
    white.append(lathe(column, 24))
    for z, wide in ((0.2, 0.07), (0.73, 0.066)):
        collar = [(0.05, -0.016), (wide, -0.012), (wide + 0.004, 0.0), (wide, 0.012), (0.05, 0.016)]
        brass.append(move(lathe(collar, 24), (0.0, 0.0, z)))
    brass.append(
        lathe([(0.05, 0.745), (0.075, 0.76), (0.09, 0.79), (0.095, 0.84), (0.05, 0.86)], 24)
    )
    # The drum, its axle athwart, a dial on each end under its rim.
    radius, half = 0.17, 0.085
    drum = [
        (0.0, -half + 0.012),
        (radius - 0.02, -half + 0.012),
        (radius - 0.018, -half),
        (radius - 0.004, -half - 0.004),
        (radius, -half + 0.006),
        (radius, half - 0.006),
        (radius - 0.004, half + 0.004),
        (radius - 0.018, half),
        (radius - 0.02, half - 0.012),
        (0.0, half - 0.012),
    ]
    brass.append(move(lathe(drum, 40, "X"), (0.0, 0.0, axle)))
    for side in (-1.0, 1.0):
        axis = "X" if side > 0 else "-X"
        x = side * (half - 0.012)
        face = lathe(
            [(0.03, 0.0), (radius - 0.02, 0.0), (radius - 0.02, 0.003), (0.03, 0.003)], 40, axis
        )
        dial.append(move(face, (x, 0.0, axle)))
        out = x + side * 0.0045
        for k in range(12):
            # The orders' sectors, ruled from the ring of names in to the hub.
            a = math.radians(90 + 27.5 * (k - 5.5))
            u, v = math.cos(a), math.sin(a)
            line = [(out, u * r, axle + v * r) for r in (0.055, radius - 0.024)]
            iron.append(tube(line, 0.0016, 4))
        for r in (0.055, 0.104):
            circle = [
                (out, r * math.cos(2 * math.pi * k / 32), axle + r * math.sin(2 * math.pi * k / 32))
                for k in range(32)
            ]
            iron.append(tube(circle, 0.0014, 4, closed=True))
        # The handle: a boss on the axle, an arm up past the rim, turned over the drum to its grip.
        boss = lathe(
            [(0.0, 0.0), (0.034, 0.0), (0.034, 0.018), (0.02, 0.026), (0.0, 0.028)], 20, axis
        )
        brass.append(move(boss, (x + side * 0.003, 0.0, axle)))
        lean = math.radians(90 + (18 if side > 0 else -14))
        u, v = math.cos(lean), math.sin(lean)
        reach = half + 0.022
        arm = [
            (side * reach, u * 0.02, axle + v * 0.02),
            (side * reach, u * (radius + 0.01), axle + v * (radius + 0.01)),
            (side * (reach - 0.008), u * (radius + 0.05), axle + v * (radius + 0.05)),
        ]
        brass.append(tube(arm, 0.009, 8))
        # Its pointer, down the dial.
        point = [(out + side * 0.004, -u * r, axle - v * r) for r in (0.03, 0.1)]
        brass.append(tube(point, 0.004, 6))
        tip = arm[-1]
        grip = [
            (0.0, 0.0),
            (0.012, 0.002),
            (0.016, 0.02),
            (0.015, 0.045),
            (0.009, 0.056),
            (0.0, 0.058),
        ]
        wood.append(
            move(
                lathe(grip, 14, "X" if side < 0 else "-X"), (tip[0] + side * 0.012, tip[1], tip[2])
            )
        )
    # The lamp's little hood on its crown.
    brass.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.045, 0.0),
                    (0.045, 0.02),
                    (0.03, 0.035),
                    (0.012, 0.042),
                    (0.0, 0.043),
                ],
                18,
            ),
            (0.0, 0.0, axle + radius - 0.004),
        )
    )
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Linen", join(*dial), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    return owner


def bell(radius):
    """A bell's skin about Z, its mouth down at 0, crown and staple over it: (brass, iron)."""
    tall = radius * 1.75
    outside = [
        (radius, 0.0),
        (radius * 0.985, tall * 0.05),
        (radius * 0.86, tall * 0.16),
        (radius * 0.68, tall * 0.4),
        (radius * 0.6, tall * 0.66),
        (radius * 0.52, tall * 0.84),
        (radius * 0.34, tall * 0.95),
        (radius * 0.12, tall * 0.99),
        (radius * 0.1, tall * 1.1),
        (0.0, tall * 1.11),
    ]
    inside = [
        (0.0, tall * 0.88),
        (radius * 0.3, tall * 0.86),
        (radius * 0.5, tall * 0.66),
        (radius * 0.58, tall * 0.4),
        (radius * 0.78, tall * 0.14),
        (radius, 0.0),
    ]
    brass = [lathe(inside + outside[1:], 32)]
    for z, wide in ((0.12, 0.93), (0.72, 0.6)):
        circle = [
            (
                radius * wide * math.cos(2 * math.pi * k / 32),
                radius * wide * math.sin(2 * math.pi * k / 32),
                tall * z,
            )
            for k in range(32)
        ]
        brass.append(tube(circle, radius * 0.022, 5, closed=True))
    iron = [
        tube([(0.0, 0.0, tall * 0.85), (0.0, 0.0, tall * 0.02)], radius * 0.05, 6),
        move(
            lathe([(0.0, -0.11), (0.08, -0.09), (0.12, 0.0), (0.08, 0.09), (0.0, 0.11)], 12),
            matrix=Matrix.Translation((0.0, 0.0, -tall * 0.02)) @ Matrix.Scale(radius * 1.3, 4),
        ),
    ]
    return join(*brass), join(*iron), tall


def hung_bell(radius, out, drop):
    """A bell under a scrolled bracket off a wall, its mouth so far under the bracket's foot."""
    brass, iron, tall = bell(radius)
    brass = move(brass, (0.0, -out, -drop))
    top = -drop + tall * 1.08
    irons = [
        move(iron, (0.0, -out, -drop)),
        slab(-0.03, 0.03, -0.012, 0.0, top - 0.16, top + 0.1, 0.004),
        tube([(0.0, -0.01, top + 0.03), (0.0, -out - 0.02, top + 0.03)], 0.013, 8),
        tube(
            spline(
                [
                    (0.0, -0.01, top - 0.12),
                    (0.0, -out * 0.4, top - 0.08),
                    (0.0, -out * 0.72, top + 0.02),
                ],
                5,
            ),
            0.009,
            7,
        ),
    ]
    for z in (top - 0.13, top + 0.07):
        irons.append(nut_on((0.0, -0.012, z), 0.022, 0.008, "-Y"))
    rope = strand(
        spline(
            [
                (0.0, -out, -drop - 0.02),
                (0.004, -out + 0.004, -drop - 0.1),
                (-0.002, -out, -drop - 0.2),
            ],
            4,
        ),
        0.006,
        9.0,
        8,
    )
    return brass, join(*irons), rope


def ships_bell(at):
    owner = part("ships_bell", at)
    brass, iron, rope = hung_bell(0.17, 0.27, BELL_DROP)
    mesh(owner, "Brass", brass, 40.0)
    mesh(owner, "Iron", iron, 40.0)
    mesh(owner, "Canvas", rope, 65.0)
    return owner


def tub_line(grow, back):
    """The nest's plan: round before the mast, its sides straight back beside it."""
    wide, out = NEST_WIDE + grow, NEST_OUT + grow
    front = [
        (wide * math.sin(a), -(out - wide * 0.62) - wide * 0.62 * math.cos(a))
        for a in (math.radians(-90 + 180 * k / 20) for k in range(21))
    ]
    return [(-wide, back), *front, (wide, back)]


def crows_nest(at):
    owner = part("crows_nest", at)
    white, wood, iron = [], [], []
    outer, inner = tub_line(0.0, NEST_BACK), tub_line(-0.03, NEST_BACK)
    # Its plate, a wall round the lookouts, in vertical strakes riveted to a hoop at head and foot.
    rows = [
        [(x, y, z) for x, y in line]
        for line, z in ((inner, 0.02), (outer, 0.0), (outer, NEST), (inner, NEST))
    ]
    wall = loft([list(points) for points in zip(*rows)], closed=True)
    white.append(wall)
    for z, tall, proud in (
        (0.0, 0.07, 0.014),
        (NEST * 0.52, 0.045, 0.01),
        (NEST - 0.09, 0.05, 0.012),
    ):
        a, b = tub_line(proud, NEST_BACK), tub_line(-0.002, NEST_BACK)
        rows = [
            [(x, y, h) for x, y in line]
            for line, h in ((b, z), (a, z), (a, z + tall), (b, z + tall))
        ]
        white.append(loft([list(points) for points in zip(*rows)], closed=True))
    # The teak rail on its rim, broad enough for a pair of elbows.
    a, b = tub_line(0.035, NEST_BACK), tub_line(-0.065, NEST_BACK)
    rows = [
        [(x, y, h) for x, y in line]
        for line, h in ((b, NEST), (a, NEST), (a, NEST + 0.035), (b, NEST + 0.035))
    ]
    wood.append(loft([list(points) for points in zip(*rows)], closed=True))
    # Its floor of teak, on bearers, and under it a plate the wind does not come up through.
    floor = tub_line(-0.03, NEST_BACK)
    white.append(move(prism(floor, 0.02, "Z"), (0.0, 0.0, 0.01)))
    for k in range(9):
        x0 = -NEST_WIDE + 0.06 + k * 0.196
        x1 = x0 + 0.176
        far = min(
            (y for x, y in floor[1:-1] if x0 - 0.1 <= x <= x1 + 0.1),
            key=abs,
            default=-0.3,
        )
        near = 0.0 if abs(x0 + x1) / 2 < MAST + 0.06 else NEST_BACK
        wood.append(slab(x0, x1, far + 0.02, near, 0.022, 0.045, 0.004))
    # The two brackets under it, plated, to a hoop round the mast.
    for x in (-0.42, 0.42):
        knee = [(0.05, -0.02), (-0.95, -0.02), (-0.95, -0.07), (0.05, -0.75)]
        iron.append(side_prism([(y, z) for y, z in knee], 0.02, x, 0.003))
        iron.append(slab(x - 0.035, x + 0.035, -0.97, 0.05, -0.02, 0.0, 0.003))
    for z in (-0.68, -0.06):
        hoop = arc((0.0, MAST, z), MAST + 0.012, 0.0, 360.0, 32, "XY")[:-1]
        iron.append(tube(hoop, 0.02, 6, closed=True))
        for x in (-1.0, 1.0):
            iron.append(tube([(x * 0.42, 0.03, z), (x * MAST * 0.8, MAST * 0.4, z)], 0.016, 6))
    # The lookouts' bell on the mast over it, and the telephone in its box.
    brass, bracket, rope = hung_bell(0.13, 0.24, 0.0)
    lift = (0.0, 0.0, NEST + 0.72)
    iron.append(move(bracket, lift))
    box = slab(0.36, 0.6, 0.05, 0.22, 0.75, 1.08, 0.01)
    white.append(box)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", move(brass, lift), 40.0)
    mesh(owner, "Canvas", move(rope, lift), 65.0)
    return owner


def oval(wide, high, y, steps=36, grow=0.0):
    return [
        ((wide + grow) * math.cos(a), y, (high + grow) * math.sin(a))
        for a in (2.0 * math.pi * k / steps for k in range(steps))
    ]


def anchor_fluke(side):
    """A palm rising beside the hawse from the crown's end, dished, drawn to its bill, a rib down its back."""
    across = (-1.0, -0.6, 0.0, 0.6, 1.0)
    rows = []
    for height, out, half, thick in (
        (-0.72, 0.60, 0.17, 0.15),
        (-0.55, 0.70, 0.25, 0.14),
        (-0.3, 0.80, 0.28, 0.12),
        (0.0, 0.86, 0.25, 0.1),
        (0.3, 0.87, 0.19, 0.08),
        (0.55, 0.85, 0.11, 0.06),
        (0.72, 0.82, 0.03, 0.04),
    ):
        lean = -0.2 + 0.09 * (height + 0.72)
        front = [
            (side * out + half * a, lean - thick * (0.35 + 0.5 * a * a), height) for a in across
        ]
        back = [
            (side * out + half * a, lean + thick * (0.65 - 0.4 * abs(a)), height)
            for a in reversed(across)
        ]
        rows.append(front + back)
    return loft(rows)


def bower_anchor(at):
    owner = part("bower_anchor", at)
    iron = []
    # The bolster: a heavy oval lip rolled out of her plating round the pipe.
    lip = [(0.2, 0.01), (0.19, -0.05), (0.12, -0.12), (0.03, -0.13), (-0.03, -0.08), (-0.05, 0.02)]
    iron.append(loft([oval(*HAWSE, y, grow=g) for g, y in lip], first=False, last=False))
    hole = loft([oval(*HAWSE, 0.03), oval(*HAWSE, 0.02)])
    # The shank's foot, out of the pipe and down to the crown.
    rows = []
    for y, z, half in (
        (0.0, 0.3, 0.15),
        (-0.12, 0.02, 0.15),
        (-0.2, -0.34, 0.17),
        (-0.2, -0.6, 0.2),
    ):
        rows.append(
            [
                (-half, y, z + 0.12),
                (half, y, z + 0.12),
                (half, y - 0.26, z - 0.04),
                (-half, y - 0.26, z - 0.04),
            ]
        )
    iron.append(loft(rows))
    # The crown: cast across the shank's foot, swelling to its middle, a tripping palm at each end.
    rows = []
    for share in (-1.0, -0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9, 1.0):
        swell = 1.0 - 0.3 * abs(share) ** 1.8 - (0.2 if abs(share) == 1.0 else 0.0)
        rows.append(
            [
                (share * 0.8, -0.24 + 0.2 * swell * math.cos(a), -0.66 + 0.2 * swell * math.sin(a))
                for a in (2.0 * math.pi * k / 14 for k in range(14))
            ]
        )
    iron.append(loft(rows))
    for side in (-1.0, 1.0):
        iron.append(anchor_fluke(side))
        iron.append(slab(*sorted((side * 0.3, side * 0.42)), -0.52, -0.1, -0.86, -0.5, 0.03))
        iron.append(move(cylinder(0.09, 0.08, 14, "X", 0.015), (side * 0.8 - 0.04, -0.24, -0.66)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Dark", hole)
    return owner


def plate(outline):
    """A flat piece of a letter standing LETTER_DEEP out of her plating, open where it meets it."""
    bm = bmesh.new()
    front = [bm.verts.new((x, -LETTER_DEEP, z)) for x, z in outline]
    back = [bm.verts.new((x, 0.0, z)) for x, z in outline]
    bm.faces.new(front)
    for k in range(len(outline)):
        after = (k + 1) % len(outline)
        bm.faces.new((front[k], back[k], back[after], front[after]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if sum(face.normal.y for face in bm.faces if len(face.verts) == len(outline)) > 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    return bm


def bar(x0, x1, z0, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


def serif(x0, x1, z, left=True, right=True):
    """A slab across a stroke's end, its tips fined, at the foot (z 0) or the head (z 1)."""
    a, b = x0 - (SERIF_OUT if left else 0.0), x1 + (SERIF_OUT if right else 0.0)
    if z == 0.0:
        return [(a, 0.0), (b, 0.0), (b, SERIF * 0.5), (x1, SERIF), (x0, SERIF), (a, SERIF * 0.5)]
    return [
        (a, z),
        (a, z - SERIF * 0.5),
        (x0, z - SERIF),
        (x1, z - SERIF),
        (b, z - SERIF * 0.5),
        (b, z),
    ]


def tick(x, z, long, way):
    """The spur at a thin bar's end: at x, from z so long up or down, broadest at the bar."""
    inner = x - way * 0.09
    return [(x, z), (x, z + long), (x - way * 0.03, z + long), (inner, z)]


def ringed_stroke(centre, outer, inner, start, end, steps=28):
    """A round letter's stroke, thick at its sides and thin at head and foot, as rows of four corners."""
    rows = []
    for k in range(steps + 1):
        a = math.radians(start + (end - start) * k / steps)
        row = []
        for (rx, rz), dx in ((outer, 0.0), (inner[0], inner[1])):
            row.append((centre[0] + dx + rx * math.cos(a), centre[1] + rz * math.sin(a)))
        (outer_x, outer_z), (inner_x, inner_z) = row
        rows.append(
            [
                (outer_x, 0.0, outer_z),
                (outer_x, -LETTER_DEEP, outer_z),
                (inner_x, -LETTER_DEEP, inner_z),
                (inner_x, 0.0, inner_z),
            ]
        )
    return loft(rows)


def bowl(x, foot):
    """The round of a P or an R from its stem at x, down to its foot."""
    high = (1.0 - foot) / 2
    middle = 1.0 - high
    turn_ = ringed_stroke(
        (x + 0.17, middle), (0.29, high), ((0.13, high - THIN), 0.0), -90.0, 90.0, 16
    )
    return [
        plate(bar(x - 0.01, x + 0.18, 1.0 - THIN, 1.0)),
        plate(bar(x - 0.01, x + 0.18, foot, foot + THIN)),
        turn_,
    ]


def stem(x0, head=True, foot=True):
    pieces = [bar(x0, x0 + THICK, 0.0, 1.0)]
    if foot:
        pieces.append(serif(x0, x0 + THICK, 0.0))
    if head:
        pieces.append(serif(x0, x0 + THICK, 1.0))
    return [plate(piece) for piece in pieces]


def glyphs():
    arm = 1.0 - THIN

    def ring(wide, high):
        return [(x, 0.5 + z) for x, _, z in oval(wide, high, 0.0, 40)]

    return {
        "a": [
            plate(piece)
            for piece in (
                [(-0.05, 1.0), (0.07, 1.0), (0.44, 0.0), (0.27, 0.0)],
                [(-0.055, 1.0), (0.0, 1.0), (-0.335, 0.0), (-0.395, 0.0)],
                bar(-0.27, 0.3, 0.31, 0.31 + THIN),
                serif(-0.395, -0.335, 0.0),
                serif(0.27, 0.44, 0.0),
            )
        ],
        "c": [
            ringed_stroke((0.0, 0.5), (0.45, 0.51), ((0.29, 0.455), 0.02), 44.0, 316.0),
            plate([(0.33, 0.69), (0.36, 0.69), (0.36, 1.0), (0.33, 0.96)]),
            plate([(0.33, 0.04), (0.36, 0.0), (0.36, 0.31), (0.33, 0.31)]),
        ],
        "e": [
            *stem(-0.3, head=False, foot=False),
            *(
                plate(piece)
                for piece in (
                    bar(-0.385, 0.29, arm, 1.0),
                    bar(-0.385, 0.33, 0.0, THIN),
                    bar(-0.15, 0.16, 0.48, 0.48 + THIN),
                    tick(0.29, 1.0, -0.26, 1.0),
                    tick(0.33, 0.0, 0.29, 1.0),
                    bar(0.13, 0.16, 0.38, 0.64),
                )
            ),
        ],
        "i": stem(-THICK / 2),
        "l": [
            *stem(-0.3, foot=False),
            plate(bar(-0.385, 0.33, 0.0, THIN)),
            plate(tick(0.33, 0.0, 0.3, 1.0)),
        ],
        "n": [
            plate(piece)
            for piece in (
                [(-0.36, 1.0), (-0.36, 0.95), (0.19, 0.0), (0.36, 0.0), (-0.19, 1.0)],
                bar(-0.36, -0.36 + THIN, 0.0, 1.0),
                bar(0.36 - THIN, 0.36, 0.0, 1.0),
                serif(-0.36, -0.36 + THIN, 0.0),
                serif(-0.36, -0.2, 1.0, right=False),
                serif(0.36 - THIN, 0.36, 1.0),
            )
        ],
        "o": [band(ring(0.31, 0.455), ring(0.47, 0.51), -LETTER_DEEP, 0.0, closed=True)],
        "p": [*stem(-0.3), *bowl(-0.14, 0.43)],
        "r": [
            *stem(-0.34),
            *bowl(-0.18, 0.47),
            plate([(-0.03, 0.5), (0.13, 0.5), (0.44, 0.0), (0.27, 0.0)]),
            plate(serif(0.27, 0.44, 0.0, left=False)),
        ],
        "t": [
            *stem(-THICK / 2, head=False),
            plate(bar(-0.42, 0.42, arm, 1.0)),
            plate(tick(0.42, 1.0, -0.27, 1.0)),
            plate(tick(-0.42, 1.0, -0.27, -1.0)),
        ],
        "v": [
            plate(piece)
            for piece in (
                [(-0.44, 1.0), (-0.27, 1.0), (0.07, 0.0), (-0.05, 0.0)],
                [(0.335, 1.0), (0.395, 1.0), (0.055, 0.0), (0.0, 0.0)],
                serif(-0.44, -0.27, 1.0),
                serif(0.335, 0.395, 1.0),
            )
        ],
    }


def letters(at):
    for k, (name, pieces) in enumerate(glyphs().items()):
        # No two pieces' faces in one plane, or they flicker where they cross.
        for step, piece in enumerate(pieces):
            for vert in piece.verts:
                vert.co.y *= 1.0 - 0.015 * step
        cut = join(*pieces)
        xs = [vert.co.x for vert in cut.verts]
        middle = (min(xs) + max(xs)) / 2
        print(f"letter_{name}: {max(xs) - min(xs):.3f} wide")
        owner = part("letter_" + name, (at[0] + 1.2 * k, at[1], at[2]))
        mesh(owner, "Lane", move(cut, (-middle, 0.0, 0.0)), 40.0)


clear()
stage()
places = (
    (lambda at: window("screen_window", at, *SCREEN, winder), (0.0, 0.0, 0.0)),
    (lambda at: window("bridge_window", at, *BRIDGE, strap_plate), (1.5, 0.0, 0.0)),
    (wing_cab, (4.0, 0.0, 0.0)),
    (engine_telegraph, (6.5, 0.0, 0.0)),
    (ships_bell, (7.5, 0.0, 0.0)),
    (crows_nest, (9.5, 0.0, 0.0)),
    (bower_anchor, (12.5, 0.0, 1.0)),
    (letters, (0.0, 0.0, 4.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("titanic")
