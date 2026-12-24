"""Her machinery, built in Blender: exec this file in the live Blender (it reads kit.py beside it), or
run it headless, and it writes art/models/machinery/machinery.blend, which tools/export_assets.py
exports as assets/models/machinery.glb. Carried over from the Unity repo and made again here
(ADR 0328).

    blender -b --factory-startup -P tools/models/machinery.py

Each part dresses a machinery box of her data — a box thicker than a wall and taller than
furniture standing on a machinery room's floor (`machinery` says which box is what) — or stands flat on one of that
room's walls. The game sets a box's part down on the box's foot, scaled along each axis to
the box, so its sides stand where the box's do and its top is the box's (`machinery_fittings`). A part is made to the size given beside it here (L along X, D along
Y, H up Z), its pivot on the floor under the middle of its footprint; a part on a wall has
the wall's face as Y = 0 and stands out of it toward -Y no deeper than given.

  engine_bay      a bay of an inverted triple-expansion engine, one cylinder's: its bedplate,
                  its crankcase with an inspection door on either face, four columns at its
                  corners with the piston rod, crosshead, guides and connecting rod bright
                  between them, the cylinder block, and on it the cylinder in its lagging
                  under painted sheet steel, banded in brass, under its bright cover, its valve chest at +Y (2.0 by 2.0, 3.0); an
                  engine is so many bays along its length
  engine_controls the driver's station on an engine's after face: a gauge board of three
                  gauges, the starting wheel and the reversing lever (1.0 wide, 1.0 high, 0.1 out)
  aux_machine     a pump or a dynamo on its bedplate: a motor drum along X and a pump barrel,
                  flanged, its pipe up (1.0 by 1.0, 1.5)
  condenser       a condenser or a feed heater: a drum along X on saddles, its end covers
                  bolted, branches up from it (4.0 by 1.2, 2.0)
  boiler_shell    a double-ended Scotch boiler lying along X on its saddles, its riveted
                  seams round it, its ends flat FRONT_DEPTH inside its box (6.0 by 4.8, 4.8)
  boiler_front    the front on a boiler's end: three furnaces, their doors' air slots and
                  their ashpits glowing with the fire, the smoke box doors over them, two
                  water gauge glasses and the pressure gauge (4.8 across, 4.8 high, FRONT_DEPTH
                  out); on a bulkhead it is a boiler set in it, drawn smaller
  boiler_front_fired the same, the firing door of its middle furnace up on its stay
  boiler_uptake   the uptake over a boiler into the casing under the deck (6.0 by 4.8, 1.0)
  side_pipe       a bare pipe along X, its centre PIPE_OUT off a wall (1.0 long, radius 0.05)
  pipe_flange     a pipe's bolted flange across X (radius 0.12)
  pipe_bracket    a clip holding a side pipe off its wall (0.1 wide, PIPE_OUT + 0.06 out)
  gauge_board     a board of two gauges on a bulkhead (0.76 wide, 0.48 high, 0.05 out)
  fire_buckets    a shelf of three red fire buckets on a bulkhead (0.9 wide, 0.2 out)
  coal_face       coal heaped against a bunker's face, a lump proud of the next (1.0 by 1.0,
                  0.05 out at most)
  stoking_tools   a shovel and a fire rake hung flat on a bunker's face (0.6 wide, 2.0 high, 0.06 out)
  lp_turbine      a low-pressure turbine (5.6 along X, her length; 7.6 by Y; 6.6 high): its
                  casing a drum along X, ribbed, split at its axis by a bolted joint, its end
                  covers coned in to the bearings on their pedestals, the shaft out at +X;
                  under it the exhaust trunk out to both sides, to the condensers; on top the
                  two receiver pipes the engines' exhaust comes in by, flanged at its top
Main steam pipes, each made along X through its pivot (the pipe's axis), STEAM_RADIUS round
its lagging; the game sets each along a leg of a route and scales it across to its line's:
  steam_pipe      a lagged pipe, its lagging's canvas painted white, banded at its ends (1.0 long)
  steam_flange    two bolted flanges at X = 0 on a bare neck, where lengths of pipe meet
  steam_bend      the cast bend or tee a pipe turns at, round at its pivot
  steam_valve     a stop valve on the line: its globe body flanged at either end, the bonnet,
                  yoke and spindle up +Z under its handwheel (0.6 long, 0.5 high over the axis)
  steam_clip      a strap round the pipe, its lug on top, a hanger's foot
  hanger_rod      the hanger's rod from the clip's lug up to the deckhead (1.0 high, drawn to it)
A gallery's floor:
  floor_grating   a metre of steel grating laid on a flat: bearing bars on edge along X
                  GRATING_PITCH apart, cross rods, a binding bar round it; its top GRATING_PROUD
                  over the deck it lies on (Z = 0), its bars sunk into it under that
"""

import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    band,
    bolt,
    bolted,
    clear,
    cylinder,
    faced,
    handwheel,
    hexagon,
    join,
    lathe,
    loft,
    mesh,
    move,
    nut_on,
    part,
    prism,
    rivet,
    rounded,
    save,
    side_prism,
    slab,
    spline,
    stage,
    triangles,
    tube,
    turned,
)

FRONT_DEPTH = 0.12
PIPE_OUT = 0.08
STEAM_RADIUS = 0.1
GRATING_PITCH = 0.04
GRATING_PROUD = 0.012

HALF_TURN = Matrix.Rotation(math.pi, 4, "Z")


def plate(x0, x1, y, out, z0, z1, bevel=0.003):
    """A plate on a face at y, standing out so far toward the sign of out."""
    return slab(x0, x1, min(y, y + out), max(y, y + out), z0, z1, bevel)


def gauge(at, radius, needle=0.6):
    """A round gauge on a face looking -Y: its brass case and rim, its white dial, its marks and its
    needle in iron."""
    x, y, z = at
    case = [
        (0.0, 0.0),
        (radius * 0.94, 0.0),
        (radius * 0.96, 0.012),
        (radius, 0.015),
        (radius, 0.0205),
    ]
    case += [
        (radius * 0.965, 0.025),
        (radius * 0.9, 0.0255),
        (radius * 0.86, 0.022),
        (radius * 0.855, 0.0145),
    ]
    brass = move(lathe(case, 28, "-Y"), (x, y, z))
    white = move(lathe([(radius * 0.858, 0.015), (0.0, 0.015)], 28, "-Y"), (x, y, z))
    marks = []
    for k in range(13):
        turn = Matrix.Translation((x, y, z)) @ Matrix.Rotation(
            math.radians(-130 + 260 * k / 12), 4, "Y"
        )
        long = 0.16 if k % 3 == 0 else 0.09
        marks.append(
            move(
                slab(
                    -radius * 0.014,
                    radius * 0.014,
                    -0.0162,
                    -0.0149,
                    radius * (0.8 - long),
                    radius * 0.8,
                    0.0,
                ),
                matrix=turn,
            )
        )
    hand = [
        (-radius * 0.035, -radius * 0.2),
        (radius * 0.035, -radius * 0.2),
        (radius * 0.03, 0.0),
        (radius * 0.008, radius * 0.66),
        (-radius * 0.008, radius * 0.66),
        (-radius * 0.03, 0.0),
    ]
    turn = Matrix.Translation((x, y - 0.0178, z)) @ Matrix.Rotation(needle, 4, "Y")
    marks.append(move(prism(hand, 0.0014, "-Y"), matrix=turn))
    marks.append(move(cylinder(radius * 0.075, 0.0045, 10, "-Y", 0.001), (x, y - 0.0155, z)))
    return brass, white, join(*marks)


def bands(half_x, half_y, z0, z1, depth=0.03):
    """A bright band round the faces of a block from one height to another, no wider than depth."""
    made = []
    for side in (-1, 1):
        made.append(
            slab(-half_x, half_x, *sorted((side * half_y, side * (half_y - depth))), z0, z1, 0.004)
        )
        made.append(
            slab(
                *sorted((side * half_x, side * (half_x - depth))),
                -half_y + depth,
                half_y - depth,
                z0,
                z1,
                0.004,
            )
        )
    return made


