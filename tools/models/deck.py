"""What stands on her open decks, built in Blender: exec this file in the live Blender (it reads kit.py
beside it), or run it headless, and it writes art/models/deck/deck.blend, which
tools/export_assets.py exports as assets/models/deck.glb. Carried over from the Unity repo and made
again here (ADR 0328).

    blender -b --factory-startup -P tools/models/deck.py

Each part dresses one box of her data that stands on an open deck (`deck_furniture` says which box is
what): the game sets it down on the box's foot, scaled along each axis to the box, so its sides stand
where the box's do and its top is the box's (`deck_fittings`). A part is made to the size most of her
boxes of its kind have, given beside it here (L along X, D along Y, H up Z), its pivot on the deck
under the middle of its footprint; a part with a front faces -Y. A long piece is so many of its bays,
so nothing is stretched past its look; a bench's back and arms stand over its seat, under a step.

  skylight_bay  a bay of a skylight: its teak coaming along both sides, moulded, and over it two lids
                hinged on a brass ridge along X, each a teak frame round its glass, a brass glazing bar
                across each pane and brass guard rods on stanchions along it over the glass (1.0 by
                1.0, 0.6); a skylight is so many bays
  skylight_end  the coaming's end, its gable panelled, closing a skylight's bays (0.06 by 1.0, 0.6)
  locker_bay    a bay of a seat locker: a teak box, a fielded panel in its front (-Y), its slatted lid
                hinged in brass along its back (0.9 by 0.5, 0.45); a locker is so many bays
  deck_bench    a teak garden seat on scrolled cast-iron ends, its back to +Y and its arms over its
                seat, under a step (1.8 by 0.55, 0.45; its back BENCH_RISE over its seat)
  hatch_cover   a hatch's steel coaming under its tarpaulin, the tarpaulin sagging between the hatch
                boards and folded down the coaming to the batten bar that holds it (2.0 by 2.0, 0.6)
  hatch_cleat   a cleat on the coaming's face and its wedge driven in over the batten: its pivot on the
                face at the batten's foot, standing out toward -Y CLEAT_OUT
  towing_post   a tug's towing hook: a round post on its bolted foot under a cast head, the hook riding
                on its pin between two cheeks, its shank out aft (-X) bent down and up to its point
                under a keeper, the spring it pulls against forward of the pin, coiled between two
                plates on its rod, all under its box's top (0.6 by 0.6, 1.0)
  skylight_casing a bay of the steel casing a raised skylight stands on, where her data's box is taller
                than a skylight: white plating with a riveted butt strap at its end and a capping round
                its top, on an angle bar along the deck (1.0 by 1.0, CASING); the skylight's bays and
                ends stand on it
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
    clear,
    cylinder,
    fielded,
    join,
    lathe,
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
    triangles,
    tube,
)

BENCH_RISE = 0.3
ARM_RISE = 0.18
BATTEN_DOWN = 0.14
CLEAT_OUT = 0.05
CASING = 0.5


def along(outline, length=1.0):
    """A moulding's (y, z) section drawn out along X, sharp at its ends where the next bay meets it."""
    return side_prism(outline, length, 0.0, 0.0)


