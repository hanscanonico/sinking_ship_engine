"""Her holds and lower spaces, built in Blender: exec this file in the live Blender (it reads kit.py
beside it), or run it headless, and it writes art/models/holds/holds.blend, which
tools/export_assets.py exports as assets/models/holds.glb. Carried over from the Unity repo and made
again here (ADR 0328).

    blender -b --factory-startup -P tools/models/holds.py

What dresses a hold, a tank, her shaft tunnel, her steering gear, her chain locker and a ferry's
vehicle deck (`hold_fittings`, `lower_fittings` place each). A part that dresses a box of her data is
set down on the box's foot, scaled along each axis to the box, so its sides stand where the box's do
and its top is the box's; a part on a wall has the wall's face as Y = 0 and stands out of it toward -Y
no deeper than given; a part on a deck lies on Z = 0. Sizes beside each (L along X, D along Y, H up Z).

  hold_frame       a frame up a hull side: a bulb angle, its flange on the plating (0.1 wide, 0.06
                   out, 1.0 high): drawn out to the deckhead
  hold_stringer    a stringer along a hull side (1.0 long, 0.09 out, 0.14 high): drawn out along it
  cargo_rack       a rack over head height: a boarded shelf on two knees, stowed with tied sacks and a
                   lashed crate under a cargo net (1.8 long, 0.55 out; the shelf's top at RACK_SHELF
                   over its foot, the stowage RACK_STOW over that)
  shaft_run        her propeller shaft in its run: the shaft along X, its axis SHAFT_AXIS under the
                   top, between guards with lips over it (1.0 by 0.45, 0.85): drawn out along it
  plummer_block    a plummer block under the shaft, its cap round it, an oil cup on that (0.35 by
                   0.45, 0.85)
  shaft_coupling   a coupling's flanges, bolted, round the shaft (its axis at the pivot)
  shaft_end        the plate that closes a shaft's run (0.45 wide, 0.85 high, its foot on Z = 0),
                   flanged round, and on it, outward (+X), the box its shaft ends in, bolted
  steering_engine  the steering engine: its casing, twin cylinders lagged and banded, a handwheel on
                   its forward face (+X), and on its top the rudder's head and its toothed quadrant
                   (0.8 by 1.6, 1.25)
  chain_bin        a chain locker's bin, plated and stiffened, its cable hanging down its face (-Y)
                   inside its box (2.6 by 0.45, 3.0)
  tank_body        a tank on its seating, plated in strakes, riveted, its manhole on its face (-Y)
                   (2.0 by 2.0, 1.5)
  lane_line        a vehicle deck's lane line, yellow paint (1.0 long, 0.1 wide): drawn out along it
  lashing_point    a lashing point let into the deck: a dished cup, a bar across it (radius 0.06)
  stiffener        a stiffener up a vehicle deck's side (0.06 wide, 0.07 out, 1.0 high): drawn out
  hose_box         a fire hose box, red, its door panelled, a white plate on it (0.6 wide, 0.75 high,
                   0.1 out; its foot on Z = 0)
  notice_plate     a notice's white enamel plate rimmed red, blank (1.0 by 0.3 inside its rim, its
                   middle at the pivot): drawn out to its words, which the game letters on it
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    boards,
    clear,
    cushion,
    cylinder,
    handwheel,
    hexagon,
    join,
    lathe,
    mesh,
    moulded,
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
    strand,
    triangles,
    tube,
    turned,
)

RACK_SHELF = 0.0
RACK_STOW = 0.4
SHAFT_RADIUS = 0.16
SHAFT_AXIS = 0.22


def upright(section):
    """A rolled section of (x, y) points, a metre up from Z = 0."""
    return move(prism(section, 1.0, "Z"), (0.0, 0.0, 0.5))


def hold_frame(at):
    owner = part("hold_frame", at)
    # Its flange on the plating, its web standing out to a bulb.
    section = [
        (-0.05, 0.0),
        (0.05, 0.0),
        (0.05, -0.008),
        (0.047, -0.011),
        (0.014, -0.012),
        (0.0085, -0.0175),
    ]
    section += [
        (0.0075, -0.043),
        (0.0125, -0.0475),
        (0.0145, -0.053),
        (0.0115, -0.0585),
        (0.005, -0.06),
        (-0.0075, -0.06),
    ]
    section += [(-0.0085, -0.0175), (-0.014, -0.012), (-0.047, -0.011), (-0.05, -0.008)]
    mesh(owner, "Iron", upright(section), 40.0)
    return owner


def hold_stringer(at):
    owner = part("hold_stringer", at)
    # Prism's first axis runs down along X.
    section = [
        (-0.07, 0.0),
        (-0.07, -0.0085),
        (-0.067, -0.012),
        (-0.0125, -0.012),
        (-0.008, -0.0165),
        (-0.0075, -0.071),
    ]
    section += [
        (-0.0125, -0.0765),
        (-0.0135, -0.0835),
        (-0.009, -0.0895),
        (0.0045, -0.09),
        (0.0075, -0.0865),
    ]
    section += [(0.008, -0.0165), (0.0125, -0.012), (0.067, -0.012), (0.07, -0.0085), (0.07, 0.0)]
    bar = prism(section, 1.0, "X")
    mesh(owner, "Iron", bar, 40.0)
    return owner


def sack(x, y, z, size, lean, tied):
    """A stuffed sack lying down, slumped, its neck tied at the end it is told."""
    long, wide, high = size
    body = cushion(
        -long / 2,
        long / 2,
        -wide / 2,
        wide / 2,
        0.0,
        high,
        high * 0.16,
        min(wide, high) * 0.46,
        wide * 0.24,
        cells=5,
    )
    for vert in body.verts:
        # Its grain settles: fuller at its foot, creased along its side.
        a, b, c = vert.co
        vert.co.x += 0.006 * math.sin(17.0 * b + 11.0 * c)
        vert.co.y += 0.005 * math.sin(23.0 * a + 9.0 * c) * (1.0 - abs(2 * a / long))
        vert.co.z += 0.005 * math.sin(19.0 * a) * math.sin(15.0 * b) * (c / high)
    neck = turned(
        [
            (0.034, 0.0),
            (0.021, 0.018),
            (0.0165, 0.026),
            (0.025, 0.041),
            (0.032, 0.056),
            (0.0, 0.05),
        ],
        10,
        2,
        "X",
    )
    way = Matrix.Identity(4) if tied > 0 else Matrix.Rotation(math.pi, 4, "Z")
    neck = move(neck, matrix=way @ Matrix.Translation((long / 2 - 0.016, 0.0, high * 0.5)))
    return move(
        join(body, neck), matrix=Matrix.Translation((x, y, z)) @ Matrix.Rotation(lean, 4, "Z")
    )


def cargo_rack(at):
    owner = part("cargo_rack", at)
    long, deep = 1.8, 0.55
    iron, tread, canvas = [], [], []
    tread.append(boards(-long / 2, long / 2, -deep, 0.0, RACK_SHELF - 0.03, RACK_SHELF, 4, 0.004))
    for x in (-long / 2 + 0.15, long / 2 - 0.15):
        # A knee: angle under the shelf and down the plating, a strut across.
        iron.append(
            slab(
                x - 0.03,
                x + 0.03,
                -deep + 0.02,
                -0.004,
                RACK_SHELF - 0.04,
                RACK_SHELF - 0.03,
                0.002,
            )
        )
        iron.append(
            slab(x - 0.04, x + 0.04, -0.01, 0.0, RACK_SHELF - 0.33, RACK_SHELF - 0.04, 0.003)
        )
        iron.append(
            slab(x - 0.005, x + 0.005, -0.045, -0.008, RACK_SHELF - 0.33, RACK_SHELF - 0.04, 0.002)
        )
        iron.append(
            tube([(x, -0.03, RACK_SHELF - 0.24), (x, -deep + 0.08, RACK_SHELF - 0.05)], 0.016, 8)
        )
        for z in (-0.3, -0.19, -0.08):
            iron.append(rivet((x + 0.022, -0.01, RACK_SHELF + z), 0.008))
            iron.append(rivet((x - 0.022, -0.01, RACK_SHELF + z), 0.008))
    # Sacks, a crate, sacks.
    middle = -deep / 2
    for x, lean, way in ((-0.6, 0.15, -1), (0.6, -0.1, 1)):
        canvas.append(sack(x, middle, RACK_SHELF, (0.44, 0.34, 0.19), lean, way))
        canvas.append(
            sack(x + 0.02 * way, middle, RACK_SHELF + 0.166, (0.43, 0.33, 0.19), -lean, -way)
        )
    side, high = 0.46, 0.36
    x0, x1, y0, y1 = -side / 2, side / 2, middle - side / 2, middle + side / 2
    tread.append(
        slab(x0 + 0.008, x1 - 0.008, y0 + 0.008, y1 - 0.008, RACK_SHELF, high - 0.008, 0.0)
    )
    for k in range(4):
        z0 = RACK_SHELF + k * 0.0905
        tread.append(slab(x0, x1, y0, y0 + 0.014, z0, z0 + 0.0865, 0.002))
        for a, b in ((x0, x0 + 0.014), (x1 - 0.014, x1)):
            tread.append(slab(a, b, y0 + 0.015, y1, z0, z0 + 0.0865, 0.002))
    tread.append(boards(x0, x1, y0, y1, high - 0.014, high, 4, 0.004))
    for z in (0.05, 0.31):
        tread.append(slab(x0 - 0.01, x1 + 0.01, y0 - 0.01, y0 + 0.002, z - 0.025, z + 0.025, 0.003))
        for a, b in ((x0 - 0.01, x0 + 0.002), (x1 - 0.002, x1 + 0.01)):
            tread.append(slab(a, b, y0 + 0.003, y1, z - 0.025, z + 0.025, 0.003))
        for x in (x0 + 0.03, -0.07, 0.07, x1 - 0.03):
            iron.append(rivet((x, y0 - 0.01, z), 0.004))
    lashing = [
        (-0.012, y0 - 0.016, 0.0),
        (-0.012, y0 - 0.016, high - 0.004),
        (-0.01, y0 + 0.004, high + 0.007),
        (0.01, y1 - 0.004, high + 0.007),
        (0.012, y1 + 0.007, high - 0.01),
        (0.012, y1 + 0.007, 0.0),
    ]
    canvas.append(strand(lashing, 0.007))
    # The net over it all, from the plating over the stowage to the shelf's edge, slack between knots.
    cell, top = 0.17, RACK_SHELF + RACK_STOW
    count = int(long / cell) + 1

    def cord(k):
        x = -long / 2 + 0.008 + k * cell * 0.9412
        sway = 0.01 * math.sin(k * 2.3)
        return [
            (x, -0.01, top),
            (x + sway, -deep * 0.45, top - 0.012),
            (x, -deep + 0.045, top - 0.045),
            (x - sway, -deep + 0.022, RACK_SHELF + 0.24),
            (x, -deep + 0.012, RACK_SHELF + 0.01),
        ]

    cords = [cord(k) for k in range(count)]
    for line in cords:
        canvas.append(tube(spline(line, 2), 0.0052, 5, caps=False))
    for share, z in ((0.78, 0.1), (0.8, 0.22), (0.9, 0.33)):
        y = -deep + 0.045 - 0.024 * share
        run = []
        for k in range(count):
            x = -long / 2 + 0.008 + k * cell * 0.9412
            run.append((x, y, RACK_SHELF + z))
            if k < count - 1:
                run.append((x + cell / 2, y + 0.004, RACK_SHELF + z - 0.014))
        run[-1] = (long / 2 - 0.004, y, RACK_SHELF + z)
        canvas.append(tube(run, 0.0052, 5, caps=False))
        for x, _, _ in run[::2]:
            canvas.append(
                move(
                    lathe([(0.0, -0.009), (0.0095, -0.004), (0.0095, 0.004), (0.0, 0.009)], 6),
                    (x, y, RACK_SHELF + z),
                )
            )
    # A hook past the rack's end that the net's headrope is made fast to.
    hook = spline(
        [
            (long / 2 - 0.05, -0.006, top - 0.002),
            (long / 2 - 0.02, -0.02, top - 0.002),
            (long / 2 - 0.002, -0.018, top),
            (long / 2 - 0.004, -0.012, top - 0.02),
        ],
        3,
    )
    iron.append(tube(hook, 0.005, 6))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Tread", join(*tread), 40.0)
    mesh(owner, "Canvas", join(*canvas), 65.0)
    return owner


def shaft_run(at):
    owner = part("shaft_run", at)
    long, deep, high = 1.0, 0.45, 0.85
    axis = high - SHAFT_AXIS
    bright = move(cylinder(SHAFT_RADIUS, long, 36, "X"), (-long / 2, 0.0, axis))
    iron = []
    for side in (-1, 1):
        out = side * deep / 2
        # The guard's plate rolled in at its top to a lip, its foot flanged to the stools.
        outline = [
            (out, 0.15),
            (out, high - 0.02),
            (out - side * 0.006, high - 0.006),
            (out - side * 0.02, high),
            (out - side * 0.055, high),
        ]
        outline += [
            (out - side * 0.06, high - 0.006),
            (out - side * 0.055, high - 0.012),
            (out - side * 0.024, high - 0.013),
            (out - side * 0.0115, high - 0.026),
            (out - side * 0.01, 0.15),
        ]
        guard = prism([(-z, y) for y, z in outline], long, "X")
        iron.append(guard)
        iron.append(slab(-long / 2, long / 2, *sorted((out - side * 0.018, out)), 0.15, 0.19, 0.0))
        iron.append(
            slab(
                -long / 2,
                long / 2,
                *sorted((out - side * 0.016, out - side * 0.008)),
                0.5,
                0.53,
                0.0,
            )
        )
    mesh(owner, "Bright", bright, 35.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def plummer_block(at):
    owner = part("plummer_block", at)
    long, deep, high = 0.35, 0.45, 0.85
    axis = high - SHAFT_AXIS
    iron, bright, brass = [], [], []
    half = SHAFT_RADIUS + 0.05
    iron.append(slab(-long / 2, long / 2, -deep / 2 + 0.01, deep / 2 - 0.01, 0.0, 0.045, 0.006))
    # The stool: cast, waisted, webbed up its ends to the bearing it carries.
    outline = [
        (-half, 0.045),
        (half, 0.045),
        (half - 0.02, 0.12),
        (half - 0.045, 0.3),
        (half - 0.03, 0.42),
        (half, axis - 0.02),
    ]
    outline += [
        (half, axis),
        (-half, axis),
        (-half, axis - 0.02),
        (-half + 0.03, 0.42),
        (-half + 0.045, 0.3),
        (-half + 0.02, 0.12),
    ]
    iron.append(side_prism(outline, 0.17, 0.0, 0.008))
    for x in (-0.115, 0.115):
        web = [
            (-half + 0.02, 0.045),
            (half - 0.02, 0.045),
            (half - 0.05, 0.3),
            (half - 0.02, axis - 0.06),
            (-half + 0.02, axis - 0.06),
            (-half + 0.05, 0.3),
        ]
        iron.append(side_prism(web, 0.03, x, 0.004))
    # The joint, its flanges out each side, the cap over the shaft.
    for side in (-1, 1):
        iron.append(
            slab(
                -0.125,
                0.125,
                *sorted((side * (half - 0.05), side * (half + 0.0045))),
                axis - 0.045,
                axis + 0.045,
                0.006,
            )
        )
    cap = [
        (half - 0.028, -0.145),
        (half - 0.008, -0.139),
        (half - 0.008, -0.112),
        (half - 0.022, -0.105),
        (half - 0.022, 0.105),
        (half - 0.008, 0.112),
        (half - 0.008, 0.139),
        (half - 0.028, 0.145),
    ]
    iron.append(move(lathe(cap, 32, "X"), (0.0, 0.0, axis)))
    for x in (-0.075, 0.075):
        for side in (-1, 1):
            bright.append(nut_on((x, side * (half - 0.018), axis + 0.045), 0.032, 0.012))
        for side in (-1, 1):
            bright.append(nut_on((x * 1.9, side * (deep / 2 - 0.035), 0.045), 0.026, 0.008))
    # The white-metal's edge round the shaft, an oil cup over it.
    ring = [
        (SHAFT_RADIUS + 0.002, -0.156),
        (SHAFT_RADIUS + 0.02, -0.154),
        (SHAFT_RADIUS + 0.024, -0.145),
        (SHAFT_RADIUS + 0.024, 0.145),
        (SHAFT_RADIUS + 0.02, 0.154),
        (SHAFT_RADIUS + 0.002, 0.156),
    ]
    brass.append(move(lathe(ring, 32, "X"), (0.0, 0.0, axis)))
    cup = [
        (0.012, -0.012),
        (0.012, 0.0),
        (0.0225, 0.0025),
        (0.024, 0.008),
        (0.024, 0.019),
        (0.02, 0.0235),
        (0.007, 0.0255),
        (0.0065, 0.03),
        (0.0, 0.031),
    ]
    brass.append(move(lathe(cup, 16), (0.0, 0.0, high - 0.034)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def shaft_coupling(at):
    owner = part("shaft_coupling", at)
    bright = []
    for side in (-1, 1):
        flange = [
            (SHAFT_RADIUS, 0.058),
            (SHAFT_RADIUS + 0.004, 0.052),
            (SHAFT_RADIUS + 0.012, 0.046),
            (0.192, 0.045),
            (0.2, 0.039),
            (0.2, 0.0015),
            (0.1985, 0.0),
        ]
        disc = lathe(flange, 40, "X")
        bright.append(disc if side > 0 else move(disc, matrix=Matrix.Rotation(math.pi, 4, "Z")))
    for k in range(8):
        angle = 2 * math.pi * k / 8
        y, z = 0.176 * math.cos(angle), 0.176 * math.sin(angle)
        for side in (-1, 1):
            nut = nut_on((0.0, 0.0, 0.0), 0.03, 0.006, "X")
            way = Matrix.Identity(4) if side > 0 else Matrix.Rotation(math.pi, 4, "Z")
            bright.append(move(nut, matrix=Matrix.Translation((side * 0.044, y, z)) @ way))
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def shaft_end(at):
    owner = part("shaft_end", at)
    deep, high = 0.45, 0.85
    axis = high - SHAFT_AXIS
    half = deep / 2
    iron = [slab(0.0, 0.014, -half, half, 0.13, high, 0.003)]
    # An angle round the plate's edge, riveted; the plate's foot stands on two stools.
    for side in (-1, 1):
        iron.append(
            slab(0.014, 0.024, *sorted((side * half, side * (half - 0.05))), 0.13, high, 0.003)
        )
        iron.append(
            slab(-0.05, 0.05, *sorted((side * half, side * (half - 0.07))), 0.0, 0.13, 0.006)
        )
        for z in (0.19, 0.3, 0.41):
            iron.append(rivet((0.024, side * (half - 0.025), z), 0.009, "X"))
    for z in (0.13, high - 0.05):
        iron.append(slab(0.014, 0.024, -half + 0.05, half - 0.05, z, z + 0.05, 0.003))
    # The box: a flange on the plate, its barrel, a gland run down on studs, a domed cover.
    barrel = [
        (0.205, 0.024),
        (0.208, 0.028),
        (0.208, 0.042),
        (0.203, 0.047),
        (0.176, 0.049),
        (0.17, 0.056),
        (0.17, 0.12),
        (0.175, 0.126),
        (0.192, 0.128),
        (0.196, 0.133),
        (0.196, 0.152),
        (0.191, 0.158),
        (0.15, 0.161),
        (0.09, 0.172),
        (0.0, 0.178),
    ]
    iron.append(move(lathe(barrel, 40, "X"), (0.0, 0.0, axis)))
    bright = []
    for k in range(10):
        angle = 2 * math.pi * (k + 0.5) / 10
        y, z = 0.173 * math.cos(angle), 0.173 * math.sin(angle)
        bright.append(move(nut_on((0.0, 0.0, 0.0), 0.028, 0.008, "X"), (0.156, y, axis + z)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def steering_engine(at):
    owner = part("steering_engine", at)
    long, deep, high = 0.8, 1.6, 1.25
    iron, bright, brass = [], [], []
    case_top = high - 0.3
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.05, 0.006))
    iron.append(
        slab(
            -long / 2 + 0.02, long / 2 - 0.02, -deep / 2 + 0.02, deep / 2 - 0.02, 0.05, 0.085, 0.008
        )
    )
    # The casing cast in one, panelled between ribs, its cover bolted on.
    iron.append(
        slab(
            -long / 2 + 0.05,
            long / 2 - 0.05,
            -deep / 2 + 0.05,
            deep / 2 - 0.05,
            0.08,
            case_top - 0.04,
            0.02,
            2,
        )
    )
    iron.append(
        slab(
            -long / 2 + 0.03,
            long / 2 - 0.03,
            -deep / 2 + 0.03,
            deep / 2 - 0.03,
            case_top - 0.045,
            case_top,
            0.01,
        )
    )
    for x in (-0.33, -0.1, 0.13, 0.33):
        for side in (-1, 1):
            iron.append(
                slab(
                    x - 0.018,
                    x + 0.018,
                    *sorted((side * (deep / 2 - 0.06), side * (deep / 2 - 0.03))),
                    0.085,
                    case_top - 0.045,
                    0.005,
                )
            )
    for y in (-0.72, -0.36, 0.36, 0.72):
        for side in (-1, 1):
            iron.append(
                slab(
                    *sorted((side * (long / 2 - 0.06), side * (long / 2 - 0.03))),
                    y - 0.018,
                    y + 0.018,
                    0.085,
                    case_top - 0.045,
                    0.005,
                )
            )
    for y in (-0.7, -0.42, -0.14, 0.14, 0.42, 0.7):
        for x in (-0.335, 0.335):
            iron.append(move(hexagon(0.026, 0.012, "Z", 0.0, 0.002), (x, y, case_top)))
    # Twin cylinders on its cover's ends, lagged and banded, their covers bolted, rods in to the crank.
    for side in (-1, 1):
        cx, cz, r = 0.16, case_top + 0.125, 0.12
        barrel = [
            (0.0, 0.0),
            (r, 0.0),
            (r + 0.012, 0.004),
            (r + 0.012, 0.026),
            (r, 0.03),
            (r, 0.33),
            (r + 0.012, 0.334),
            (r + 0.012, 0.356),
            (r - 0.004, 0.362),
            (r * 0.6, 0.372),
            (0.0, 0.376),
        ]
        turn = Matrix.Translation((cx, side * 0.4, cz)) @ (
            Matrix.Identity(4) if side > 0 else Matrix.Rotation(math.pi, 4, "Z")
        )
        iron.append(move(lathe(barrel, 28, "Y"), matrix=turn))
        for y in (0.1, 0.25):
            brass.append(
                move(
                    lathe(
                        [
                            (r, y - 0.012),
                            (r + 0.004, y - 0.01),
                            (r + 0.004, y + 0.01),
                            (r, y + 0.012),
                        ],
                        28,
                        "Y",
                    ),
                    matrix=turn,
                )
            )
        for k in range(8):
            angle = 2 * math.pi * k / 8 + 0.39
            head = move(
                hexagon(0.02, 0.01, "Y", 0.0, 0.002),
                (0.1 * math.cos(angle), 0.364, 0.1 * math.sin(angle)),
            )
            bright.append(move(head, matrix=turn))
        iron.append(
            slab(
                cx - 0.07,
                cx + 0.07,
                *sorted((side * 0.44, side * 0.72)),
                case_top - 0.005,
                case_top + 0.03,
                0.006,
            )
        )
        iron.append(move(slab(-0.05, 0.05, 0.05, 0.28, r * 0.75, r + 0.045, 0.008), matrix=turn))
        bright.append(tube([(cx, side * 0.41, cz), (cx, side * 0.16, cz)], 0.017, 12))
        iron.append(
            slab(
                cx - 0.04,
                cx + 0.04,
                *sorted((side * 0.17, side * 0.235)),
                case_top,
                cz + 0.04,
                0.008,
            )
        )
    bright.append(move(cylinder(0.075, 0.035, 24, "Y", 0.006), (0.16, -0.12, case_top + 0.125)))
    bright.append(move(cylinder(0.075, 0.035, 24, "Y", 0.006), (0.16, 0.085, case_top + 0.125)))
    bright.append(
        tube([(0.16, -0.17, case_top + 0.125), (0.16, 0.17, case_top + 0.125)], 0.025, 12)
    )
    # A handwheel on its forward face (+X), its spindle in a gland.
    rim, arms, hub = handwheel(0.16, 5, 0.0105)
    face = Matrix.Translation((long / 2 - 0.018, 0.0, 0.55)) @ Matrix.Rotation(math.pi / 2, 4, "Y")
    brass.append(move(rim, matrix=face))
    bright += [move(arm, matrix=face) for arm in arms]
    bright.append(move(hub, matrix=face))
    iron.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.06, 0.0),
                    (0.058, 0.01),
                    (0.034, 0.014),
                    (0.03, 0.026),
                    (0.0, 0.026),
                ],
                18,
                "X",
            ),
            (long / 2 - 0.054, 0.0, 0.55),
        )
    )
    # The rudder's head near its after end, the quadrant keyed to it, swinging over the casing.
    sx = -long / 2 + 0.25
    stock = [
        (0.15, case_top),
        (0.15, case_top + 0.022),
        (0.125, case_top + 0.032),
        (0.112, case_top + 0.05),
        (0.112, high - 0.135),
        (0.13, high - 0.128),
        (0.13, high - 0.06),
        (0.112, high - 0.055),
        (0.112, high - 0.03),
    ]
    iron.append(move(lathe(stock, 28), (sx, 0.0, 0.0)))
    z0, z1 = high - 0.118, high - 0.072
    # Arms out to a toothed rim.
    for lean in (-0.62, 0.0, 0.62):
        arm = [(0.1, -0.05), (0.4, -0.032), (0.4, 0.032), (0.1, 0.05)]
        turn = Matrix.Translation((sx, 0.0, (z0 + z1) / 2)) @ Matrix.Rotation(lean, 4, "Z")
        iron.append(move(prism(arm, z1 - z0 - 0.012, "Z", 0.006, 1), matrix=turn))
    rim_line, teeth = [], 26
    for k in range(13):
        angle = -math.pi / 4 + (math.pi / 2) * k / 12
        rim_line.append((0.385 * math.cos(angle), 0.385 * math.sin(angle)))
    for k in range(teeth * 2, -1, -1):
        angle = -math.pi / 4 + (math.pi / 2) * k / (teeth * 2)
        reach = 0.48 if k % 2 else 0.462
        rim_line.append((reach * math.cos(angle), reach * math.sin(angle)))
    iron.append(move(prism(rim_line, z1 - z0, "Z"), (sx, 0.0, (z0 + z1) / 2)))
    head = [
        (0.0, high),
        (0.05, high),
        (0.056, high - 0.004),
        (0.056, high - 0.012),
        (0.122, high - 0.012),
        (0.13, high - 0.018),
        (0.13, high - 0.03),
        (0.0, high - 0.03),
    ]
    bright.append(move(lathe(head, 28), (sx, 0.0, 0.0)))
    bright.append(slab(sx + 0.095, sx + 0.125, -0.014, 0.014, high - 0.13, high - 0.012, 0.002))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def chain_bin(at):
    owner = part("chain_bin", at)
    long, deep, high = 2.6, 0.45, 3.0
    iron, recess = [], 0.13
    face = -deep / 2 + recess
    iron.append(slab(-long / 2, long / 2, face, deep / 2, 0.0, high, 0.006))
    # Its end posts, its coaming, a sill at its foot: channels, their webs out.
    for x in (-long / 2, long / 2 - 0.06):
        iron.append(slab(x, x + 0.06, -deep / 2, face, 0.0, high, 0.006))
    for z0, z1 in ((high - 0.08, high), (0.0, 0.09)):
        iron.append(slab(-long / 2 + 0.061, long / 2 - 0.061, -deep / 2, face, z0, z1, 0.006))
    for z in (1.0, 1.95):
        iron.append(
            slab(
                -long / 2 + 0.061, long / 2 - 0.061, face - 0.007, face, z - 0.045, z + 0.045, 0.002
            )
        )
        for k in range(23):
            x = -long / 2 + 0.12 + k * (long - 0.24) / 22
            for shift in (-0.025, 0.025):
                iron.append(rivet((x, face - 0.007, z + shift), 0.009))
    for x in (-0.87, 0.0, 0.87):
        iron.append(slab(x - 0.006, x + 0.006, face - 0.045, face, 0.091, high - 0.081, 0.002))
        iron.append(
            slab(x - 0.028, x + 0.028, face - 0.05, face - 0.042, 0.091, high - 0.081, 0.002)
        )
    # Her cables, stud link on stud link, down its face from the pipes overhead.
    half, wire = 0.062, 0.0125
    for share in (0.3, 0.7):
        x = -long / 2 + long * share
        z, k = high - 0.15, 0
        iron.append(
            move(
                lathe([(0.05, 0.0), (0.06, 0.004), (0.064, 0.02), (0.05, 0.03)], 20, "-Z"),
                (x, face - 0.055, high - 0.08),
            )
        )
        while z > 0.3:
            flat = k % 2 == 0
            ring = []
            for step in range(14):
                angle = 2 * math.pi * step / 14
                a = half * 0.66 * math.cos(angle)
                b = half * (math.copysign(abs(math.sin(angle)) ** 0.8, math.sin(angle)))
                ring.append((a, 0.0, b))
            shackle = join(
                tube(ring, wire, 7, closed=True),
                tube([(-half * 0.62, 0.0, 0.0), (half * 0.62, 0.0, 0.0)], wire * 0.7, 6),
            )
            sway = 0.012 * math.sin(z * 2.1 + share * 9.0)
            turn = Matrix.Translation((x + sway, face - 0.055, z)) @ Matrix.Rotation(
                math.radians(38 if flat else -52), 4, "Z"
            )
            iron.append(move(shackle, matrix=turn))
            z -= (half - wire) * 2.0
            k += 1
        # Fallen in a heap at its foot.
        for index in range(9):
            angle = index * 2.4
            turn = (
                Matrix.Translation((x + 0.1 * math.sin(angle), face - 0.046, 0.15 + 0.018 * index))
                @ Matrix.Rotation(angle, 4, "Y")
                @ Matrix.Rotation(1.1 + index, 4, "Z")
            )
            ring = [
                (
                    half * 0.66 * math.cos(2 * math.pi * s / 14),
                    0.0,
                    half * math.sin(2 * math.pi * s / 14),
                )
                for s in range(14)
            ]
            heap = tube(ring, wire, 7, closed=True)
            iron.append(
                move(
                    heap,
                    matrix=Matrix.Translation((0.0, 0.0, 0.0))
                    @ turn
                    @ Matrix.Diagonal((1.0, 0.7, 1.0, 1.0)),
                )
            )
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def tank_body(at):
    owner = part("tank_body", at)
    long, deep, high = 2.0, 2.0, 1.5
    iron, bright = [], []
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.1, 0.006))
    iron.append(
        slab(
            -long / 2 + 0.03,
            long / 2 - 0.03,
            -deep / 2 + 0.03,
            deep / 2 - 0.03,
            0.1,
            high - 0.01,
            0.015,
            2,
        )
    )
    # Its strakes lapped, a riveted butt between them; an angle round its foot and its crown.
    sides = (
        (Matrix.Identity(4), long),
        (Matrix.Rotation(math.pi / 2, 4, "Z"), deep),
        (Matrix.Rotation(math.pi, 4, "Z"), long),
        (Matrix.Rotation(-math.pi / 2, 4, "Z"), deep),
    )
    for turn, wide in sides:
        out = (deep if wide == long else long) / 2
        bits = []
        for z0, z1, proud in (
            (0.1, 0.17, 0.0055),
            (0.54, 0.6, 0.012),
            (0.98, 1.04, 0.012),
            (high - 0.07, high, 0.0055),
        ):
            bits.append(
                slab(-wide / 2 + proud, wide / 2 - proud, -out + proud, -out + 0.034, z0, z1, 0.003)
            )
            count = 20
            for k in range(count):
                x = -wide / 2 + 0.07 + (wide - 0.14) * k / (count - 1)
                bits.append(rivet((x, -out + proud, (z0 + z1) / 2), 0.0095))
        for x in (-wide / 6, wide / 6):
            bits.append(
                slab(x - 0.035, x + 0.035, -out + 0.018, -out + 0.034, 0.171, high - 0.071, 0.002)
            )
            for k in range(12):
                z = 0.21 + (high - 0.32) * k / 11
                if min(abs(z - 0.57), abs(z - 1.01)) > 0.045:
                    for shift in (-0.018, 0.018):
                        bits.append(rivet((x + shift, -out + 0.018, z), 0.0085))
        iron.append(move(join(*bits), matrix=turn))
    # The manhole on its face: a dished door on studs under a pair of dogs.
    seat = [
        (0.0, 0.03),
        (0.16, 0.03),
        (0.2, 0.027),
        (0.215, 0.022),
        (0.25, 0.021),
        (0.256, 0.016),
        (0.256, 0.0),
    ]
    centre = (0.0, -deep / 2 + 0.031, 0.79)
    iron.append(move(lathe(seat, 32, "-Y"), centre))
    for k in range(12):
        angle = 2 * math.pi * k / 12
        spot = (0.234 * math.cos(angle), -deep / 2 + 0.0105, centre[2] + 0.234 * math.sin(angle))
        bright.append(move(hexagon(0.026, 0.0095, "-Y", 0.0, 0.002), spot))
    grip = spline(
        [
            (-0.07, -deep / 2 + 0.003, 0.79),
            (-0.055, -deep / 2 - 0.001, 0.79),
            (0.055, -deep / 2 - 0.001, 0.79),
            (0.07, -deep / 2 + 0.003, 0.79),
        ],
        3,
    )
    iron.append(tube(grip, 0.007, 6))
    # A gauge pipe and its cock, a vent on its crown kept under its top.
    for x in (0.52,):
        bright.append(
            tube([(x, -deep / 2 + 0.013, 0.24), (x, -deep / 2 + 0.013, high - 0.16)], 0.0115, 10)
        )
        for z in (0.26, high - 0.18):
            bright.append(move(hexagon(0.03, 0.03, "Z", -0.015, 0.002), (x, -deep / 2 + 0.0165, z)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def lane_line(at):
    owner = part("lane_line", at)
    mesh(owner, "Lane", slab(-0.5, 0.5, -0.05, 0.05, 0.0, 0.004, 0.0), 35.0)
    return owner


def lashing_point(at):
    owner = part("lashing_point", at)
    cup = [
        (0.0, 0.0012),
        (0.026, 0.0016),
        (0.04, 0.0034),
        (0.0455, 0.0062),
        (0.053, 0.0068),
        (0.0585, 0.0045),
        (0.06, 0.0),
    ]
    iron = [lathe(cup, 20)]
    bar = spline(
        [(-0.046, 0.0, 0.004), (-0.026, 0.0, 0.0095), (0.026, 0.0, 0.0095), (0.046, 0.0, 0.004)], 3
    )
    iron.append(tube(bar, 0.0045, 8))
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def stiffener(at):
    owner = part("stiffener", at)
    section = [
        (-0.03, 0.0),
        (0.03, 0.0),
        (0.03, -0.0085),
        (0.027, -0.0115),
        (0.0115, -0.012),
        (0.0075, -0.0165),
    ]
    section += [
        (0.0065, -0.054),
        (0.0115, -0.0585),
        (0.013, -0.0635),
        (0.0105, -0.0685),
        (0.0045, -0.07),
        (-0.0065, -0.07),
    ]
    section += [(-0.0075, -0.0165), (-0.0115, -0.012), (-0.027, -0.0115), (-0.03, -0.0085)]
    mesh(owner, "Iron", upright(section), 40.0)
    return owner


def hose_box(at):
    owner = part("hose_box", at)
    red, white, brass = [], [], []
    # A pressed box, its roof drawn out over its door, the door panelled and hinged.
    red.append(slab(-0.29, 0.29, -0.078, 0.0, 0.0, 0.735, 0.006))
    roof = [(0.0, 0.735), (-0.092, 0.722), (-0.1, 0.728), (-0.1, 0.735), (-0.02, 0.75), (0.0, 0.75)]
    red.append(side_prism(roof, 0.6, 0.0, 0.0015))
    swage = (
        (0.0, 0.0),
        (0.0, 0.011),
        (0.003, 0.014),
        (0.03, 0.014),
        (0.036, 0.011),
        (0.041, 0.0075),
        (0.046, 0.0075),
    )
    red.append(
        moulded(-0.274, 0.274, 0.02, 0.712, swage, -0.078, radius=0.022, steps=4, filled=True)
    )
    plate = ((0.0, 0.0), (0.0, 0.0022), (0.0025, 0.0036), (0.005, 0.0036))
    white.append(moulded(-0.2, 0.2, 0.52, 0.64, plate, -0.0855, radius=0.01, steps=3, filled=True))
    for x in (-0.188, 0.188):
        brass.append(
            move(
                lathe([(0.0055, 0.0), (0.0045, 0.0018), (0.0, 0.0026)], 8, "-Y"), (x, -0.089, 0.58)
            )
        )
    for z in (0.14, 0.59):
        brass.append(move(cylinder(0.0062, 0.075, 10, "Z", 0.001, -0.0375), (-0.279, -0.0865, z)))
        brass.append(slab(-0.279, -0.246, -0.0948, -0.0915, z - 0.032, z + 0.032, 0.001))
    # A turn handle on its rose.
    brass.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.019, 0.0),
                    (0.018, 0.003),
                    (0.009, 0.0055),
                    (0.0075, 0.013),
                    (0.0, 0.013),
                ],
                14,
                "-Y",
            ),
            (0.243, -0.0918, 0.36),
        )
    )
    handle = [
        (-0.0085, 0.01),
        (0.0085, 0.01),
        (0.0105, 0.0),
        (0.0075, -0.03),
        (0.009, -0.062),
        (0.0, -0.07),
        (-0.009, -0.062),
        (-0.0075, -0.03),
        (-0.0105, 0.0),
    ]
    brass.append(move(prism(handle, 0.0085, "-Y", 0.0025, 1), (0.243, -0.1085, 0.36)))
    # A nozzle in its clips under the plate, a red key glass beside it left to the paint.
    nozzle = [
        (0.0, 0.0),
        (0.0125, 0.0),
        (0.0125, 0.018),
        (0.0095, 0.022),
        (0.0085, 0.13),
        (0.0055, 0.168),
        (0.0072, 0.172),
        (0.0072, 0.18),
        (0.0, 0.18),
    ]
    brass.append(move(lathe(nozzle, 14, "X"), (-0.13, -0.096, 0.24)))
    for x in (-0.09, 0.01):
        red.append(slab(x - 0.006, x + 0.006, -0.1, -0.084, 0.224, 0.256, 0.002))
    mesh(owner, "Signal", join(*red), 40.0)
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def notice_plate(at):
    owner = part("notice_plate", at)
    half_w, half_h, border = 0.5, 0.15, 0.025
    rim = (
        (0.0, 0.0),
        (0.0, 0.0075),
        (0.003, 0.0115),
        (0.0085, 0.014),
        (0.0165, 0.014),
        (0.0215, 0.0115),
        (border, 0.0095),
    )
    mesh(
        owner,
        "Signal",
        moulded(-half_w - border, half_w + border, -half_h - border, half_h + border, rim),
        40.0,
    )
    field = ((0.0, 0.0095), (0.004, 0.0112), (0.012, 0.0118))
    mesh(owner, "White", moulded(-half_w, half_w, -half_h, half_h, field, filled=True), 35.0)
    return owner


clear()
stage()
places = (
    (hold_frame, (0.0, 0.0, 0.0)),
    (hold_stringer, (0.6, 0.0, 0.5)),
    (cargo_rack, (2.5, 0.0, 1.9)),
    (shaft_run, (5.0, 0.0, 0.0)),
    (plummer_block, (5.0, 0.0, 0.0)),
    (shaft_coupling, tuple(Vector((5.5, 0.0, 0.85 - SHAFT_AXIS)))),
    (shaft_end, (6.1, 0.0, 0.0)),
    (steering_engine, (7.5, 0.0, 0.0)),
    (chain_bin, (10.0, 0.0, 0.0)),
    (tank_body, (13.0, 0.0, 0.0)),
    (lane_line, (0.0, -3.0, 0.0)),
    (lashing_point, (1.0, -3.0, 0.0)),
    (stiffener, (2.0, -3.0, 0.0)),
    (hose_box, (3.0, -3.0, 0.0)),
    (notice_plate, (5.0, -3.0, 1.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("holds")