def engine_bay(at):
    owner = part("engine_bay", at)
    long, deep, high = 2.0, 2.0, 3.0
    iron, bright, brass = [], [], []
    case_top, columns_top, block_top = 0.24 * high, 0.55 * high, 0.63 * high
    # The bedplate on its holding-down bolts, the crankcase on it, a bright band round its top.
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.1, 0.008))
    iron.append(slab(-long / 2, long / 2, -deep / 2 + 0.05, deep / 2 - 0.05, 0.1, 0.15, 0.01))
    iron.append(
        slab(-long / 2, long / 2, -deep / 2 + 0.07, deep / 2 - 0.07, 0.15, case_top - 0.03, 0.01)
    )
    bright += bands(long / 2, deep / 2, case_top - 0.03, case_top)
    iron.append(
        slab(
            -long / 2 + 0.03,
            long / 2 - 0.03,
            -deep / 2 + 0.03,
            deep / 2 - 0.03,
            case_top - 0.03,
            case_top - 0.001,
            0.0,
        )
    )
    for side in (-1, 1):
        face = side * (deep / 2 - 0.07)
        for k in range(8):
            x = -long / 2 + 0.125 + k * 0.25
            bright.append(nut_on((x, side * (deep / 2 - 0.025), 0.1), 0.034, 0.012))
        for x in (-0.985, -0.5, 0.5, 0.985):
            iron.append(
                plate(x - 0.015, x + 0.015, face, side * 0.045, 0.15, case_top - 0.031, 0.006)
            )
        # An inspection door on either face: its lid on studs, a brass rim, a bow handle.
        turn = Matrix.Translation((0.0, face, (0.15 + case_top) / 2)) @ (
            HALF_TURN if side > 0 else Matrix.Identity(4)
        )
        door = [
            move(
                prism(rounded(-0.36, -0.235, 0.36, 0.235, 0.05), 0.014, "-Y", 0.004, 1),
                (0.0, -0.007, 0.0),
            )
        ]
        door.append(
            move(
                prism(rounded(-0.29, -0.165, 0.29, 0.165, 0.04), 0.012, "-Y", 0.005, 1),
                (0.0, -0.019, 0.0),
            )
        )
        for spot in rounded(-0.325, -0.2, 0.325, 0.2, 0.04, 1) + [
            (-0.15, -0.2),
            (0.0, -0.2),
            (0.15, -0.2),
            (-0.15, 0.2),
            (0.0, 0.2),
            (0.15, 0.2),
            (-0.325, 0.0),
            (0.325, 0.0),
        ]:
            bright.append(move(bolt((spot[0], -0.014, spot[1]), 0.022, "-Y", 0.011), matrix=turn))
        iron.append(move(join(*door), matrix=turn))
        sight = [
            (0.075, 0.0),
            (0.078, 0.012),
            (0.09, 0.0165),
            (0.107, 0.0145),
            (0.113, 0.008),
            (0.113, 0.0),
        ]
        brass.append(move(move(lathe(sight, 28, "-Y"), (0.0, -0.025, 0.0)), matrix=turn))
        brass.append(
            move(
                move(lathe([(0.0, 0.004), (0.077, 0.004)], 28, "-Y"), (0.0, -0.025, 0.0)),
                matrix=turn,
            )
        )
        for x in (-0.2, 0.2):
            line = [
                (x, -0.025, -0.06),
                (x, -0.05, -0.055),
                (x, -0.056, -0.03),
                (x, -0.056, 0.03),
                (x, -0.05, 0.055),
                (x, -0.025, 0.06),
            ]
            brass.append(move(tube(line, 0.0075, 8), matrix=turn))
    # The columns at its corners: cast, splayed to a foot and a head, a web up each.
    for x in (-1, 1):
        for y in (-1, 1):
            cx, cy = x * (long / 2 - 0.12), y * (deep / 2 - 0.12)
            shape = [
                (-0.115, case_top),
                (0.115, case_top),
                (0.115, case_top + 0.035),
                (0.075, case_top + 0.07),
                (0.058, case_top + 0.18),
            ]
            shape += [
                (0.052, columns_top - 0.22),
                (0.075, columns_top - 0.09),
                (0.115, columns_top - 0.035),
                (0.115, columns_top),
            ]
            shape += [(-a, b) for a, b in reversed(shape[2:])]
            iron.append(move(side_prism(shape, 0.13, 0.0, 0.01), (cx, cy, 0.0)))
            iron.append(
                slab(
                    cx - 0.115,
                    cx + 0.115,
                    cy - 0.115,
                    cy + 0.115,
                    case_top,
                    case_top + 0.034,
                    0.008,
                )
            )
            iron.append(
                slab(
                    cx - 0.115,
                    cx + 0.115,
                    cy - 0.115,
                    cy + 0.115,
                    columns_top - 0.034,
                    columns_top,
                    0.008,
                )
            )
            iron.append(
                slab(
                    cx - 0.092,
                    cx + 0.092,
                    cy - 0.016,
                    cy + 0.016,
                    case_top + 0.03,
                    columns_top - 0.03,
                    0.006,
                )
            )
            for a in (-0.09, 0.09):
                for b in (-0.09, 0.09):
                    bright.append(nut_on((cx + a, cy + b, case_top + 0.034), 0.026, 0.008))
    # Tie bars crossed between the columns on the after side, an oil box and its pipes on one.
    for y in (-1, 1):
        rail = y * (deep / 2 - 0.12)
        bright.append(
            tube(
                [
                    (-long / 2 + 0.19, rail, columns_top - 0.13),
                    (long / 2 - 0.19, rail, columns_top - 0.13),
                ],
                0.016,
                10,
            )
        )
    brass.append(
        slab(
            -long / 2 + 0.07,
            -long / 2 + 0.17,
            -deep / 2 + 0.005,
            -deep / 2 + 0.055,
            1.2,
            1.31,
            0.006,
        )
    )
    brass.append(
        slab(
            -long / 2 + 0.063,
            -long / 2 + 0.177,
            -deep / 2 + 0.001,
            -deep / 2 + 0.06,
            1.308,
            1.322,
            0.004,
        )
    )
    for k in range(4):
        x = -long / 2 + 0.09 + k * 0.02
        line = spline(
            [
                (x, -deep / 2 + 0.03, 1.2),
                (x + 0.02, -deep / 2 + 0.04, 1.1),
                (x + 0.2 + 0.05 * k, -0.6, 1.0 - 0.03 * k),
                (-0.13, -0.24, 0.98 - 0.03 * k),
            ],
            4,
        )
        brass.append(tube(line, 0.0055, 6))
    # The guides behind the rod, the rod in its gland, the crosshead and the forked connecting rod.
    head = (case_top + columns_top) / 2 + 0.1
    for x in (-1, 1):
        for y in (-1, 1):
            bright.append(
                slab(
                    *sorted((x * 0.17, x * 0.24)),
                    y * 0.22 - 0.03,
                    y * 0.22 + 0.03,
                    case_top + 0.05,
                    columns_top - 0.02,
                    0.006,
                )
            )
        iron.append(
            slab(*sorted((x * 0.24, x * 0.29)), -0.27, 0.27, case_top + 0.02, columns_top, 0.008)
        )
        iron.append(
            slab(*sorted((x * 0.29, x * 0.36)), -0.02, 0.02, case_top + 0.02, columns_top, 0.006)
        )
        bright.append(
            slab(*sorted((x * 0.115, x * 0.168)), -0.18, 0.18, head - 0.12, head + 0.12, 0.008)
        )
    iron.append(slab(-0.5, 0.5, -0.32, 0.32, case_top, case_top + 0.05, 0.01))
    iron.append(slab(-0.44, 0.44, -0.28, 0.28, case_top + 0.05, case_top + 0.08, 0.01))
    bright.append(cylinder(0.06, columns_top - head, 24, "Z", 0.0, head))
    gland = [
        (0.062, 0.0),
        (0.125, 0.0),
        (0.125, 0.028),
        (0.092, 0.034),
        (0.092, 0.075),
        (0.15, 0.08),
        (0.15, 0.11),
        (0.062, 0.11),
    ]
    brass.append(move(lathe(gland, 28), (0.0, 0.0, columns_top - 0.11)))
    for k in range(4):
        angle = math.pi / 4 + k * math.pi / 2
        bright.append(
            move(
                nut_on((0.0, 0.0, 0.0), 0.024, 0.02),
                matrix=Matrix.Translation(
                    (0.11 * math.cos(angle), 0.11 * math.sin(angle), columns_top - 0.11)
                )
                @ Matrix.Rotation(math.pi, 4, "X"),
            )
        )
    bright.append(slab(-0.112, 0.112, -0.11, 0.11, head - 0.075, head + 0.085, 0.016, 2))
    bright.append(move(cylinder(0.055, 0.4, 24, "Y", 0.006), (0.0, -0.2, head)))
    lean = math.atan2(0.12, head - case_top)
    down = Matrix.Translation((0.0, 0.0, head)) @ Matrix.Rotation(math.pi - lean, 4, "Y")
    rod = [
        (0.034, 0.1),
        (0.036, 0.2),
        (0.046, head - case_top - 0.04),
        (0.06, head - case_top + 0.02),
    ]
    bright.append(move(turned(rod, 16, 2), matrix=down))
    for y in (-1, 1):
        fork = [
            (-0.07, -0.07),
            (0.07, -0.07),
            (0.07, 0.06),
            (0.045, 0.12),
            (-0.045, 0.12),
            (-0.07, 0.06),
        ]
        arm = move(prism(fork, 0.055, "-Y", 0.01, 1), (0.0, y * 0.142, 0.0))
        bright.append(move(arm, matrix=down))
        for x in (-0.05, 0.05):
            bright.append(
                move(
                    nut_on((x, y * 0.142, -0.07), 0.028, 0.012),
                    matrix=down
                    @ Matrix.Translation((0.0, 0.0, -0.14))
                    @ Matrix.Rotation(math.pi, 4, "X")
                    @ Matrix.Translation((0.0, 0.0, 0.0)),
                )
            )
    # The cylinder block, ribbed under its bright cornice.
    iron.append(
        slab(
            -long / 2 + 0.001,
            long / 2 - 0.001,
            -deep / 2 + 0.03,
            deep / 2 - 0.03,
            columns_top + 0.01,
            block_top - 0.04,
            0.01,
        )
    )
    iron.append(
        slab(-long / 2, long / 2, -deep / 2, deep / 2, columns_top, columns_top + 0.05, 0.008)
    )
    for side in (-1, 1):
        for x in (-0.75, -0.25, 0.25, 0.75):
            iron.append(
                plate(
                    x - 0.014,
                    x + 0.014,
                    side * (deep / 2 - 0.03),
                    side * 0.024,
                    columns_top + 0.05,
                    block_top - 0.041,
                    0.005,
                )
            )
    bright += bands(long / 2, deep / 2, block_top - 0.04, block_top)
    iron.append(
        slab(
            -long / 2 + 0.03,
            long / 2 - 0.03,
            -deep / 2 + 0.03,
            deep / 2 - 0.03,
            block_top - 0.04,
            block_top - 0.001,
            0.0,
        )
    )
    # The cylinder in its lagging under painted sheet steel (#231: never the saloon's mahogany),
    # brass bands round it, under its bright cover on studs.
    radius, cover = 0.43 * deep, high - 0.07
    tall = cover - block_top
    lagged = [
        (radius + 0.02, block_top),
        (radius + 0.02, block_top + 0.05),
        (radius, block_top + 0.065),
    ]
    lagged += [(radius, block_top + tall * k / 4 + d) for k in range(1, 4) for d in (0.0,)]
    lagged += [(radius, cover)]
    iron.append(lathe(lagged, 48))
    for share in (0.22, 0.52, 0.82):
        z = block_top + tall * share
        brass.append(
            lathe(
                [
                    (radius, z - 0.02),
                    (radius + 0.0075, z - 0.018),
                    (radius + 0.01, z),
                    (radius + 0.0075, z + 0.018),
                    (radius, z + 0.02),
                ],
                48,
            )
        )
        brass.append(slab(-0.03, 0.03, -radius - 0.018, -radius, z - 0.014, z + 0.014, 0.003))
    rim = [
        (radius, cover - 0.012),
        (radius + 0.026, cover - 0.01),
        (radius + 0.03, cover - 0.004),
        (radius + 0.03, cover + 0.03),
        (radius + 0.024, cover + 0.036),
        (radius * 0.9, cover + 0.036),
    ]
    rim += [
        (radius * 0.86, cover + 0.05),
        (radius * 0.8, cover + 0.056),
        (radius * 0.35, high - 0.004),
        (radius * 0.2, high - 0.012),
        (radius * 0.12, high - 0.012),
        (radius * 0.1, high),
        (0.0, high),
    ]
    bright.append(lathe(rim, 48))
    for k in range(20):
        angle = 2 * math.pi * k / 20
        bright.append(
            nut_on(
                (radius * 0.96 * math.cos(angle), radius * 0.96 * math.sin(angle), cover + 0.036),
                0.03,
                0.01,
            )
        )
    # The valve chest at +Y, its cover bolted, its rod down; a relief valve and the drains at -Y.
    chest = block_top + (high - block_top) * 0.7
    iron.append(
        slab(-0.32, 0.32, radius - 0.12, deep / 2 - 0.035, block_top, chest - 0.03, 0.02, 2)
    )
    bright.append(slab(-0.34, 0.34, radius - 0.13, deep / 2 - 0.012, chest - 0.032, chest, 0.006))
    for x in (-0.3, -0.18, -0.06, 0.06, 0.18, 0.3):
        bright.append(nut_on((x, deep / 2 - 0.037, chest), 0.024, 0.008))
    bright.append(
        move(
            cylinder(0.025, columns_top - case_top, 14, "Z", 0.0, case_top),
            (0.0, deep / 2 - 0.2, 0.0),
        )
    )
    brass.append(
        move(
            lathe(
                [
                    (0.027, 0.0),
                    (0.06, 0.0),
                    (0.06, 0.02),
                    (0.045, 0.028),
                    (0.045, 0.05),
                    (0.027, 0.05),
                ],
                18,
            ),
            (0.0, deep / 2 - 0.2, columns_top - 0.05),
        )
    )
    for x in (-0.3, 0.3):
        cock = [
            (0.0, 0.0),
            (0.024, 0.0),
            (0.024, 0.02),
            (0.014, 0.026),
            (0.014, 0.05),
            (0.02, 0.054),
            (0.02, 0.07),
            (0.0, 0.074),
        ]
        y = -math.sqrt(radius * radius - x * x)
        brass.append(move(lathe(cock, 14, "-Y"), (x, y, block_top + 0.12)))
        brass.append(
            slab(
                x - 0.006, x + 0.006, y - 0.064, y - 0.05, block_top + 0.12, block_top + 0.19, 0.002
            )
        )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def engine_controls(at):
    owner = part("engine_controls", at)
    iron, brass, white, bright = [], [], [], []
    # The gauge board, its edge moulded, three gauges across it, their pipes down behind the wheel.
    iron.append(
        move(
            prism(rounded(-0.5, 0.5, 0.5, 0.95, 0.03, 3), 0.022, "-Y", 0.005, 1), (0.0, -0.011, 0.0)
        )
    )
    iron.append(
        move(
            prism(rounded(-0.47, 0.53, 0.47, 0.92, 0.02, 3), 0.01, "-Y", 0.003, 1),
            (0.0, -0.025, 0.0),
        )
    )
    for index, x in enumerate((-0.31, 0.0, 0.31)):
        rim, dial, marks = gauge((x, -0.03, 0.735), 0.115, (-0.5, 0.75, 1.3)[index])
        brass.append(rim)
        white.append(dial)
        iron.append(marks)
        line = spline(
            [
                (x, -0.012, 0.6),
                (x, -0.016, 0.47),
                (x * 0.7, -0.016, 0.4),
                (x * 0.62, -0.012, 0.2),
                (x * 0.62, -0.006, 0.0),
            ],
            4,
        )
        brass.append(tube(line, 0.0065, 8))
        brass.append(move(hexagon(0.02, 0.018, "Z", 0.0, 0.002), (x, -0.013, 0.475)))
    for x in (-0.47, 0.47):
        for z in (0.53, 0.92):
            brass.append(rivet((x, -0.03, z), 0.0075))
    # The starting wheel under it on its spindle, its boss bolted to the plate.
    rim, arms, hub = handwheel(0.165, 6, 0.0105)
    face = Matrix.Translation((-0.25, -0.076, 0.25)) @ Matrix.Rotation(math.pi / 2, 4, "X")
    brass.append(move(rim, matrix=face))
    bright += [move(arm, matrix=face) for arm in arms]
    bright.append(move(hub, matrix=face))
    boss = [
        (0.0, 0.0),
        (0.062, 0.0),
        (0.06, 0.008),
        (0.034, 0.014),
        (0.026, 0.03),
        (0.026, 0.046),
        (0.016, 0.05),
        (0.0, 0.05),
    ]
    iron.append(move(lathe(boss, 20, "-Y"), (-0.25, 0.0, 0.25)))
    bright.append(bolted(4, 0.048, (-0.25, -0.008, 0.25), 0.013, "-Y", 0.006, 0.78))
    # The reversing lever in its notched quadrant, its latch rod up to the grip.
    arc_line = [
        (0.3 + 0.2 * math.sin(a), -0.02 + 0.2 * math.cos(a))
        for a in (math.radians(-38 + 95 * k / 12) for k in range(13))
    ]
    arc_in = [
        (0.3 + 0.165 * math.sin(a), -0.02 + 0.165 * math.cos(a))
        for a in (math.radians(57 - 95 * k / 12) for k in range(13))
    ]
    iron.append(move(prism(arc_line + arc_in, 0.014, "-Y", 0.002, 1), (0.0, -0.014, 0.0)))
    for k in range(9):
        angle = math.radians(-30 + 80 * k / 8)
        turn = Matrix.Translation((0.3, -0.014, -0.02)) @ Matrix.Rotation(angle, 4, "Y")
        iron.append(move(slab(-0.006, 0.006, -0.008, 0.007, 0.197, 0.206, 0.0), matrix=turn))
    turn = Matrix.Translation((0.3, -0.04, 0.0)) @ Matrix.Rotation(0.2, 4, "Y")
    lever = [
        (-0.021, 0.0),
        (0.021, 0.0),
        (0.017, 0.2),
        (0.0105, 0.36),
        (-0.0105, 0.36),
        (-0.017, 0.2),
    ]
    bright.append(move(prism(lever, 0.012, "-Y", 0.003, 1), matrix=turn))
    bright.append(
        move(
            turned(
                [
                    (0.0085, 0.355),
                    (0.0125, 0.365),
                    (0.016, 0.4),
                    (0.0135, 0.44),
                    (0.017, 0.455),
                    (0.0, 0.468),
                ],
                12,
                2,
            ),
            matrix=turn,
        )
    )
    bright.append(
        move(
            tube(
                [
                    (0.024, -0.008, 0.17),
                    (0.021, -0.008, 0.36),
                    (0.029, -0.008, 0.385),
                    (0.029, -0.008, 0.45),
                ],
                0.0045,
                6,
            ),
            matrix=turn,
        )
    )
    iron.append(
        move(
            lathe(
                [
                    (0.0, 0.0),
                    (0.035, 0.0),
                    (0.035, 0.03),
                    (0.024, 0.036),
                    (0.024, 0.052),
                    (0.0, 0.054),
                ],
                18,
                "-Y",
            ),
            (0.3, 0.0, 0.035),
        )
    )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def flange(radius, thick, bolts, pipe, axis="Z", across=0.028):
    """A pipe's flange from Z = 0 up, its edge eased, bolts through it."""
    ring = [
        (pipe, 0.0),
        (radius - 0.003, 0.0),
        (radius, 0.003),
        (radius, thick - 0.003),
        (radius - 0.003, thick),
        (pipe, thick),
    ]
    heads = bolted(bolts, (radius + pipe) / 2 + 0.004, (0.0, 0.0, thick), across, "Z", across * 0.5)
    whole = join(lathe(ring, 28), heads)
    if axis == "-Y":
        move(whole, matrix=Matrix.Rotation(math.pi / 2, 4, "X"))
    elif axis == "X":
        move(whole, matrix=Matrix.Rotation(math.pi / 2, 4, "Y"))
    return whole