def skylight_bay(at):
    owner = part("skylight_bay", at)
    long, deep, high = 1.0, 1.0, 0.6
    wood, brass, dark = [], [], []
    lid, frame = 0.05, 0.06
    eave = high - 0.05
    sill = eave - lid
    for side in (-1, 1):
        # The coaming: a plinth, a sunk panel between stiles, a moulded capping the lid shuts on.
        out = side * deep / 2
        wood.append(
            along(
                [
                    (out, 0.0),
                    (out, 0.05),
                    (out - side * 0.006, 0.058),
                    (out - side * 0.012, 0.062),
                    (out - side * 0.05, 0.062),
                    (out - side * 0.05, 0.0),
                ]
            )
        )
        wood.append(
            along(
                [
                    (out - side * 0.012, 0.062),
                    (out - side * 0.012, sill - 0.045),
                    (out - side * 0.05, sill - 0.045),
                    (out - side * 0.05, 0.062),
                ]
            )
        )
        wood.append(
            along(
                [
                    (out - side * 0.05, sill - 0.045),
                    (out - side * 0.012, sill - 0.045),
                    (out - side * 0.007, sill - 0.036),
                    (out, sill - 0.03),
                    (out, sill - 0.008),
                    (out - side * 0.004, sill - 0.002),
                    (out - side * 0.012, sill),
                    (out - side * 0.06, sill),
                ]
            )
        )
        for x0, x1 in ((-0.44, -0.03), (0.03, 0.44)):
            wood.append(fielded(x0, x1, 0.09, sill - 0.07, out - side * 0.0125, side, 0.95))
        # The lid leaning from the ridge to the coaming: a frame, its glass sunk, its bar in brass.
        y_in, y_out, ridge = side * 0.018, out, high - 0.014

        def on(share, down=0.0, y_in=y_in, y_out=y_out, ridge=ridge):
            return y_in + (y_out - y_in) * share, ridge + (eave - ridge) * share - down

        edge = frame / (deep / 2)
        for x0, x1 in ((-long / 2, -long / 2 + frame), (long / 2 - frame, long / 2)):
            bar = [on(edge, lid), on(1.0 - edge, lid), on(1.0 - edge), on(edge)]
            wood.append(side_prism(bar, x1 - x0, (x0 + x1) / 2, 0.003))
        for low, high_ in ((0.0, edge), (1.0 - edge, 1.0)):
            wood.append(
                along(
                    [
                        on(low, lid),
                        on(high_, lid),
                        on(high_, 0.003),
                        on(high_ - 0.008),
                        on(low + 0.008),
                        on(low, 0.003),
                    ]
                )
            )
        dark.append(
            side_prism(
                [on(edge, 0.03), on(1.0 - edge, 0.03), on(1.0 - edge, 0.013), on(edge, 0.013)],
                long - 2 * frame,
                0.0,
                0.0,
            )
        )
        for x in (-0.147, 0.147):
            brass.append(
                side_prism(
                    [
                        on(edge, 0.014),
                        on(1.0 - edge, 0.014),
                        on(1.0 - edge, 0.003),
                        on(edge, 0.003),
                    ],
                    0.016,
                    x,
                    0.002,
                )
            )
        # The guard rods on their stanchions, over the glass and still under the ridge's height.
        for share in (0.32, 0.52, 0.72):
            y, z = on(share)
            brass.append(move(cylinder(0.0065, long, 8, "X"), (-long / 2, y, z + 0.0035)))
        for x in (-0.47, 0.47):
            for share in (0.32, 0.52, 0.72):
                y, z = on(share)
                brass.append(
                    move(
                        lathe(
                            [(0.013, -0.004), (0.013, 0.0005), (0.0095, 0.0065), (0.0, 0.0105)], 8
                        ),
                        (x, y, z),
                    )
                )
        # A hinge at each lid's head.
        for x in (-0.3, 0.3):
            brass.append(
                side_prism(
                    [
                        on(0.02, -0.0035),
                        on(0.02, 0.004),
                        on(edge * 1.02, 0.004),
                        on(edge * 1.02, -0.0035),
                    ],
                    0.07,
                    x,
                    0.0015,
                )
            )
    brass.append(
        along(
            [
                (-0.026, high - 0.024),
                (-0.017, high - 0.007),
                (-0.007, high),
                (0.007, high),
                (0.017, high - 0.007),
                (0.026, high - 0.024),
                (0.026, high - 0.04),
                (-0.026, high - 0.04),
            ]
        )
    )
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Dark", join(*dark), 30.0)
    return owner