def aux_machine(at):
    owner = part("aux_machine", at)
    long, deep, high = 1.0, 1.0, 1.5
    iron, bright, brass, white = [], [], [], []
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.07, 0.008))
    iron.append(
        slab(
            -long / 2 + 0.03, long / 2 - 0.03, -deep / 2 + 0.03, deep / 2 - 0.03, 0.07, 0.12, 0.012
        )
    )
    for x in (-0.44, 0.0, 0.44):
        for y in (-0.44, 0.44):
            bright.append(nut_on((x, y, 0.12), 0.032, 0.01))
    # The motor: its yoke along X on cast feet, bolted end shields, a lifting eye, its terminal box.
    yoke = [
        (0.0, -0.48),
        (0.07, -0.48),
        (0.09, -0.472),
        (0.2, -0.455),
        (0.27, -0.43),
        (0.282, -0.42),
        (0.282, -0.4),
        (0.3, -0.395),
        (0.3, -0.13),
        (0.282, -0.125),
        (0.282, -0.105),
        (0.27, -0.095),
        (0.12, -0.075),
        (0.09, -0.065),
        (0.0, -0.065),
    ]
    iron.append(move(lathe(yoke, 40, "X"), (0.0, 0.0, 0.5)))
    for k in range(18):
        angle = 2 * math.pi * k / 18
        turn = Matrix.Translation((0.0, 0.0, 0.5)) @ Matrix.Rotation(angle, 4, "X")
        iron.append(move(slab(-0.375, -0.15, -0.006, 0.006, 0.297, 0.312, 0.002), matrix=turn))
    for x in (-0.39, -0.15):
        foot = [
            (-0.3, 0.12),
            (0.3, 0.12),
            (0.3, 0.155),
            (0.24, 0.17),
            (0.19, 0.3),
            (-0.19, 0.3),
            (-0.24, 0.17),
            (-0.3, 0.155),
        ]
        iron.append(side_prism(foot, 0.055, x, 0.006))
        for y in (-0.27, 0.27):
            bright.append(nut_on((x, y, 0.157), 0.026, 0.008))
    for x, side in ((-0.4405, -1), (-0.0845, 1)):
        for k in range(8):
            angle = 2 * math.pi * k / 8 + 0.39
            head = hexagon(0.024, 0.012, "X", 0.0, 0.002)
            if side < 0:
                move(head, matrix=HALF_TURN)
            bright.append(move(head, (x, 0.235 * math.cos(angle), 0.5 + 0.235 * math.sin(angle))))
    eye = [
        (0.03 * math.cos(2 * math.pi * k / 14), 0.0, 0.03 * math.sin(2 * math.pi * k / 14))
        for k in range(14)
    ]
    iron.append(move(tube(eye, 0.0095, 8, closed=True), (-0.27, 0.0, 0.838)))
    iron.append(slab(-0.33, -0.2, -0.375, -0.27, 0.44, 0.56, 0.01))
    brass.append(slab(-0.325, -0.205, -0.38, -0.374, 0.445, 0.555, 0.002))
    # The coupling, the pump's spindle housing.
    coupling = [
        (0.03, -0.065),
        (0.095, -0.062),
        (0.1, -0.056),
        (0.1, -0.034),
        (0.096, -0.031),
        (0.1, -0.028),
        (0.1, -0.006),
        (0.095, 0.0),
        (0.045, 0.004),
        (0.045, 0.08),
    ]
    bright.append(move(lathe(coupling, 28, "X"), (0.0, 0.0, 0.5)))
    # The pump barrel between its flanges, banded, its air vessel over it, its delivery up to the top.
    barrel = [
        (0.235, 0.12),
        (0.24, 0.125),
        (0.24, 0.16),
        (0.235, 0.165),
        (0.2, 0.17),
        (0.19, 0.185),
        (0.19, 0.56),
        (0.198, 0.565),
        (0.198, 0.6),
        (0.19, 0.605),
        (0.19, 0.99),
        (0.2, 1.005),
        (0.235, 1.01),
        (0.24, 1.015),
        (0.24, 1.04),
    ]
    iron.append(move(lathe(barrel, 36), (0.25, 0.0, 0.0)))
    cap = [
        (0.24, 1.042),
        (0.24, 1.066),
        (0.235, 1.071),
        (0.17, 1.073),
        (0.15, 1.09),
        (0.105, 1.115),
        (0.085, 1.14),
        (0.08, 1.17),
        (0.08, high - 0.04),
    ]
    iron.append(move(lathe(cap, 36), (0.25, 0.0, 0.0)))
    bright.append(move(bolted(12, 0.219, (0.0, 0.0, 1.071), 0.026, "Z", 0.014), (0.25, 0.0, 0.0)))
    bright.append(move(bolted(12, 0.219, (0.0, 0.0, 0.163), 0.026, "Z", 0.014), (0.25, 0.0, 0.0)))
    bright.append(move(flange(0.13, 0.034, 6, 0.08, "Z", 0.022), (0.25, 0.0, high - 0.05)))
    for z in (0.33, 0.81):
        brass.append(
            move(
                lathe(
                    [(0.19, z - 0.014), (0.196, z - 0.012), (0.196, z + 0.012), (0.19, z + 0.014)],
                    36,
                ),
                (0.25, 0.0, 0.0),
            )
        )
    # Its suction out to -Y, a stop valve's wheel on that.
    iron.append(
        move(
            lathe([(0.0, 0.0), (0.085, 0.0), (0.078, 0.03), (0.07, 0.05), (0.07, 0.29)], 24, "-Y"),
            (0.25, -0.17, 0.45),
        )
    )
    bright.append(move(flange(0.12, 0.03, 6, 0.0, "-Y", 0.022), (0.25, -0.455, 0.45)))
    neck = [
        (0.055, 0.0),
        (0.05, 0.05),
        (0.066, 0.054),
        (0.066, 0.07),
        (0.03, 0.075),
        (0.022, 0.12),
        (0.0, 0.12),
    ]
    iron.append(move(lathe(neck, 18), (0.25, -0.33, 0.5)))
    bright.append(move(cylinder(0.009, 0.06, 8), (0.25, -0.33, 0.615)))
    rim, arms, hub = handwheel(0.075, 4, 0.0065)
    lift = Matrix.Translation((0.25, -0.33, 0.68))
    brass.append(move(rim, matrix=lift))
    bright += [move(arm, matrix=lift) for arm in arms] + [move(hub, matrix=lift)]
    # A gauge on its bracket, oil cups, a maker's plate.
    iron.append(slab(0.22, 0.28, -0.215, -0.17, 0.82, 0.88, 0.006))
    rim, dial, marks = gauge((0.25, -0.212, 0.85), 0.065, 0.5)
    brass.append(rim)
    white.append(dial)
    iron.append(marks)
    for x in (-0.44, -0.1):
        cup = [
            (0.008, 0.0),
            (0.008, 0.02),
            (0.018, 0.024),
            (0.018, 0.05),
            (0.013, 0.055),
            (0.0, 0.057),
        ]
        brass.append(move(lathe(cup, 12), (x + 0.008, 0.0, 0.5 + (0.24 if x < -0.3 else 0.2))))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "White", join(*white), 35.0)
    return owner


def cradle(x, thick, half, foot, rise, radius, centre):
    """A saddle across Y: up from its foot, cut to the round of the drum that lies in it."""
    top = [
        (radius * math.sin(a), centre - radius * math.cos(a))
        for a in (math.radians(-62 + 124 * k / 12) for k in range(13))
    ]
    outline = (
        [(-half, 0.0), (half, 0.0), (half, foot), (half * 0.93, rise)]
        + [(y, z) for y, z in reversed(top)]
        + [(-half * 0.93, rise), (-half, foot)]
    )
    return side_prism(outline, thick, x, 0.008)


def condenser(at):
    owner = part("condenser", at)
    deep, high = 1.2, 2.0
    iron, bright, brass = [], [], []
    radius, axis = 0.55, high / 2
    for x in (-1.3, 1.3):
        iron.append(cradle(x, 0.2, deep / 2, 0.08, 0.62, radius - 0.004, axis))
        iron.append(slab(x - 0.16, x + 0.16, -deep / 2, deep / 2, 0.0, 0.05, 0.006))
        for y in (-0.5, 0.5):
            for shift in (-0.13, 0.13):
                bright.append(nut_on((x + shift, y, 0.05), 0.032, 0.01))
    # The shell between its tube plates, butt straps riveted round it; the water boxes' covers domed.
    shell = [
        (radius + 0.045, -1.88),
        (radius + 0.045, -1.84),
        (radius, -1.835),
        (radius, 1.835),
        (radius + 0.045, 1.84),
        (radius + 0.045, 1.88),
    ]
    iron.append(move(lathe(shell, 56, "X"), (0.0, 0.0, axis)))
    for x in (-0.62, 0.62):
        strap = [
            (radius, x - 0.07),
            (radius + 0.011, x - 0.068),
            (radius + 0.011, x + 0.068),
            (radius, x + 0.07),
        ]
        iron.append(move(lathe(strap, 56, "X"), (0.0, 0.0, axis)))
        for shift in (-0.04, 0.04):
            iron += studded(56, radius + 0.011, x + shift, axis, 0.013)
    for side in (-1, 1):
        box_ = [
            (radius + 0.045, 1.8825),
            (radius + 0.045, 1.912),
            (radius + 0.04, 1.916),
            (radius - 0.03, 1.918),
            (radius - 0.05, 1.93),
            (radius * 0.72, 1.968),
            (radius * 0.36, 1.992),
            (0.0, 2.0),
        ]
        cover = lathe(box_, 56, "X")
        heads = bolted(24, radius + 0.012, (1.916, 0.0, 0.0), 0.03, "X", 0.015)
        turn = Matrix.Translation((0.0, 0.0, axis)) @ (
            Matrix.Identity(4) if side > 0 else HALF_TURN
        )
        iron.append(move(cover, matrix=turn))
        bright.append(move(heads, matrix=turn))
    # Its branches up, flanged at the top; a manhole and a drain between them; a sight glass.
    for x in (-0.9, 0.9):
        neck = [
            (0.17, axis + radius - 0.05),
            (0.15, axis + radius + 0.012),
            (0.115, axis + radius + 0.045),
            (0.1, axis + radius + 0.09),
            (0.1, high - 0.05),
        ]
        iron.append(move(lathe(neck, 28), (x, 0.0, 0.0)))
        bright.append(move(flange(0.16, 0.034, 8, 0.1, "Z", 0.024), (x, 0.0, high - 0.046)))
    hatch = [
        (0.17, axis + radius - 0.03),
        (0.17, axis + radius + 0.045),
        (0.2, axis + radius + 0.05),
        (0.2, axis + radius + 0.085),
        (0.194, axis + radius + 0.09),
        (0.0, axis + radius + 0.098),
    ]
    iron.append(move(lathe(hatch, 28), (0.0, 0.0, 0.0)))
    bright.append(bolted(10, 0.183, (0.0, 0.0, axis + radius + 0.09), 0.026, "Z", 0.013))
    for y in (-1, 1):
        brass.append(
            tube([(1.5, y * 0.585, axis - 0.24), (1.5, y * 0.585, axis + 0.24)], 0.011, 10)
        )
        for z in (-0.24, 0.24):
            brass.append(
                slab(
                    1.47,
                    1.53,
                    *sorted((y * 0.48, y * 0.598)),
                    axis + z - 0.016,
                    axis + z + 0.016,
                    0.004,
                )
            )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def studded(count, radius, x, z, size=0.02):
    """Rivets in a ring round a drum along X, their heads out from its axis."""
    made = []
    for k in range(count):
        head = lathe([(size, 0.0), (size * 0.75, size * 0.42), (0.0, size * 0.6)], 5)
        turn = (
            Matrix.Translation((x, 0.0, z))
            @ Matrix.Rotation(2 * math.pi * k / count, 4, "X")
            @ Matrix.Translation((0.0, 0.0, radius))
        )
        made.append(move(head, matrix=turn))
    return made


def boiler_shell(at):
    owner = part("boiler_shell", at)
    long, deep, high = 6.0, 4.8, 4.8
    iron, axis = [], high / 2
    radius, end = deep / 2 - 0.05, long / 2 - FRONT_DEPTH
    # The saddles it lies in, webbed, a plate under them.
    for x in (-1.9, 0.0, 1.9):
        iron.append(cradle(x, 0.09, deep / 2, 0.12, 1.02, radius - 0.01, axis))
        iron.append(slab(x - 0.25, x + 0.25, -deep / 2, deep / 2, 0.0, 0.06, 0.008))
        for y in (-2.1, -1.4, 1.4, 2.1):
            gusset = [(-0.23, 0.06), (0.23, 0.06), (0.045, 0.62), (-0.045, 0.62)]
            iron.append(move(prism(gusset, 0.03, "-Y", 0.004, 1), (x, y, 0.0)))
    iron.append(slab(-end, end, -deep / 2 + 0.3, deep / 2 - 0.3, 0.0, 0.05, 0.006))
    # The shell in three strakes, double-riveted at its seams, a butt strap along each.
    drum = [
        (0.0, -end),
        (radius - 0.09, -end),
        (radius - 0.02, -end + 0.012),
        (radius, -end + 0.05),
        (radius, end - 0.05),
        (radius - 0.02, end - 0.012),
        (radius - 0.09, end),
        (0.0, end),
    ]
    iron.append(move(lathe(drum, 80, "X"), (0.0, 0.0, axis)))
    for x in (-end + 0.12, -end / 3, end / 3, end - 0.12):
        strap = [
            (radius, x - 0.095),
            (radius + 0.016, x - 0.092),
            (radius + 0.016, x + 0.092),
            (radius, x + 0.095),
        ]
        iron.append(move(lathe(strap, 80, "X"), (0.0, 0.0, axis)))
        for shift in (-0.05, 0.05):
            iron += studded(84, radius + 0.016, x + shift, axis, 0.024)
    for x0, x1, turn_ in (
        (-end + 0.22, -end / 3 - 0.1, 0.5),
        (-end / 3 + 0.1, end / 3 - 0.1, -0.55),
        (end / 3 + 0.1, end - 0.22, 0.6),
    ):
        for side in (-1, 1):
            turn = Matrix.Translation((0.0, 0.0, axis)) @ Matrix.Rotation(
                turn_ + side * 0.75, 4, "X"
            )
            iron.append(
                move(slab(x0, x1, -0.09, 0.09, radius - 0.012, radius + 0.014, 0.003), matrix=turn)
            )
            count = round((x1 - x0) / 0.14)
            for k in range(count):
                x = x0 + (k + 0.5) * (x1 - x0) / count
                for y in (-0.05, 0.05):
                    iron.append(
                        move(
                            lathe([(0.022, 0.0), (0.0165, 0.009), (0.0, 0.013)], 5),
                            matrix=turn @ Matrix.Translation((x, y, radius + 0.014)),
                        )
                    )
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def shut_door(x, furnace):
    iron, bright = [], []
    # The door proper over the register: dished, on two straps, a latch and a lifted handle.
    iron.append(
        move(
            prism(rounded(-0.29, 0.04, 0.29, 0.27, 0.07), 0.018, "-Y", 0.006, 1),
            (x, -0.069, furnace),
        )
    )
    for z in (0.09, 0.22):
        strap = [(-0.45, -0.024), (0.2, -0.018), (0.235, 0.0), (0.2, 0.018), (-0.45, 0.024)]
        iron.append(move(prism(strap, 0.012, "-Y", 0.003, 1), (x, -0.084, furnace + z)))
        for a in (-0.22, -0.06, 0.1):
            iron.append(rivet((x + a, -0.09, furnace + z), 0.012))
    bright.append(move(cylinder(0.02, 0.24, 12, "Z", 0.003, 0.035), (x - 0.45, -0.082, furnace)))
    bright.append(
        tube(
            [
                (x + 0.12, -0.078, furnace + 0.155),
                (x + 0.14, -0.1, furnace + 0.155),
                (x + 0.36, -0.102, furnace + 0.15),
                (x + 0.4, -0.106, furnace + 0.15),
            ],
            0.011,
            8,
        )
    )
    iron.append(slab(x + 0.33, x + 0.37, -0.1, -0.05, furnace + 0.1, furnace + 0.142, 0.004))
    return iron, bright


# A firing door's opening from its furnace's middle, (x, z), and how far out its frame stands.
OPENING = [(-0.27, 0.03), (0.27, 0.03)] + [
    (0.27 * math.cos(a), 0.155 + 0.115 * math.sin(a))
    for a in (math.pi * step / 14 for step in range(15))
]
FRAME = 0.112