def skylight_end(at):
    owner = part("skylight_end", at)
    thick, deep, high = 0.06, 1.0, 0.6
    eave = high - 0.05
    outline = [
        (-deep / 2, 0.0),
        (deep / 2, 0.0),
        (deep / 2, eave),
        (0.02, high),
        (-0.02, high),
        (-deep / 2, eave),
    ]
    wood = [side_prism(outline, thick - 0.024, 0.0, 0.0)]
    for side in (-1, 1):
        # A frame planted round its gable on either face, two panels fielded in it.
        x = side * (thick / 2 - 0.006)
        bars = (
            [(-deep / 2, 0.0), (deep / 2, 0.0), (deep / 2, 0.07), (-deep / 2, 0.07)],
            [
                (-deep / 2, 0.07),
                (-deep / 2 + 0.07, 0.07),
                (-deep / 2 + 0.07, eave - 0.062),
                (-deep / 2, eave - 0.07),
                (-deep / 2, 0.07),
            ][:4],
            [
                (deep / 2 - 0.07, 0.07),
                (deep / 2, 0.07),
                (deep / 2, eave - 0.07),
                (deep / 2 - 0.07, eave - 0.062),
            ],
            [(-0.035, 0.07), (0.035, 0.07), (0.035, high - 0.075), (-0.035, high - 0.075)],
            [
                (-deep / 2, eave - 0.07),
                (0.0, high - 0.071),
                (deep / 2, eave - 0.07),
                (deep / 2, eave),
                (0.02, high),
                (-0.02, high),
                (-deep / 2, eave),
            ],
        )
        for bar in bars:
            wood.append(side_prism(bar, 0.012, x, 0.002))
        turn = Matrix.Rotation(math.pi / 2 * side, 4, "Z")
        for y0, y1 in ((-0.42, -0.045), (0.045, 0.42)):
            panel = fielded(y0, y1, 0.08, eave - 0.085, -thick / 2 + 0.0125, -1, 1.0)
            wood.append(move(panel, matrix=turn))
    mesh(owner, "Wood", join(*wood), 40.0)
    return owner