def fired_door(x, furnace):
    """The firing door up on its stay, the coals seen in the opening it left: no deeper than a front
    stands out, for a body comes that near."""
    draw = random.Random(24)
    iron, bright, fire, coal = [], [], [], []
    place = (x, 0.0, furnace)
    wider = [(a * 1.14, 0.15 + (b - 0.15) * 1.25) for a, b in OPENING]
    iron.append(move(band(OPENING, wider, -FRAME, -0.058, closed=True), place))
    fire.append(
        move(
            faced(
                loft([[Vector((a, -0.074, b)) for a, b in OPENING]], last=False),
                lambda face: (0.0, -1.0, 0.0),
            ),
            place,
        )
    )
    # Clinker banked on the sill, dark against the white heat behind it.
    for _ in range(120):
        across, share = draw.uniform(-0.25, 0.25), draw.random() ** 1.7
        size = draw.uniform(0.012, 0.03)
        lump = bmesh.new()
        for _ in range(9):
            way = Vector((draw.gauss(0, 1), draw.gauss(0, 1), draw.gauss(0, 1))).normalized() * size
            lump.verts.new((way.x, way.y * 0.6, way.z))
        bmesh.ops.convex_hull(lump, input=lump.verts)
        loose = [vert for vert in lump.verts if not vert.link_faces]
        bmesh.ops.delete(lump, geom=loose, context="VERTS")
        bank = 0.10 * (1.0 - 0.7 * abs(across) / 0.27)
        out = -0.078 - 0.022 * (1.0 - share)
        coal.append(move(lump, (x + across, out, furnace + 0.035 + bank * share)))
    # Its leaf turned up on a hinge along its top, the plate that shields it outward, the stay beside.
    hinge = 0.315
    leaf = rounded(-0.27, hinge + 0.012, 0.27, hinge + 0.235, 0.05)
    iron.append(move(prism(leaf, 0.018, "-Y", 0.005, 1), (x, -0.074, furnace)))
    shield = rounded(-0.22, hinge + 0.045, 0.22, hinge + 0.2, 0.03)
    iron.append(move(prism(shield, 0.010, "-Y", 0.003, 1), (x, -0.094, furnace)))
    for a, b in ((-0.18, 0.075), (0.18, 0.075), (-0.18, 0.17), (0.18, 0.17)):
        iron.append(rivet((x + a, -0.104, furnace + hinge + b), 0.011))
    iron.append(move(cylinder(0.013, 0.5, 12, "X", 0.002, -0.25), (x, -0.084, furnace + hinge)))
    for a in (-0.2, 0.2):
        iron.append(
            slab(
                x + a - 0.03,
                x + a + 0.03,
                -0.09,
                -0.055,
                furnace + hinge - 0.022,
                furnace + hinge + 0.022,
                0.004,
            )
        )
    stay = [(0.31, -0.062, 0.12), (0.31, -0.098, 0.13), (0.29, -0.1, 0.47), (0.25, -0.1, 0.5)]
    bright.append(tube([(x + a, y, furnace + b) for a, y, b in stay], 0.009, 8))
    return iron, bright, fire, coal