def locker_bay(at):
    owner = part("locker_bay", at)
    long, deep, high = 0.9, 0.5, 0.45
    lid = 0.032
    wood, brass = [], []
    front = -deep / 2 + 0.022
    wood.append(
        slab(-long / 2 + 0.002, long / 2 - 0.002, front + 0.012, deep / 2, 0.0, high - lid, 0.0)
    )
    # Its front framed round a fielded panel, on a plinth.
    for x0, x1, z0, z1 in (
        (-long / 2, long / 2, 0.0, 0.065),
        (-long / 2, long / 2, high - lid - 0.055, high - lid),
        (-long / 2, -long / 2 + 0.065, 0.066, high - lid - 0.056),
        (long / 2 - 0.065, long / 2, 0.066, high - lid - 0.056),
    ):
        wood.append(slab(x0, x1, front, front + 0.013, z0, z1, 0.0025))
    wood.append(
        fielded(
            -long / 2 + 0.065,
            long / 2 - 0.065,
            0.066,
            high - lid - 0.056,
            front + 0.0115,
            -1,
            1.25,
            0.05,
        )
    )
    wood.append(slab(-long / 2, long / 2, front - 0.012, front + 0.001, 0.0, 0.045, 0.004))
    # The lid's slats across it, a rounded nosing over the front, a ring let into it.
    slats = 5
    for k in range(slats):
        y0 = -deep / 2 + deep * k / slats + (0.003 if k else 0.0)
        y1 = -deep / 2 + deep * (k + 1) / slats - (0.003 if k < slats - 1 else 0.0)
        wood.append(
            slab(-long / 2, long / 2, y0, y1, high - lid, high - 0.001, 0.009 if k == 0 else 0.004)
        )
    wood.append(
        slab(
            -long / 2 + 0.003,
            long / 2 - 0.003,
            -deep / 2 + 0.03,
            deep / 2 - 0.002,
            high - lid - 0.004,
            high - 0.012,
            0.0,
        )
    )
    for x in (-0.3, 0.3):
        brass.append(
            slab(
                x - 0.022, x + 0.022, deep / 2 - 0.14, deep / 2 - 0.008, high - 0.004, high, 0.0012
            )
        )
        brass.append(
            move(
                cylinder(0.0055, 0.07, 10, "X", 0.001, -0.035),
                (x, deep / 2 - 0.0055, high - 0.0055),
            )
        )
        for y in (0.022, 0.06, 0.098):
            brass.append(
                move(
                    lathe([(0.0042, 0.0), (0.003, 0.0005), (0.0, 0.0006)], 8),
                    (x, deep / 2 - 0.03 - y, high - 0.0006),
                )
            )
    brass.append(
        move(
            prism(
                [(-0.035, -0.022), (0.035, -0.022), (0.035, 0.022), (-0.035, 0.022)],
                0.003,
                "Z",
                0.001,
                1,
            ),
            (0.0, -deep / 2 + 0.05, high - 0.0015),
        )
    )
    ring = [
        (
            0.017 * math.cos(2 * math.pi * k / 16),
            -deep / 2 + 0.05 + 0.0145 * math.sin(2 * math.pi * k / 16),
            high - 0.0022,
        )
        for k in range(16)
    ]
    brass.append(tube(ring, 0.0022, 6, closed=True))
    # A hasp on its front.
    brass.append(
        slab(-0.018, 0.018, front - 0.006, front, high - lid - 0.066, high - lid - 0.004, 0.0015)
    )
    brass.append(
        move(cylinder(0.007, 0.011, 12, "-Y", 0.0015), (0.0, front - 0.005, high - lid - 0.05))
    )
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def deck_bench(at):
    owner = part("deck_bench", at)
    long, deep, high = 1.8, 0.55, 0.45
    wood, iron = [], []

    def cast(line, wide, x):
        """A cast bar along a line of (y, z) points: flat-sided, a bead's width across it."""
        return tube(spline([(x, y, z) for y, z in line], 4), wide, 8)

    for x in (-long / 2 + 0.04, long / 2 - 0.04):
        front, back = -deep / 2, deep / 2
        # The ends: cabriole legs, the back's standard, the arm, a vine of scrolls between them.
        iron.append(
            cast(
                [
                    (front + 0.035, 0.012),
                    (front + 0.05, 0.06),
                    (front + 0.085, 0.2),
                    (front + 0.05, 0.34),
                    (front + 0.055, high - 0.045),
                ],
                0.0165,
                x,
            )
        )
        iron.append(
            cast(
                [
                    (back - 0.04, 0.012),
                    (back - 0.055, 0.07),
                    (back - 0.12, 0.22),
                    (back - 0.13, high - 0.045),
                ],
                0.0165,
                x,
            )
        )
        iron.append(
            cast(
                [(front + 0.055, high - 0.047), (0.0, high - 0.052), (back - 0.13, high - 0.045)],
                0.0145,
                x,
            )
        )
        iron.append(
            cast(
                [
                    (back - 0.13, high - 0.045),
                    (back - 0.095, high + 0.09),
                    (back - 0.045, high + BENCH_RISE - 0.03),
                    (back - 0.036, high + BENCH_RISE - 0.004),
                ],
                0.0145,
                x,
            )
        )
        iron.append(
            cast(
                [
                    (front + 0.055, high - 0.045),
                    (front + 0.03, high + 0.05),
                    (front + 0.045, high + ARM_RISE - 0.04),
                ],
                0.0135,
                x,
            )
        )
        iron.append(
            cast(
                [
                    (front + 0.09, 0.2),
                    (-0.09, 0.15),
                    (0.0, 0.18),
                    (0.06, 0.15),
                    (back - 0.12, 0.21),
                ],
                0.0105,
                x,
            )
        )
        for y, z, size, way in (
            (-0.1, 0.285, 0.062, 1),
            (0.045, 0.285, 0.062, -1),
            (0.02, high + 0.075, 0.05, 1),
        ):
            curl = []
            for k in range(22):
                share = k / 21
                angle = way * (share * 4.1 * math.pi) + math.pi / 2
                reach = size * (1.0 - 0.78 * share)
                curl.append((x, y + reach * math.cos(angle), z + reach * math.sin(angle)))
            iron.append(tube(curl, 0.0078, 6))
        for y in (front + 0.035, back - 0.04):
            iron.append(slab(x - 0.027, x + 0.027, y - 0.036, y + 0.03, 0.0, 0.013, 0.004))
            iron.append(
                move(
                    lathe([(0.0, 0.0), (0.008, 0.0), (0.0065, 0.004), (0.0, 0.005)], 8),
                    (x + 0.015, y - 0.022, 0.013),
                )
            )
        arm = [
            (front + 0.02, high + ARM_RISE - 0.029),
            (back - 0.085, high + ARM_RISE - 0.024),
            (back - 0.085, high + ARM_RISE - 0.003),
            (front + 0.05, high + ARM_RISE),
            (front + 0.022, high + ARM_RISE - 0.006),
            (front + 0.013, high + ARM_RISE - 0.018),
        ]
        wood.append(side_prism(arm, 0.066, x, 0.005))
    # The seat's slats dished along it, the back's slats leaning, its top rail bowed.
    for k in range(6):
        y0 = -deep / 2 + 0.018 + k * 0.0735
        dish = -0.006 * math.sin(math.pi * (k + 0.5) / 6)
        wood.append(
            slab(
                -long / 2 + 0.005,
                long / 2 - 0.005,
                y0,
                y0 + 0.0635,
                high - 0.034 + dish,
                high + dish,
                0.006,
            )
        )
        for x in (-long / 2 + 0.04, long / 2 - 0.04):
            iron.append(
                move(
                    lathe([(0.0062, 0.0), (0.0045, 0.0013), (0.0, 0.0017)], 8),
                    (x, y0 + 0.032, high + dish),
                )
            )
    for k in range(4):
        share = 0.2 + k * 0.232
        y, z = deep / 2 - 0.127 + 0.094 * share, high + BENCH_RISE * share - 0.012
        board = slab(-long / 2 + 0.005, long / 2 - 0.005, -0.012, 0.012, -0.0285, 0.0285, 0.005)
        wood.append(
            move(board, matrix=Matrix.Translation((0.0, y, z)) @ Matrix.Rotation(-0.29, 4, "X"))
        )
    iron.append(
        slab(-0.02, 0.02, -deep / 2 + 0.03, deep / 2 - 0.12, high - 0.047, high - 0.038, 0.002)
    )
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Iron", join(*iron), 50.0)
    return owner


def hatch_cover(at):
    owner = part("hatch_cover", at)
    long, deep, high = 2.0, 2.0, 0.6
    iron, canvas = [], []
    bar, skirt = 0.012, 0.006
    cx, cy = long / 2 - skirt - bar, deep / 2 - skirt - bar
    # The coaming: plate round the hatch, an angle at its foot, a half round along it, stays.
    iron.append(slab(-cx, cx, -cy, cy, 0.0, high - 0.05, 0.0))
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.018, 0.004))
    for turn in range(4):
        way = Matrix.Rotation(turn * math.pi / 2, 4, "Z")
        rail = move(
            prism(
                [(-0.018, 0.0), (-0.0127, 0.0115), (0.0, 0.0165), (0.0127, 0.0115), (0.018, 0.0)],
                2 * cx,
                "X",
            ),
            matrix=Matrix.Translation((0.0, -cy, 0.3)) @ Matrix.Rotation(math.pi, 4, "Z"),
        )
        iron.append(move(rail, matrix=way))
        for k in range(5):
            x = -0.8 + 0.4 * k
            stay = side_prism(
                [(-cy, 0.018), (-deep / 2 + 0.002, 0.018), (-deep / 2 + 0.002, 0.045), (-cy, 0.28)],
                0.012,
                x,
                0.002,
            )
            iron.append(move(stay, matrix=way))
        for k in range(12):
            iron.append(move(rivet((-0.93 + k * 1.86 / 11, -cy, 0.085), 0.0095), matrix=way))
    # The tarpaulin over the boards: drawn tight along each, sagging between, its hem down to the
    # battens in folds, one cloth from crown to skirt.
    grid = 40
    bm = bmesh.new()

    def crown(u, v):
        board = abs(math.sin(math.pi * (u + 1.0) * 3.0))
        sag = 0.0075 * (board**1.5)
        fall = 0.024 * (u * u * 0.35 + v * v * 0.65)
        pull = 0.0025 * math.sin(9.0 * v + 3.0 * u) * math.sin(5.0 * u)
        edge = max(abs(u), abs(v))
        turned = 0.012 * max(0.0, (edge - 0.95) / 0.05) ** 2
        return high - 0.0095 + 0.007 - sag * 0.9 - fall * 0.8 + pull * 0.6 - turned

    rows = []
    for i in range(grid + 1):
        row = []
        for j in range(grid + 1):
            u, v = -1.0 + 2.0 * i / grid, -1.0 + 2.0 * j / grid
            row.append(
                bm.verts.new(
                    (
                        u * (cx + skirt * 0.7),
                        v * (cy + skirt * 0.7),
                        min(crown(u, v), high - 0.0005),
                    )
                )
            )
        rows.append(row)
    for i in range(grid):
        for j in range(grid):
            bm.faces.new((rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1]))
    rim = [rows[i][0] for i in range(grid)] + [rows[grid][j] for j in range(grid)]
    rim += [rows[grid - i][grid] for i in range(grid)] + [rows[0][grid - j] for j in range(grid)]
    before = rim
    foot = high - BATTEN_DOWN - 0.055
    for share in (0.12, 0.35, 0.68, 1.0):
        ring = []
        for index, vert in enumerate(rim):
            x, y, z = vert.co
            wave = 0.0022 * math.sin(index * 0.9) * share + 0.0012 * math.sin(
                index * 2.3 + share * 3.0
            )
            out = skirt * 0.86 + wave * 0.9
            if abs(abs(x) - (cx + skirt * 0.7)) < 1e-4:
                x = math.copysign(cx + out, x)
            if abs(abs(y) - (cy + skirt * 0.7)) < 1e-4:
                y = math.copysign(cy + out, y)
            hem = foot + 0.006 * math.sin(index * 0.7)
            ring.append(bm.verts.new((x, y, z + (hem - z) * share)))
        for k in range(len(ring)):
            after = (k + 1) % len(ring)
            bm.faces.new((before[after], before[k], ring[k], ring[after]))
        before = ring
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    canvas.append(bm)
    # The battens round it over the tarpaulin's skirt.
    z0, z1 = high - BATTEN_DOWN - 0.035, high - BATTEN_DOWN + 0.025
    for x0, x1, y0, y1 in (
        (-cx, cx, -deep / 2, -cy - skirt),
        (-cx, cx, cy + skirt, deep / 2),
        (-long / 2, -cx - skirt, -cy, cy),
        (cx + skirt, long / 2, -cy, cy),
    ):
        iron.append(slab(x0, x1, y0, y1, z0, z1, 0.003))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Canvas", join(*canvas), 60.0)
    return owner