def boiler_front(at, name="boiler_front", fired=None):
    owner = part(name, at)
    deep, high = 4.8, 4.8
    iron, bright, brass, white, glass, fire, coal = [], [], [], [], [], [], []
    radius, middle = deep / 2 - 0.05, high / 2
    # The end plate flanged into the shell, two rows of rivets round it.
    ring = [
        (radius - 0.17, 0.0),
        (radius - 0.165, 0.014),
        (radius - 0.02, 0.016),
        (radius, 0.008),
        (radius, 0.0),
    ]
    iron.append(move(lathe(ring, 72, "-Y"), (0.0, 0.0, middle)))
    for reach, count in ((radius - 0.055, 76), (radius - 0.125, 72)):
        for k in range(count):
            angle = 2 * math.pi * k / count
            iron.append(
                move(
                    lathe([(0.024, 0.0), (0.018, 0.0105), (0.0, 0.015)], 5, "-Y"),
                    (reach * math.cos(angle), -0.0155, middle + reach * math.sin(angle)),
                )
            )
    # Three furnaces: a flanged ring round each mouth, its door shut, the fire through its air slots,
    # each slot sunk in its register's frame, so the fire is seen down a bore (#231).
    furnace = 1.5
    for x in (-1.25, 0.0, 1.25):
        mouth = [
            (0.4, 0.02),
            (0.455, 0.045),
            (0.47, 0.056),
            (0.49, 0.058),
            (0.505, 0.05),
            (0.512, 0.03),
            (0.575, 0.026),
            (0.582, 0.02),
            (0.582, 0.0),
        ]
        iron.append(move(lathe(mouth, 40, "-Y"), (x, 0.0, furnace)))
        bright.append(bolted(16, 0.545, (x, -0.026, furnace), 0.034, "-Y", 0.017, 0.2))
        iron.append(
            move(
                lathe(
                    [(0.0, 0.06), (0.4, 0.06), (0.42, 0.056), (0.43, 0.048), (0.43, 0.02)], 40, "-Y"
                ),
                (x, 0.0, furnace),
            )
        )
        for k in range(5):
            slot = x - 0.24 + 0.12 * k
            fire.append(
                slab(slot - 0.03, slot + 0.03, -0.072, -0.058, furnace - 0.2, furnace - 0.02, 0.0)
            )
            for side in (-1.0, 1.0):
                iron.append(
                    slab(
                        slot + side * 0.03 - 0.012,
                        slot + side * 0.03 + 0.012,
                        -0.09,
                        -0.06,
                        furnace - 0.21,
                        furnace - 0.01,
                        0.002,
                    )
                )
        iron.append(slab(x - 0.3, x + 0.3, -0.09, -0.06, furnace - 0.02, furnace + 0.012, 0.003))
        iron.append(slab(x - 0.3, x + 0.3, -0.09, -0.06, furnace - 0.232, furnace - 0.2, 0.003))
        if x == fired:
            for finish, made in zip((iron, bright, fire, coal), fired_door(x, furnace)):
                finish.extend(made)
        else:
            for finish, made in zip((iron, bright), shut_door(x, furnace)):
                finish.extend(made)
        # The ashpit under it, its door a grate the embers glow through.
        fire.append(slab(x - 0.3, x + 0.3, -0.02, -0.005, 0.72, 0.88, 0.0))
        for k in range(7):
            bar = x - 0.27 + 0.09 * k
            iron.append(slab(bar - 0.016, bar + 0.016, -0.04, -0.01, 0.72, 0.88, 0.004))
        iron.append(slab(x - 0.36, x + 0.36, -0.05, 0.0, 0.672, 0.72, 0.005))
        iron.append(slab(x - 0.36, x + 0.36, -0.05, 0.0, 0.88, 0.928, 0.005))
        for a in (-0.33, 0.33):
            iron.append(slab(x + a - 0.03, x + a + 0.03, -0.05, 0.0, 0.72, 0.88, 0.005))
        bright.append(
            tube(
                [
                    (x - 0.1, -0.048, 0.9),
                    (x - 0.09, -0.08, 0.9),
                    (x + 0.09, -0.08, 0.9),
                    (x + 0.1, -0.048, 0.9),
                ],
                0.009,
                8,
            )
        )
    # The smoke box doors over the furnaces: plated, framed, on long straps, dogged all round.
    for x in (-0.85, 0.85):
        out = 1 if x > 0 else -1
        iron.append(
            move(
                prism(rounded(-0.75, 2.27, 0.75, 3.4, 0.08), 0.02, "-Y", 0.004, 1), (x, -0.01, 0.0)
            )
        )
        iron.append(
            move(
                prism(rounded(-0.69, 2.32, 0.69, 3.35, 0.07), 0.03, "-Y", 0.008, 1),
                (x, -0.035, 0.0),
            )
        )
        iron.append(
            move(
                prism(rounded(-0.52, 2.47, 0.52, 3.2, 0.05), 0.012, "-Y", 0.005, 1),
                (x, -0.055, 0.0),
            )
        )
        for z in (2.5, 3.17):
            strap = [
                (out * 0.73, -0.035),
                (out * -0.3, -0.026),
                (out * -0.36, 0.0),
                (out * -0.3, 0.026),
                (out * 0.73, 0.035),
            ]
            bright.append(move(prism(strap, 0.012, "-Y", 0.003, 1), (x, -0.067, z)))
            for a in (0.5, 0.22, -0.08):
                bright.append(rivet((x + out * a, -0.073, z), 0.015))
            iron.append(
                move(cylinder(0.026, 0.13, 14, "Z", 0.003, -0.065), (x + out * 0.735, -0.052, z))
            )
        for z in (2.42, 2.83, 3.25):
            dog = [(-0.06, -0.02), (0.05, -0.016), (0.07, 0.0), (0.05, 0.016), (-0.06, 0.02)]
            bright.append(
                move(
                    prism([(-out * a, b) for a, b in dog], 0.014, "-Y", 0.004, 1),
                    (x - out * 0.7, -0.062, z),
                )
            )
            bright.append(move(hexagon(0.034, 0.018, "-Y", 0.0, 0.003), (x - out * 0.7, -0.069, z)))
        bright.append(
            tube(
                [
                    (x - out * 0.58, -0.06, 2.72),
                    (x - out * 0.58, -0.1, 2.735),
                    (x - out * 0.58, -0.1, 2.935),
                    (x - out * 0.58, -0.06, 2.95),
                ],
                0.012,
                8,
            )
        )
    # A water gauge either side over the doors, its cocks and its guard; the pressure gauge between.
    for x in (-1.25, 1.25):
        iron.append(slab(x - 0.075, x + 0.075, -0.018, 0.0, 3.4, 4.2, 0.005))
        for z in (3.5, 4.1):
            body = [
                (0.0, 0.0),
                (0.045, 0.0),
                (0.045, 0.012),
                (0.028, 0.018),
                (0.026, 0.05),
                (0.034, 0.054),
                (0.034, 0.08),
                (0.0, 0.084),
            ]
            brass.append(move(lathe(body, 18, "-Y"), (x, -0.018, z)))
            brass.append(tube([(x, -0.074, z), (x + 0.12, -0.074, z)], 0.0095, 8))
            brass.append(
                move(
                    lathe(
                        [(0.0, -0.012), (0.014, -0.01), (0.017, 0.0), (0.014, 0.01), (0.0, 0.012)],
                        10,
                        "X",
                    ),
                    (x + 0.125, -0.074, z),
                )
            )
        for z, side in ((3.52, 1), (4.08, -1)):
            nut = [(0.03, 0.0), (0.03, 0.02), (0.022, 0.03), (0.022, 0.04)]
            brass.append(move(lathe(nut, 12, "Z" if side > 0 else "-Z"), (x, -0.074, z)))
        glass.append(move(cylinder(0.018, 0.5, 14, "Z", 0.0, 3.55), (x, -0.074, 0.0)))
        for a in (-0.034, 0.034):
            brass.append(move(cylinder(0.0045, 0.56, 6, "Z", 0.0, 3.52), (x + a, -0.098, 0.0)))
    rim, dial, marks = gauge((0.0, -0.032, 4.02), 0.23, 0.45)
    brass.append(rim)
    white.append(dial)
    iron.append(marks)
    iron.append(
        move(
            lathe([(0.0, 0.0), (0.27, 0.0), (0.268, 0.024), (0.25, 0.033), (0.0, 0.033)], 36, "-Y"),
            (0.0, 0.0, 4.02),
        )
    )
    brass.append(
        tube(
            spline(
                [(0.0, -0.02, 3.77), (0.0, -0.03, 3.68), (0.05, -0.03, 3.62), (0.05, -0.02, 3.5)], 4
            ),
            0.011,
            8,
        )
    )
    # Stays' nuts on their washers across its upper part, and between the furnaces.
    spots = [
        (x, z) for x in (-1.6, -0.55, 0.55, 1.6) for z in (3.7, 4.25) if abs(x) > 0.6 or z < 4.0
    ]
    spots += [
        (-0.9, 3.62),
        (0.9, 3.62),
        (-0.85, 4.1),
        (0.85, 4.1),
        (-0.85, 4.42),
        (0.0, 4.5),
        (0.85, 4.42),
        (-0.62, 2.05),
        (0.62, 2.05),
        (0.0, 2.12),
    ]
    for x, z in spots:
        iron.append(
            move(
                lathe([(0.0, 0.0), (0.072, 0.0), (0.069, 0.009), (0.0, 0.009)], 18, "-Y"),
                (x, 0.0, z),
            )
        )
        iron.append(move(hexagon(0.08, 0.036, "-Y", 0.008, 0.005), (x, 0.0, z)))
        iron.append(move(cylinder(0.024, 0.02, 10, "-Y", 0.003, 0.042), (x, 0.0, z)))
    # Mud doors low between the furnaces.
    for x in (-0.62, 0.62):
        iron.append(
            move(
                lathe([(0.0, 0.03), (0.09, 0.026), (0.13, 0.02), (0.135, 0.0)], 28, "-Y"),
                (x, 0.0, 0.86),
            )
        )
        iron.append(slab(x - 0.15, x + 0.15, -0.055, -0.03, 0.84, 0.88, 0.006))
        bright.append(move(hexagon(0.04, 0.024, "-Y", 0.054, 0.003), (x, 0.0, 0.86)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Glass", join(*glass), 45.0)
    mesh(owner, "Fire", join(*fire), 35.0)
    if coal:
        mesh(owner, "Coal", join(*coal), 15.0)
    return owner


def fired_front(at):
    return boiler_front(at, "boiler_front_fired", 0.0)


def boiler_uptake(at):
    owner = part("boiler_uptake", at)
    long, deep, high = 6.0, 4.8, 1.0
    iron, bright = [], []
    foot, throat = high * 0.55, high * 0.42
    # Plated up from the smoke boxes, flared to the casing's trunk, stiffened by angles.
    section = [
        (long / 2 - 0.3, deep / 2 - 0.8, 0.0),
        (long / 2 - 0.3, deep / 2 - 0.8, throat),
        (long / 2 - 0.02, deep / 2 - 0.04, foot),
        (long / 2 - 0.02, deep / 2 - 0.02, high),
    ]
    bm = bmesh.new()
    rows = [
        [bm.verts.new((sx * x, sy * y, z)) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        for x, y, z in section
    ]
    for low, up in zip(rows, rows[1:]):
        for k in range(4):
            bm.faces.new((low[k], low[(k + 1) % 4], up[(k + 1) % 4], up[k]))
    bm.faces.new(rows[-1])
    bm.faces.new(list(reversed(rows[0])))
    iron.append(bm)
    iron += bands(long / 2 - 0.27, deep / 2 - 0.77, 0.0, 0.07, 0.034)
    iron += bands(long / 2, deep / 2, high - 0.07, high, 0.026)
    bright += bands(long / 2, deep / 2, foot, foot + 0.05, 0.026)
    for side in (-1, 1):
        for k in range(9):
            x = -2.6 + k * 0.65
            iron.append(
                slab(
                    x - 0.025,
                    x + 0.025,
                    *sorted((side * (deep / 2 - 0.024), side * deep / 2)),
                    foot + 0.05,
                    high - 0.07,
                    0.003,
                )
            )
            iron.append(
                slab(
                    x - 0.02,
                    x + 0.02,
                    *sorted((side * (deep / 2 - 0.81), side * (deep / 2 - 0.775))),
                    0.07,
                    throat,
                    0.003,
                )
            )
        for k in range(7):
            y = -2.1 + k * 0.7
            iron.append(
                slab(
                    *sorted((side * (long / 2 - 0.024), side * long / 2)),
                    y - 0.025,
                    y + 0.025,
                    foot + 0.05,
                    high - 0.07,
                    0.003,
                )
            )
        for k in range(40):
            x = -2.92 + k * 5.84 / 39
            for z in (high - 0.035,):
                iron.append(
                    rivet((x, side * (deep / 2 - 0.007), z), 0.012, "Y" if side > 0 else "-Y")
                )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def side_pipe(at):
    owner = part("side_pipe", at)
    mesh(owner, "Iron", move(cylinder(0.05, 1.0, 20, "X"), (-0.5, -PIPE_OUT, 0.0)), 35.0)
    return owner


def pipe_flange(at):
    owner = part("pipe_flange", at)
    ring = [
        (0.05, -0.022),
        (0.116, -0.022),
        (0.12, -0.018),
        (0.12, -0.0025),
        (0.1175, -0.001),
        (0.1175, 0.001),
        (0.12, 0.0025),
        (0.12, 0.018),
        (0.116, 0.022),
        (0.05, 0.022),
    ]
    parts = [lathe(ring, 28, "X")]
    for side in (-1, 1):
        heads = []
        for k in range(6):
            angle = 2 * math.pi * k / 6 + 0.3
            heads.append(
                move(
                    hexagon(0.024, 0.0125, "X", 0.0, 0.002),
                    (0.022, 0.09 * math.cos(angle), 0.09 * math.sin(angle)),
                )
            )
        parts.append(join(*heads) if side > 0 else move(join(*heads), matrix=HALF_TURN))
    mesh(owner, "Bright", join(*parts), 40.0)
    return owner


def pipe_bracket(at):
    owner = part("pipe_bracket", at)
    # A palm on the wall, an arm out to a cradle, a strap round the pipe drawn down by two bolts.
    parts = [
        move(
            prism(rounded(-0.05, -0.072, 0.05, 0.05, 0.014, 3), 0.009, "-Y", 0.002, 1),
            (0.0, -0.0045, 0.0),
        )
    ]
    arm = [
        (-0.007, -0.068),
        (-0.007, -0.02),
        (-0.03, -0.036),
        (-PIPE_OUT - 0.045, -0.045),
        (-PIPE_OUT - 0.045, -0.058),
        (-PIPE_OUT, -0.066),
    ]
    parts.append(side_prism(arm, 0.013, 0.0, 0.002))
    parts.append(slab(-0.022, 0.022, -PIPE_OUT - 0.058, -PIPE_OUT + 0.058, -0.0605, -0.05, 0.002))
    strap = []
    for k in range(17):
        angle = math.radians(-32 + 244 * k / 16)
        strap.append((-PIPE_OUT + 0.05 * math.cos(angle), 0.05 * math.sin(angle)))
    outer = [
        (
            -PIPE_OUT + 0.0555 * math.cos(math.radians(212 - 244 * k / 16)),
            0.0555 * math.sin(math.radians(212 - 244 * k / 16)),
        )
        for k in range(17)
    ]
    parts.append(side_prism(strap + outer, 0.03, 0.0, 0.0))
    for side in (-1, 1):
        parts.append(
            move(
                cylinder(0.0045, 0.034, 6, "Z", 0.0, -0.063), (0.0, -PIPE_OUT + side * 0.0525, 0.0)
            )
        )
        parts.append(
            move(
                hexagon(0.0145, 0.0075, "Z", -0.069, 0.0012), (0.0, -PIPE_OUT + side * 0.0525, 0.0)
            )
        )
    for z in (-0.056, 0.034):
        for x in (-0.034, 0.034):
            parts.append(bolt((x, -0.009, z), 0.014, "-Y", 0.0075))
    mesh(owner, "Iron", join(*parts), 40.0)
    return owner


def gauge_board(at):
    owner = part("gauge_board", at)
    iron, brass, white = [], [], []
    iron.append(
        move(
            prism(rounded(-0.38, 1.21, 0.38, 1.69, 0.03, 3), 0.018, "-Y", 0.004, 1),
            (0.0, -0.009, 0.0),
        )
    )
    iron.append(
        move(
            prism(rounded(-0.35, 1.24, 0.35, 1.66, 0.02, 3), 0.008, "-Y", 0.0025, 1),
            (0.0, -0.021, 0.0),
        )
    )
    for index, x in enumerate((-0.18, 0.18)):
        rim, dial, marks = gauge((x, -0.025, 1.485), 0.118, (0.35, -0.9)[index])
        brass.append(rim)
        white.append(dial)
        iron.append(marks)
        # Each on its cock, a plate for its name under it.
        brass.append(
            move(
                lathe([(0.013, 0.0), (0.013, 0.03), (0.009, 0.034), (0.009, 0.075)], 10, "-Z"),
                (x, -0.034, 1.366),
            )
        )
        brass.append(slab(x - 0.028, x + 0.028, -0.044, -0.037, 1.335, 1.342, 0.002))
        brass.append(slab(x - 0.055, x + 0.055, -0.0275, -0.0245, 1.262, 1.286, 0.001))
    for x in (-0.33, 0.33):
        for z in (1.26, 1.64):
            brass.append(rivet((x, -0.025, z), 0.0085))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "White", join(*white), 35.0)
    return owner


def fire_buckets(at):
    owner = part("fire_buckets", at)
    iron, red = [], []
    # A shelf of angle and strap, a hole for each bucket's foot, on two scrolled brackets.
    for y0, y1 in ((-0.197, -0.17), (-0.03, 0.0)):
        iron.append(slab(-0.45, 0.45, y0, y1, 0.962, 0.98, 0.002))
    iron.append(slab(-0.45, 0.45, -0.2, -0.194, 0.955, 1.004, 0.002))
    iron.append(slab(-0.45, 0.45, -0.17, -0.03, 0.966, 0.976, 0.0))
    for x in (-0.4275, 0.4275):
        iron.append(slab(x - 0.0175, x + 0.0175, -0.006, 0.0, 0.79, 1.02, 0.002))
        curl = spline(
            [
                (x, -0.006, 0.805),
                (x, -0.03, 0.815),
                (x, -0.085, 0.87),
                (x, -0.15, 0.945),
                (x, -0.185, 0.957),
            ],
            4,
        )
        iron.append(tube(curl, 0.0075, 8))
    for x in (-0.28, 0.0, 0.28):
        # Rolled at its lip, seamed and beaded, its foot ringed; sand in it.
        pail = [
            (0.0, 0.004),
            (0.073, 0.004),
            (0.074, 0.0),
            (0.077, 0.0),
            (0.078, 0.012),
            (0.0755, 0.016),
            (0.0815, 0.09),
            (0.0835, 0.094),
            (0.0825, 0.099),
            (0.0895, 0.212),
        ]
        pail += [
            (0.0915, 0.219),
            (0.0945, 0.223),
            (0.0945, 0.229),
            (0.0915, 0.2325),
            (0.088, 0.231),
            (0.0865, 0.226),
            (0.084, 0.178),
            (0.05, 0.186),
            (0.0, 0.19),
        ]
        red.append(move(lathe(pail, 28), (x, -0.1, 0.978)))
        for side in (-1, 1):
            red.append(
                slab(
                    *sorted((x + side * 0.086, x + side * 0.0955)),
                    -0.112,
                    -0.088,
                    1.162,
                    1.196,
                    0.002,
                )
            )
        bail = [
            (x + 0.094 * math.cos(a), -0.1 - 0.02 * math.sin(a), 1.186 + 0.1102 * math.sin(a))
            for a in (math.pi * k / 12 for k in range(13))
        ]
        iron.append(tube(bail, 0.0036, 6))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Signal", join(*red), 45.0)
    return owner


def coal_face(at):
    owner = part("coal_face", at)
    rnd = random.Random(7)
    # A bed of small coal, then lumps split along flat faces, no two alike, packed close.
    bed = bmesh.new()
    grid, verts = 14, {}
    for i in range(grid + 1):
        for j in range(grid + 1):
            edge = i in (0, grid) or j in (0, grid)
            sway = 0.0 if edge else 0.022
            proud = 0.008 if edge else 0.008 + 0.014 * rnd.random()
            verts[i, j] = bed.verts.new(
                (
                    -0.5 + i / grid + (rnd.random() - 0.5) * sway,
                    -proud,
                    j / grid + (rnd.random() - 0.5) * sway,
                )
            )
    for i in range(grid):
        for j in range(grid):
            bed.faces.new((verts[i, j], verts[i + 1, j], verts[i + 1, j + 1], verts[i, j + 1]))
    lumps, taken = [], []
    for _ in range(900):
        size = 0.024 + 0.05 * rnd.random() ** 2.2
        x, z = -0.5 + size + rnd.random() * (1 - 2 * size), size + rnd.random() * (1 - 2 * size)
        if any(math.hypot(x - a, z - b) < 0.8 * (size + c) for a, b, c in taken):
            continue
        taken.append((x, z, size))
        lump = bmesh.new()
        for _ in range(11):
            way = Vector((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0, 1))).normalized()
            lump.verts.new(Vector((way.x * size, way.y * min(size * 0.8, 0.028), way.z * size)))
        bmesh.ops.convex_hull(lump, input=lump.verts)
        bmesh.ops.delete(
            lump, geom=[vert for vert in lump.verts if not vert.link_faces], context="VERTS"
        )
        reach = max(-vert.co.y for vert in lump.verts)
        lumps.append(move(lump, (x, -0.05 + reach + 0.012 * rnd.random(), z)))
    for lump in lumps:
        for vert in lump.verts:
            vert.co.x = max(-0.5, min(0.5, vert.co.x))
            vert.co.z = max(0.0, min(1.0, vert.co.z))
    mesh(owner, "Coal", join(bed, *lumps), 15.0)
    return owner


def stoking_tools(at):
    owner = part("stoking_tools", at)
    bright, wood, iron = [], [], []
    # The shovel, its blade down: a dished pan, a socket riveted on its shaft, a D grip.
    rows = []
    for z, half, dish in (
        (0.25, 0.105, 0.002),
        (0.262, 0.125, 0.005),
        (0.32, 0.13, 0.011),
        (0.42, 0.13, 0.014),
        (0.52, 0.126, 0.013),
        (0.56, 0.1, 0.009),
        (0.585, 0.04, 0.006),
    ):
        row = []
        for k in range(9):
            share = -1 + 2 * k / 8
            row.append(Vector((-0.18 + share * half, -0.013 - dish * (1 - abs(share) ** 3), z)))
        rows.append(row)
    pan = bmesh.new()
    for shift in (0.0, 0.0035):
        grid = [[pan.verts.new(point + Vector((0.0, shift, 0.0))) for point in row] for row in rows]
        for low, up in zip(grid, grid[1:]):
            for k in range(8):
                loop_ = (low[k], low[k + 1], up[k + 1], up[k])
                pan.faces.new(loop_ if shift == 0.0 else tuple(reversed(loop_)))
    bright.append(pan)
    bright.append(
        move(
            turned([(0.012, 0.0), (0.017, 0.03), (0.021, 0.12), (0.0205, 0.2)], 12, 2),
            (-0.18, -0.03, 0.5),
        )
    )
    wood.append(
        move(
            turned([(0.0165, 0.68), (0.0185, 0.95), (0.0175, 1.3), (0.0155, 1.56)], 12, 2),
            (-0.18, -0.03, 0.0),
        )
    )
    for side in (-1, 1):
        iron.append(
            tube(
                spline(
                    [
                        (-0.18, -0.03, 1.535),
                        (-0.18 + side * 0.012, -0.03, 1.57),
                        (-0.18 + side * 0.052, -0.03, 1.615),
                        (-0.18 + side * 0.056, -0.03, 1.675),
                    ],
                    3,
                ),
                0.0085,
                8,
            )
        )
    wood.append(
        move(
            turned(
                [(0.012, -0.056), (0.0155, -0.03), (0.0165, 0.0), (0.0155, 0.03), (0.012, 0.056)],
                12,
                2,
                "X",
            ),
            (-0.18, -0.03, 1.67),
        )
    )
    # The rake, its head up: a bar of teeth, a bow handle at its foot.
    iron.append(tube([(0.2, -0.025, 0.24), (0.2, -0.025, 1.945)], 0.0125, 10))
    grip = [
        (0.2 + 0.05 * math.cos(a), -0.025, 0.195 + 0.05 * math.sin(a))
        for a in (2 * math.pi * k / 16 for k in range(16))
    ]
    iron.append(tube(grip, 0.0095, 8, closed=True))
    iron.append(slab(0.035, 0.365, -0.038, -0.012, 1.925, 1.968, 0.005))
    for k in range(6):
        x = 0.055 + k * 0.058
        tooth = [(x - 0.011, -0.04), (x + 0.011, -0.04), (x + 0.005, 0.0), (x - 0.005, 0.0)]
        iron.append(
            move(
                prism([(a, 1.968 + b * -0.75 - 0.03) for a, b in tooth], 0.012, "-Y", 0.0015, 1),
                (0.0, -0.05, 0.0),
            )
        )
    # The hooks they hang on.
    for x, z in ((-0.18, 1.4), (0.2, 1.7)):
        iron.append(slab(x - 0.03, x + 0.03, -0.006, 0.0, z - 0.03, z + 0.03, 0.002))
        for side in (-1, 1):
            iron.append(
                tube(
                    [
                        (x + side * 0.024, -0.004, z),
                        (x + side * 0.024, -0.04, z - 0.004),
                        (x + side * 0.024, -0.05, z + 0.012),
                    ],
                    0.005,
                    6,
                )
            )
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Wood", join(*wood), 45.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def lp_turbine(at):
    owner = part("lp_turbine", at)
    long, deep, high = 5.6, 7.6, 6.6
    iron, bright, brass, white = [], [], [], []
    axis_z, r = 3.55, 2.15
    drum = 1.95
    # The seating under it all, the pedestals' feet on it.
    iron.append(slab(-long / 2, long / 2, -1.7, 1.7, 0.0, 0.35, 0.02))
    # The exhaust trunk: wide at its foot, out to the condensers either side, narrowing up into the casing.
    iron.append(
        side_prism(
            [
                (-deep / 2 + 0.01, 0.34),
                (deep / 2 - 0.01, 0.34),
                (deep / 2 - 0.01, 1.5),
                (r * 0.9, axis_z - 0.6),
                (-r * 0.9, axis_z - 0.6),
                (-deep / 2 + 0.01, 1.5),
            ],
            2 * drum - 0.3,
            0.0,
            0.006,
        )
    )
    for y in (-1.0, 1.0):
        # The flange at each side where a condenser's neck is bolted on.
        iron.append(
            slab(
                -drum + 0.05,
                drum - 0.05,
                min(y * deep / 2, y * (deep / 2 - 0.08)),
                max(y * deep / 2, y * (deep / 2 - 0.08)),
                0.3,
                1.6,
                0.01,
            )
        )
        for x in (-1.5, -0.75, 0.0, 0.75, 1.5):
            for z in (0.45, 1.45):
                bright.append(
                    move(hexagon(0.06, 0.03, "Y" if y > 0 else "-Y"), (x, y * (deep / 2 - 0.08), z))
                )
        # Stiffening ribs down the trunk's sides.
        for x in (-1.2, 0.0, 1.2):
            iron.append(
                side_prism(
                    [
                        (y * (deep / 2 - 0.08), 1.5),
                        (y * r * 0.9, axis_z - 0.6),
                        (y * (r * 0.9 - 0.08), axis_z - 0.6),
                        (y * (deep / 2 - 0.16), 1.5),
                        (y * (deep / 2 - 0.16), 0.35),
                        (y * (deep / 2 - 0.08), 0.35),
                    ],
                    0.06,
                    x,
                    0.004,
                )
            )
    # The casing: a drum along X, ribbed round, its joint at the axis bolted along both sides.
    iron.append(move(cylinder(r, 2 * drum, 80, "X", 0.03), (-drum, 0.0, axis_z)))
    for x in (-drum + 0.05, -drum / 2, 0.0, drum / 2, drum - 0.11):
        iron.append(move(cylinder(r + 0.05, 0.06, 80, "X", 0.01), (x, 0.0, axis_z)))
    for y in (-1.0, 1.0):
        iron.append(
            slab(
                -drum - 0.1,
                drum + 0.1,
                min(y * (r - 0.1), y * (r + 0.16)),
                max(y * (r - 0.1), y * (r + 0.16)),
                axis_z - 0.06,
                axis_z + 0.06,
                0.01,
            )
        )
        for k in range(15):
            x = -drum + 0.1 + (2 * drum - 0.2) * k / 14
            bright.append(move(hexagon(0.06, 0.04, "Z"), (x, y * (r + 0.07), axis_z + 0.06)))
    # The end covers coned in to the glands, the bearings on their pedestals, the shaft out aft (+X).
    for sign in (-1.0, 1.0):
        cone = lathe([(r, 0.0), (r - 0.05, 0.12), (0.75, 0.45), (0.5, 0.5), (0.0, 0.5)], 48, "X")
        move(
            cone,
            matrix=Matrix.Translation((sign * drum, 0.0, axis_z))
            @ (Matrix.Identity(4) if sign > 0 else Matrix.Rotation(math.pi, 4, "Z")),
        )
        iron.append(cone)
        px = sign * 2.55
        iron.append(slab(px - 0.2, px + 0.2, -0.75, 0.75, 0.35, axis_z - 0.45, 0.02))
        iron.append(slab(px - 0.24, px + 0.24, -0.85, 0.85, 0.35, 0.5, 0.01))
        iron.append(move(cylinder(0.5, 0.4, 32, "X", 0.02), (px - 0.2, 0.0, axis_z - 0.05)))
        bright.append(move(cylinder(0.52, 0.06, 32, "X", 0.008), (px - 0.03, 0.0, axis_z - 0.05)))
        for k in range(8):
            a = 2 * math.pi * k / 8
            bx = px + 0.2 if sign > 0 else px - 0.24  # on the bearing's outer face
            bright.append(
                move(
                    hexagon(0.05, 0.04, "X"),
                    (bx, 0.42 * math.cos(a), axis_z - 0.05 + 0.42 * math.sin(a)),
                )
            )
    bright.append(move(cylinder(0.3, long / 2 - 2.55, 32, "X", 0.01), (2.55, 0.0, axis_z - 0.05)))
    bright.append(move(cylinder(0.42, 0.06, 32, "X", 0.008), (long / 2 - 0.08, 0.0, axis_z - 0.05)))
    # The receiver pipes on top, the engines' exhaust coming in, flanged at the box's top.
    for x in (-1.0, 1.0):
        iron.append(
            move(
                cylinder(0.55, high - 0.08 - (axis_z + r - 0.3), 40, "Z", 0.0, axis_z + r - 0.3),
                (x, 0.0, 0.0),
            )
        )
        iron.append(move(cylinder(0.7, 0.12, 40, "Z", 0.01, axis_z + r - 0.1), (x, 0.0, 0.0)))
        iron.append(move(cylinder(0.7, 0.08, 40, "Z", 0.01, high - 0.08), (x, 0.0, 0.0)))
        for k in range(12):
            a = 2 * math.pi * k / 12
            bright.append(
                move(
                    hexagon(0.06, 0.03, "Z"),
                    (x + 0.62 * math.cos(a), 0.62 * math.sin(a), axis_z + r + 0.02),
                )
            )
    # A gauge and a drain valve's wheel on the forward pedestal.
    rim, dial, marks = gauge((-2.55, -0.76, 2.2), 0.15, 0.4)
    brass.append(rim)
    white.append(dial)
    iron.append(marks)
    rim, arms, hub = handwheel(0.17, 5, 0.011)
    face = Matrix.Translation((-2.55, -0.86, 1.2)) @ Matrix.Rotation(math.pi / 2, 4, "X")
    brass.append(move(rim, matrix=face))
    bright += [move(arm, matrix=face) for arm in arms] + [move(hub, matrix=face)]
    iron.append(
        move(
            lathe([(0.0, 0.0), (0.07, 0.0), (0.066, 0.012), (0.034, 0.02), (0.028, 0.1)], 18, "-Y"),
            (-2.55, -0.75, 1.2),
        )
    )
    # Its joints riveted and lagged ends bolted, a lifting eye either end of the crown, a ladder's rungs.
    for x in (-drum + 0.3, -drum / 4, drum / 4, drum - 0.3):
        iron += studded(72, r, x, axis_z, 0.024)
    for sign in (-1.0, 1.0):
        turn = Matrix.Translation((0.0, 0.0, axis_z)) @ (
            Matrix.Identity(4) if sign > 0 else HALF_TURN
        )
        bright.append(
            move(bolted(36, r - 0.1, (drum + 0.115, 0.0, 0.0), 0.05, "X", 0.026), matrix=turn)
        )
    mesh(owner, "Iron", join(*iron), 35.0)
    mesh(owner, "Bright", join(*bright), 35.0)
    mesh(owner, "Brass", join(*brass), 35.0)
    mesh(owner, "White", join(*white), 35.0)
    return owner


def steam_pipe(at):
    owner = part("steam_pipe", at)
    r = STEAM_RADIUS
    # Lagged and sewn into canvas: a hair fuller between its bands than under them.
    line = [
        (r - 0.001, -0.5),
        (r - 0.0005, -0.48),
        (r - 0.0045, -0.462),
        (r, -0.44),
        (r + 0.001, -0.2),
        (r - 0.0035, 0.0),
        (r + 0.001, 0.2),
        (r, 0.44),
        (r - 0.0045, 0.462),
        (r - 0.0005, 0.48),
        (r - 0.001, 0.5),
    ]
    mesh(owner, "White", lathe(line, 28, "X"), 45.0)
    straps = []
    for x in (-0.462, 0.0, 0.462):
        straps.append(
            lathe(
                [
                    (r - 0.006, x - 0.011),
                    (r + 0.003, x - 0.0095),
                    (r + 0.003, x + 0.0095),
                    (r - 0.006, x + 0.011),
                ],
                28,
                "X",
            )
        )
        straps.append(slab(x - 0.0095, x + 0.0095, -0.014, 0.014, r, r + 0.0075, 0.0015))
    mesh(owner, "Iron", join(*straps), 40.0)
    return owner


def steam_flange(at):
    owner = part("steam_flange", at)
    r = STEAM_RADIUS
    iron, bright = [], []
    neck = [
        (r * 0.7, -0.1),
        (r * 0.72, -0.06),
        (r * 0.85, -0.04),
        (r * 1.56, -0.036),
        (r * 1.6, -0.032),
        (r * 1.6, -0.003),
        (r * 1.57, -0.0012),
    ]
    iron.append(lathe(neck + [(a, -b) for a, b in reversed(neck)], 32, "X"))
    for side in (-1, 1):
        nuts = []
        for k in range(8):
            angle = 2 * math.pi * k / 8 + 0.2
            nuts.append(
                nut_on(
                    (0.036, r * 1.27 * math.cos(angle), r * 1.27 * math.sin(angle)),
                    0.024,
                    0.006,
                    "X",
                )
            )
        bright.append(join(*nuts) if side > 0 else move(join(*nuts), matrix=HALF_TURN))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def steam_bend(at):
    owner = part("steam_bend", at)
    r = STEAM_RADIUS
    # Its cast body, a bolted cover on either end of X: where a pipe goes on it is hidden, and where
    # none does it blanks the tee.
    ball = r * 1.25
    line = [
        (ball * math.sin(math.pi * k / 16), -ball * math.cos(math.pi * k / 16))
        for k in range(4, 13)
    ]
    cover = [
        (0.0, -ball * 1.03),
        (r * 0.5, -ball * 1.02),
        (r * 0.56, -ball * 0.99),
        (r * 0.86, -ball * 0.985),
        (r * 0.9, -ball * 0.96),
        (r * 0.9, -ball * 0.82),
        (r * 0.8, -ball * 0.78),
    ]
    body = lathe(cover + line + [(a, -b) for a, b in reversed(cover)], 28, "X")
    heads = []
    for side in (-1, 1):
        ring = [
            move(
                hexagon(0.017, 0.009, "X", ball * 0.985, 0.0015),
                (0.0, r * 0.71 * math.cos(a), r * 0.71 * math.sin(a)),
            )
            for a in (2 * math.pi * k / 6 for k in range(6))
        ]
        heads.append(join(*ring) if side > 0 else move(join(*ring), matrix=HALF_TURN))
    mesh(owner, "Iron", join(body, *heads), 40.0)
    return owner


def steam_valve(at):
    owner = part("steam_valve", at)
    r = STEAM_RADIUS
    iron, bright, brass = [], [], []
    # The globe body drawn in to its necks, a rib round its waist, its ends flanged.
    half = [
        (0.0, r * 1.6),
        (0.012, r * 1.62),
        (0.018, r * 1.56),
        (0.07, r * 1.42),
        (0.115, r * 1.05),
        (0.15, r * 0.86),
        (0.2, r * 0.8),
        (0.252, r * 0.82),
        (0.26, r * 0.95),
        (0.262, r * 1.56),
        (0.266, r * 1.6),
        (0.296, r * 1.6),
        (0.3, r * 1.56),
        (0.3, r * 0.7),
    ]
    iron.append(
        lathe([(b, -a) for a, b in reversed(half[1:])] + [(b, a) for a, b in half], 32, "X")
    )
    for side in (-1, 1):
        ring = [
            move(
                hexagon(0.024, 0.012, "X", 0.0, 0.002),
                (-0.262 - 0.012, r * 1.26 * math.cos(a), r * 1.26 * math.sin(a)),
            )
            for a in (2 * math.pi * k / 8 + 0.39 for k in range(8))
        ]
        bright.append(join(*ring) if side > 0 else move(join(*ring), matrix=HALF_TURN))
    # The bonnet on studs, its gland, the yoke's two arms, the spindle up to the handwheel.
    base, top = r * 1.3, r * 1.3 + 0.22
    bonnet = [
        (r * 0.95, base - 0.03),
        (r * 0.95, base + 0.135),
        (r * 1.22, base + 0.14),
        (r * 1.25, base + 0.145),
        (r * 1.25, base + 0.172),
        (r * 1.25, base + 0.176),
        (r * 1.25, base + 0.2),
        (r * 1.21, base + 0.204),
        (r * 0.7, base + 0.206),
        (r * 0.42, base + 0.216),
        (r * 0.34, base + 0.235),
    ]
    iron.append(lathe(bonnet, 28))
    bright.append(bolted(8, r * 1.07, (0.0, 0.0, base + 0.204), 0.022, "Z", 0.011))
    brass.append(
        lathe(
            [
                (0.015, top + 0.012),
                (0.034, top + 0.012),
                (0.034, top + 0.03),
                (0.024, top + 0.036),
                (0.022, top + 0.052),
                (0.015, top + 0.054),
            ],
            16,
        )
    )
    for y in (-1.0, 1.0):
        arm = spline(
            [
                (0.0, y * r * 0.62, top - 0.012),
                (0.0, y * r * 0.74, top + 0.04),
                (0.0, y * r * 0.62, top + 0.105),
                (0.0, y * r * 0.22, top + 0.145),
            ],
            4,
        )
        iron.append(tube(arm, 0.0125, 8))
    iron.append(
        lathe(
            [
                (0.0145, top + 0.128),
                (0.026, top + 0.13),
                (0.028, top + 0.136),
                (0.028, top + 0.154),
                (0.024, top + 0.16),
                (0.0145, top + 0.16),
            ],
            16,
        )
    )
    bright.append(cylinder(0.014, 0.17, 12, "Z", 0.002, top))
    rim, arms, hub = handwheel(0.14, 5, 0.0095)
    lift = Matrix.Translation((0.0, 0.0, top + 0.172))
    iron += [move(bit, matrix=lift) for bit in (rim, *arms)]
    bright.append(move(hub, matrix=lift))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def steam_clip(at):
    owner = part("steam_clip", at)
    r = STEAM_RADIUS
    strap = lathe(
        [
            (r + 0.002, -0.025),
            (r + 0.011, -0.024),
            (r + 0.012, -0.0225),
            (r + 0.012, 0.0225),
            (r + 0.011, 0.024),
            (r + 0.002, 0.025),
        ],
        28,
        "X",
    )
    lugs = [
        slab(-0.024, 0.024, *sorted((side * 0.004, side * 0.013)), r + 0.008, r + 0.05, 0.003)
        for side in (-1, 1)
    ]
    pin = move(cylinder(0.0065, 0.044, 8, "Y", 0.001, -0.022), (0.0, 0.0, r + 0.034))
    heads = [
        move(hexagon(0.017, 0.007, "Y" if side > 0 else "-Y", 0.013, 0.001), (0.0, 0.0, r + 0.034))
        for side in (-1, 1)
    ]
    mesh(owner, "Iron", join(strap, pin, *lugs, *heads), 40.0)
    return owner


def hanger_rod(at):
    owner = part("hanger_rod", at)
    mesh(owner, "Iron", cylinder(0.012, 1.0, 10, "Z"), 35.0)
    return owner


def floor_grating(at):
    owner = part("floor_grating", at)
    top, low = GRATING_PROUD, -0.02
    bars = []
    # The binding bar round its edge, the bearing bars on edge along X between, cross rods over them.
    bars.append(slab(-0.5, 0.5, -0.5, -0.49, low, top, 0.0))
    bars.append(slab(-0.5, 0.5, 0.49, 0.5, low, top, 0.0))
    bars.append(slab(-0.5, -0.49, -0.49, 0.49, low, top, 0.0))
    bars.append(slab(0.49, 0.5, -0.49, 0.49, low, top, 0.0))
    count = round(1.0 / GRATING_PITCH)
    for k in range(1, count):
        y = -0.5 + k * GRATING_PITCH
        bars.append(slab(-0.49, 0.49, y - 0.0025, y + 0.0025, low, top, 0.0))
    for k in range(1, 10):
        x = -0.5 + k * 0.1
        bars.append(slab(x - 0.004, x + 0.004, -0.49, 0.49, top - 0.008, top - 0.001, 0.0))
    whole = join(*bars)
    # Nothing under the deck's top is ever seen: drop the faces that look down.
    bmesh.ops.delete(
        whole,
        geom=[face for face in whole.faces if face.calc_center_median().z < low + 1e-4],
        context="FACES",
    )
    mesh(owner, "Iron", whole, 35.0)
    return owner


clear()
stage()
places = (
    (engine_bay, (0.0, 0.0, 0.0)),
    (engine_controls, (-1.0, 0.0, 0.9)),
    (aux_machine, (7.0, 0.0, 0.0)),
    (condenser, (10.5, 0.0, 0.0)),
    (boiler_shell, (0.0, 8.0, 0.0)),
    (boiler_front, (0.0, 14.0, 0.0)),
    (fired_front, (6.0, 14.0, 0.0)),
    (boiler_uptake, (0.0, 8.0, 4.8)),
    (side_pipe, (2.0, -4.0, 2.0)),
    (pipe_flange, (4.0, -4.0, 2.0)),
    (pipe_bracket, (6.0, -4.0, 2.0)),
    (gauge_board, (8.0, -4.0, 0.0)),
    (fire_buckets, (10.0, -4.0, 0.0)),
    (coal_face, (12.0, -4.0, 0.0)),
    (stoking_tools, (14.0, -4.0, 0.0)),
    (lp_turbine, (0.0, 22.0, 0.0)),
    (steam_pipe, (10.0, 8.0, 3.0)),
    (steam_flange, (10.5, 8.0, 3.0)),
    (steam_valve, (12.0, 8.0, 3.0)),
    (steam_bend, (9.5, 8.0, 3.0)),
    (steam_clip, (10.2, 8.0, 3.0)),
    (hanger_rod, (10.2, 8.0, 3.0 + STEAM_RADIUS + 0.05)),
    (floor_grating, (10.0, 12.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("machinery")