def hatch_cleat(at):
    owner = part("hatch_cleat", at)
    iron, out = [], CLEAT_OUT
    # The cleat: a forged palm riveted to the face, its jaw bent out and down over the batten.
    iron.append(slab(-0.034, 0.034, -0.009, 0.0, -0.05, 0.08, 0.004))
    jaw = [
        (-0.002, 0.071),
        (-out + 0.013, 0.071),
        (-out + 0.004, 0.067),
        (-out, 0.058),
        (-out, 0.004),
        (-out + 0.004, 0.0),
        (-out + 0.009, 0.0),
    ]
    jaw += [
        (-out + 0.0125, 0.004),
        (-out + 0.0125, 0.052),
        (-out + 0.016, 0.0575),
        (-0.002, 0.0585),
    ]
    iron.append(side_prism(jaw, 0.054, 0.0, 0.0025))
    for z in (-0.034, 0.0):
        iron.append(rivet((0.0, -0.009, z - 0.004), 0.0085))
    # The wedge, driven in from one side: its thick end stands out past the jaw.
    wedge = prism(
        [(-0.06, -0.0245), (0.05, -0.0265), (0.05, -0.0365), (-0.06, -0.0375)], 0.036, "Z", 0.002, 1
    )
    iron.append(move(wedge, (0.0, 0.0, 0.026)))
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def towing_post(at):
    owner = part("towing_post", at)
    long, deep = 0.6, 0.6
    iron, bright = [], []
    # The post: a flanged foot bolted down, webs up from it, a round column, a cast head.
    iron.append(slab(-long / 2, long / 2, -deep / 2, deep / 2, 0.0, 0.03, 0.006))
    for x in (-0.24, 0.24):
        for y in (-0.24, 0.24):
            iron.append(nut_on((x, y, 0.03), 0.044, 0.012))
    column = [
        (0.235, 0.03),
        (0.215, 0.045),
        (0.185, 0.075),
        (0.165, 0.12),
        (0.152, 0.2),
        (0.146, 0.45),
        (0.15, 0.64),
        (0.168, 0.675),
        (0.196, 0.695),
        (0.2, 0.705),
        (0.2, 0.765),
        (0.194, 0.775),
        (0.0, 0.782),
    ]
    iron.append(lathe(column, 40))
    for z in (0.3, 0.52):
        iron.append(
            lathe(
                [(0.147, z - 0.018), (0.157, z - 0.013), (0.157, z + 0.013), (0.147, z + 0.018)], 40
            )
        )
    for k in range(8):
        angle = 2 * math.pi * k / 8 + math.pi / 8
        rib = side_prism(
            [(0.14, 0.03), (0.262, 0.03), (0.262, 0.042), (0.158, 0.17), (0.14, 0.17)],
            0.018,
            0.0,
            0.003,
        )
        iron.append(move(rib, matrix=Matrix.Rotation(angle, 4, "Z")))
    pivot = 0.86
    # The cheeks the hook's pin rides in, over the head.
    for y in (-0.066, 0.066):
        cheek = [
            (-0.12, 0.775),
            (0.14, 0.775),
            (0.12, 0.83),
            (0.03, 0.9),
            (-0.02, 0.922),
            (-0.09, 0.922),
            (-0.118, 0.895),
            (-0.124, 0.86),
        ]
        iron.append(move(prism(cheek, 0.034, "-Y", 0.006, 1), (0.0, y, 0.0)))
        for x in (-0.09, 0.09):
            iron.append(rivet((x, y + math.copysign(0.017, y), 0.8), 0.011, "Y" if y > 0 else "-Y"))
    pin = [
        (0.0, -0.11),
        (0.036, -0.108),
        (0.036, -0.09),
        (0.022, -0.088),
        (0.022, 0.088),
        (0.036, 0.09),
        (0.036, 0.108),
        (0.0, 0.11),
    ]
    bright.append(move(lathe(pin, 18, "Y"), (-0.06, 0.0, pivot)))
    # The spring: a coil between two plates forward of the pin, its rod through it to the shank.
    for x in (0.04, 0.27):
        plate = [
            (0.0, -0.0125),
            (0.096, -0.0125),
            (0.1, -0.009),
            (0.1, 0.009),
            (0.096, 0.0125),
            (0.0, 0.0125),
        ]
        iron.append(move(lathe(plate, 28, "X"), (x, 0.0, pivot)))
    coil, turns, steps = [], 6, 120
    for k in range(steps + 1):
        share = k / steps
        angle = 2 * math.pi * turns * share
        coil.append(
            (0.062 + 0.186 * share, 0.074 * math.cos(angle), pivot + 0.074 * math.sin(angle))
        )
    iron.append(tube(coil, 0.0125, 8))
    bright.append(move(cylinder(0.02, 0.33, 14, "X", 0.003), (-0.04, 0.0, pivot)))
    # The hook: forged, thick at its bend and drawn to a snub point, a keeper over its mouth.
    line, girth = (
        [(-0.02, 0.0, pivot), (-0.06, 0.0, pivot), (-0.1, 0.0, pivot)],
        [0.034, 0.038, 0.031],
    )
    for k in range(13):
        angle = -math.pi * k / 12
        line.append((-0.19 + 0.07 * math.cos(angle), 0.0, pivot + 0.07 * math.sin(angle)))
        girth.append(0.03 + 0.007 * math.sin(math.pi * k / 12))
    line.append((-0.262, 0.0, pivot + 0.03))
    girth.append(0.028)
    rows = [tube([line[k], line[k + 1]], girth[k], 12, caps=False) for k in range(0)]
    hook = bmesh.new()
    rings = []
    for index, (x, _, z) in enumerate(line):
        ahead, behind = line[min(index + 1, len(line) - 1)], line[max(index - 1, 0)]
        dx, dz = ahead[0] - behind[0], ahead[2] - behind[2]
        size = math.hypot(dx, dz)
        nx, nz = -dz / size, dx / size
        rings.append(
            [
                hook.verts.new(
                    (
                        x + girth[index] * math.cos(a) * nx,
                        girth[index] * 0.86 * math.sin(a),
                        z + girth[index] * math.cos(a) * nz,
                    )
                )
                for a in (2 * math.pi * k / 14 for k in range(14))
            ]
        )
    for low, up in zip(rings, rings[1:]):
        for k in range(14):
            hook.faces.new((low[k], low[(k + 1) % 14], up[(k + 1) % 14], up[k]))
    hook.faces.new(rings[0])
    hook.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(hook, faces=hook.faces)
    iron += [hook, *rows]
    tip = line[-1]
    iron.append(
        move(lathe([(0.026, -0.004), (0.0285, 0.006), (0.021, 0.022), (0.0, 0.03)], 14), tip)
    )
    keeper = spline(
        [
            (-0.07, 0.0, pivot + 0.052),
            (-0.15, 0.0, pivot + 0.07),
            (-0.235, 0.0, pivot + 0.075),
            (-0.268, 0.0, pivot + 0.062),
        ],
        4,
    )
    bright.append(tube(keeper, 0.0085, 8))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 45.0)
    return owner


def skylight_casing(at):
    owner = part("skylight_casing", at)
    long, deep, high = 1.0, 1.0, CASING
    white, iron = [], []
    # Its plating, a bay of it: a butt strap at its after end, rivets along its angles, a capping.
    white.append(
        slab(-long / 2, long / 2, -deep / 2 + 0.012, deep / 2 - 0.012, 0.0, high - 0.02, 0.0)
    )
    white.append(
        along(
            [
                (-deep / 2 + 0.004, high - 0.034),
                (-deep / 2, high - 0.028),
                (-deep / 2, high - 0.006),
                (-deep / 2 + 0.006, high),
                (deep / 2 - 0.006, high),
                (deep / 2, high - 0.006),
                (deep / 2, high - 0.028),
                (deep / 2 - 0.004, high - 0.034),
            ]
        )
    )
    for side in (-1, 1):
        face, axis = side * (deep / 2 - 0.012), "Y" if side > 0 else "-Y"
        white.append(
            slab(
                -long / 2,
                -long / 2 + 0.075,
                *sorted((face, face + side * 0.007)),
                0.052,
                high - 0.036,
                0.002,
            )
        )
        for k in range(6):
            for x in (0.018, 0.057):
                white.append(
                    rivet((-long / 2 + x, face + side * 0.007, 0.085 + k * 0.066), 0.0075, axis)
                )
        for k in range(12):
            x = -long / 2 + 0.105 + k * 0.0775
            white.append(rivet((x, face, high - 0.055), 0.0075, axis))
            iron.append(rivet((x, side * (deep / 2 - 0.004), 0.032), 0.0075, axis))
        iron.append(
            slab(
                -long / 2,
                long / 2,
                *sorted((side * (deep / 2 - 0.02), side * (deep / 2 - 0.004))),
                0.0,
                0.052,
                0.002,
            )
        )
        iron.append(
            slab(
                -long / 2,
                long / 2,
                *sorted((side * (deep / 2 - 0.02), side * deep / 2)),
                0.0,
                0.008,
                0.002,
            )
        )
        # A stiffener down the middle of the bay.
        white.append(
            slab(0.035, 0.045, *sorted((face, face + side * 0.011)), 0.053, high - 0.035, 0.002)
        )
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


clear()
stage()
places = (
    (skylight_bay, (0.0, 0.0, 0.0)),
    (skylight_end, (-0.53, 0.0, 0.0)),
    (locker_bay, (3.0, 0.0, 0.0)),
    (deck_bench, (6.0, 0.0, 0.0)),
    (hatch_cover, (9.0, 0.0, 0.0)),
    (hatch_cleat, (9.0, -1.0, 0.6 - BATTEN_DOWN)),
    (towing_post, (12.0, 0.0, 0.0)),
    (skylight_casing, (0.0, 3.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("deck")
