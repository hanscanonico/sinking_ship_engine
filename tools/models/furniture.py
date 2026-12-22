"""The furniture of her rooms, built in Blender: exec this file in the live Blender (it reads kit.py
beside it), or run it headless, and it writes art/models/furniture/furniture.blend, which
tools/export_assets.py exports as assets/models/furniture.glb. Carried over from the Unity repo and
made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/furniture.py

Each part dresses one low box of her data that stands on a room's floor (`room_furniture` says which
box is what): the game sets it down on the box's foot, scaled along each axis to the box, so its
sides stand where the box's do and its top is the box's (`furniture_fittings`). A part is made to
the size most of her boxes of its kind have, given beside it here (L along X, D along Y, H up Z), its
pivot on the floor under the middle of its footprint; a part with a front faces -Y. The upholstered
seats are the one exception to the box's top: their arms and backs stand over the seat.

  table_cloth   a table's white cloth, hanging in folds to HEM over the floor, open beneath (0.8 by
                0.8, 0.72)
  table_board   a bare table's top of scrubbed deal boards (0.8 by 0.8, 0.045 thick under 0.72)
  table_leg     one of its legs under the hem, a turned foot HEM tall
  card_table    a smoking room's card table: baize let into a moulded mahogany top, counter wells at
                its corners, tapered legs (0.9 by 0.9, 0.75)
  writing_desk  a reading room's pedestal desk, leather let into its top, its drawers to -Y
                (1.2 by 0.65, 0.76)
  mess_table    a crew's or third class's mess table of scrubbed deal boards on trestles, a bench
                along each long side under its board (4.0 by 1.0, 0.75)
  bench_seat    a metre of a slatted bench's seat (1.0 by 0.5, 0.45); drawn out to its length
  bench_end     a bench's cast-iron standard (0.06 by 0.5, to under the seat)
  settee        a buttoned settee in its room's covering, arms and back over its seat (2.0 by 0.8,
                0.45)
  armchair      an armchair the same (0.8 by 0.8, 0.45)
  counter_bay   a metre of a panelled counter under a teak top (1.0 by 0.7, 1.0)
  range_bay     a galley range's oven bay: a cast-iron body, hot plates in its top, an oven and a
                fire door on each long face, a towel rail along it (1.2 by 1.2, 0.9)
  stores_crate  a stowed crate of a working space's stores, boarded on battens (0.7 by 0.7, 0.6)
  apparatus     a gymnasium's apparatus: a cased body under a leather top (1.5 by 0.7, 1.0)
  berth         a crew's or a passenger's berth: a wooden cot, its mattress made up, a blanket
                turned down and a pillow (1.9 by 0.7, 0.44)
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
    boards,
    bolt,
    clear,
    cushion,
    cylinder,
    drop_handle,
    fielded,
    join,
    knob,
    lathe,
    loft,
    mesh,
    moulded,
    move,
    on_top,
    part,
    ringed,
    save,
    side_prism,
    slab,
    stage,
    tapered,
    triangles,
    tube,
    turned,
)

HEM = 0.15


def cloth_outline(half, corner, folds, depth, steps=5):
    """The plan of a cloth's fall round a square table: straight sides with rounded corners, each
    side drawn in so deep a run of folds (never out past half), the corner's fold fullest."""
    points = []
    straight = 2.0 * (half - corner)
    for side in range(4):
        turn = side * math.pi / 2.0
        cos_t, sin_t = math.cos(turn), math.sin(turn)
        count = folds * 5
        for index in range(count):
            t = index / count
            along = -straight / 2.0 + straight * t
            # Folds of uneven width: they crowd toward the corners as a cloth's do.
            phase = t + 0.035 * math.sin(2.0 * math.pi * t * 2.0 + side)
            swell = 0.55 + 0.45 * abs(2.0 * t - 1.0)
            drawn = depth * swell * (0.5 - 0.5 * math.cos(2.0 * math.pi * folds * phase))
            x, y = along, -half + drawn
            points.append((x * cos_t - y * sin_t, x * sin_t + y * cos_t))
        for index in range(steps):
            angle = -math.pi / 2.0 + (math.pi / 2.0) * index / steps
            pinch = depth * 0.5 * math.sin(math.pi * index / steps) ** 2
            x = (half - corner) + (corner - pinch) * math.cos(angle)
            y = -(half - corner) + (corner - pinch) * math.sin(angle)
            points.append((x * cos_t - y * sin_t, x * sin_t + y * cos_t))
    return points


def table_cloth(at):
    """A white cloth over a table's top, hanging in folds to HEM, open beneath: a thin skin, so the
    legs show under its hem and its fall reads as cloth, not a block."""
    owner = part("table_cloth", at)
    half, corner, thick, folds = 0.4, 0.045, 0.004, 5
    heights = [
        (0.72, 0.0, 0.008),
        (0.7165, 0.0, 0.002),
        (0.708, 0.001, 0.0),
        (0.68, 0.006, 0.0),
        (0.58, 0.016, 0.0),
        (0.44, 0.024, 0.0),
        (0.3, 0.029, 0.0),
        (HEM + 0.012, 0.031, 0.0),
        (HEM, 0.031, 0.001),
    ]
    outer, inner = [], []
    for height, depth, inset in heights:
        ring = cloth_outline(half - inset, corner, folds, depth)
        outer.append([(x, y, height) for x, y in ring])
    for height, depth, _ in reversed(heights[3:]):
        ring = cloth_outline(half - thick, corner - thick, folds, depth)
        inner.append([(x, y, height) for x, y in ring])
    made = loft([*outer, *inner], first=True, last=True)
    mesh(owner, "Linen", made, 60.0)
    return owner


def table_board(at):
    """A bare table's top: scrubbed deal boards clamped at their ends, 0.045 thick under 0.72."""
    owner = part("table_board", at)
    top = [
        boards(-0.34, 0.34, -0.4, 0.4, 0.692, 0.72, 5, 0.0025),
        slab(-0.4, -0.3425, -0.4, 0.4, 0.692, 0.72),
        slab(0.3425, 0.4, -0.4, 0.4, 0.692, 0.72),
        # The rail under it, set in from the edge.
        slab(-0.37, 0.37, -0.37, -0.35, 0.675, 0.693),
        slab(-0.37, 0.37, 0.35, 0.37, 0.675, 0.693),
        slab(-0.37, -0.35, -0.35, 0.35, 0.675, 0.693),
        slab(0.35, 0.37, -0.35, 0.35, 0.675, 0.693),
    ]
    mesh(owner, "Tread", join(*top))
    return owner


def table_leg(at):
    owner = part("table_leg", at)
    height = HEM + 0.01
    profile = [
        (0.019, 0.0),
        (0.024, 0.006),
        (0.025, 0.02),
        (0.016, 0.034),
        (0.015, 0.045),
        (0.024, 0.07),
        (0.028, 0.095),
        (0.024, 0.12),
        (0.018, 0.134),
        (0.026, 0.142),
        (0.026, height),
    ]
    mesh(owner, "Wood", turned(profile, 14, 2), 55.0)
    return owner


def card_table(at):
    owner = part("card_table", at)
    rim = ringed(
        [(0.012, 0.0), (0.0, 0.008), (0.0, 0.022), (0.004, 0.032), (0.014, 0.035)],
        [(0.052, 0.035), (0.058, 0.029), (0.058, 0.0)],
    )
    wood = [on_top(-0.45, 0.45, -0.45, 0.45, rim, 0.715, 0.02)]
    wood.append(slab(-0.4, 0.4, -0.4, 0.4, 0.715, 0.738, 0.0))
    # An apron moulded along its foot, a drawer in it for the cards.
    for sign in (-1, 1):
        wood.append(slab(-0.375, 0.375, sign * 0.405, sign * 0.385, 0.615, 0.716))
        wood.append(slab(sign * 0.405, sign * 0.385, -0.375, 0.375, 0.615, 0.716))
        wood.append(slab(-0.38, 0.38, sign * 0.411, sign * 0.395, 0.61, 0.622, 0.004))
        wood.append(slab(sign * 0.411, sign * 0.395, -0.38, 0.38, 0.61, 0.622, 0.004))
        wood.append(
            moulded(
                -0.13,
                0.13,
                0.632,
                0.702,
                ((0, 0), (0, 0.006), (0.004, 0.008)),
                sign * 0.405,
                sign,
                filled=True,
            )
        )
    for x in (-0.385, 0.385):
        for y in (-0.385, 0.385):
            wood.append(slab(x - 0.028, x + 0.028, y - 0.028, y + 0.028, 0.58, 0.716, 0.004))
            wood.append(tapered(x, y, 0.045, 0.582, 0.015, 0.026))
            wood.append(slab(x - 0.021, x + 0.021, y - 0.021, y + 0.021, 0.0, 0.048, 0.005))
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "Baize", slab(-0.393, 0.393, -0.393, 0.393, 0.735, 0.7435, 0.0))
    # A brass well for the counters at each corner, a pull on each drawer.
    brass = []
    for x in (-0.34, 0.34):
        for y in (-0.34, 0.34):
            well = [(0.036, 0.0), (0.036, 0.004), (0.032, 0.0045), (0.028, 0.002), (0.0, 0.0015)]
            brass.append(move(lathe(well, 18), (x, y, 0.7432)))
    for sign in (-1, 1):
        axis = "-Y" if sign < 0 else "Y"
        brass.append(move(knob(0.011, axis), (0.0, sign * 0.413, 0.667)))
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def writing_desk(at):
    owner = part("writing_desk", at)
    rim = ringed(
        [(0.012, 0.0), (0.004, 0.006), (0.0, 0.016), (0.0, 0.028), (0.005, 0.035)],
        [(0.056, 0.035), (0.06, 0.031), (0.06, 0.0)],
    )
    wood = [
        on_top(-0.6, 0.6, -0.325, 0.325, rim, 0.725, 0.012),
        slab(-0.55, 0.55, -0.27, 0.27, 0.725, 0.75, 0.0),
    ]
    for sign in (-1, 1):
        inside, outside = sign * 0.18, sign * 0.58
        wood.append(slab(inside, outside, -0.292, 0.292, 0.055, 0.727, 0.004))
        wood.append(slab(sign * 0.17, sign * 0.59, -0.31, 0.31, 0.0, 0.05, 0.006))
        wood.append(slab(sign * 0.174, sign * 0.586, -0.304, 0.304, 0.048, 0.064, 0.007))
        # Stiles at its front's corners, and a panel let into each outer end and its back.
        for x in (sign * 0.192, sign * 0.568):
            wood.append(slab(x - 0.012, x + 0.012, -0.3, -0.288, 0.062, 0.726, 0.002))
        end = fielded(-0.24, 0.24, 0.12, 0.67, 0.0)
        turn = Matrix.Rotation(math.pi / 2 * sign, 4, "Z")
        wood.append(move(end, matrix=Matrix.Translation((outside, 0.0, 0.0)) @ turn))
        lower, upper = min(inside, outside), max(inside, outside)
        wood.append(fielded(lower + 0.05, upper - 0.05, 0.12, 0.67, 0.292, 1))
    wood.append(slab(-0.181, 0.181, 0.262, 0.28, 0.3, 0.727))
    wood.append(slab(-0.181, 0.181, -0.29, 0.262, 0.622, 0.727, 0.002))
    brass = []
    drawer = (
        (0.0, 0.0),
        (0.0, 0.009),
        (0.004, 0.012),
        (0.009, 0.012),
        (0.011, 0.0095),
        (0.014, 0.0095),
    )
    for sign in (-1, 1):
        x = sign * 0.38
        for z0, z1 in ((0.075, 0.295), (0.305, 0.495), (0.505, 0.705)):
            wood.append(moulded(x - 0.172, x + 0.172, z0, z1, drawer, -0.291, filled=True))
            brass.append(drop_handle(x, -0.3, (z0 + z1) / 2 + 0.012))
            key = [(0.0, 0.0), (0.0075, 0.0), (0.0065, 0.002), (0.0, 0.0022)]
            brass.append(move(lathe(key, 10, "-Y"), (x, -0.3, z1 - 0.03)))
    wood.append(moulded(-0.166, 0.166, 0.634, 0.714, drawer, -0.291, filled=True))
    brass.append(drop_handle(0.0, -0.3, 0.685))
    mesh(owner, "Wood", join(*wood))
    leather = slab(-0.541, 0.541, -0.266, 0.266, 0.748, 0.7565, 0.0)
    mesh(owner, "Leather", leather)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def mess_table(at):
    owner = part("mess_table", at)
    deal = [boards(-1.94, 1.94, -0.5, 0.5, 0.722, 0.75, 6)]
    for sign in (-1, 1):
        deal.append(slab(sign * 1.943, sign * 2.0, -0.5, 0.5, 0.722, 0.75))
        deal.append(
            boards(
                -2.0,
                2.0,
                min(sign * 0.22, sign * 0.5),
                max(sign * 0.22, sign * 0.5),
                0.422,
                0.45,
                2,
            )
        )
    # A fiddle's rail under the board all round, battens across it over each trestle.
    wood = []
    for sign in (-1, 1):
        wood.append(slab(-1.93, 1.93, sign * 0.4, sign * 0.375, 0.64, 0.723))
        wood.append(slab(sign * 1.93, sign * 1.905, -0.376, 0.376, 0.64, 0.723))
        wood.append(slab(-1.975, 1.975, sign * 0.341, sign * 0.37, 0.35, 0.423))
    outline = [
        (-0.2, 0.05),
        (-0.13, 0.05),
        (-0.085, 0.3),
        (-0.085, 0.42),
        (-0.15, 0.6),
        (-0.15, 0.66),
        (0.15, 0.66),
        (0.15, 0.6),
        (0.085, 0.42),
        (0.085, 0.3),
        (0.13, 0.05),
        (0.2, 0.05),
        (0.14, 0.12),
        (-0.14, 0.12),
    ]
    iron = []
    for x in (-1.75, 0.0, 1.75):
        # A cut-out trestle: a shaped board on a sledge foot, a cleat under the top.
        shaped = [outline[index] for index in (0, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2)]
        wood.append(side_prism(shaped, 0.034, x))
        wood.append(slab(x - 0.04, x + 0.04, -0.27, 0.27, 0.0, 0.052, 0.008))
        wood.append(slab(x - 0.035, x + 0.035, -0.38, 0.38, 0.655, 0.723))
        for sign in (-1, 1):
            leg = [
                (sign * 0.29, 0.0),
                (sign * 0.33, 0.0),
                (sign * 0.35, 0.18),
                (sign * 0.37, 0.0),
                (sign * 0.43, 0.0),
                (sign * 0.43, 0.02),
                (sign * 0.4, 0.36),
                (sign * 0.32, 0.36),
                (sign * 0.29, 0.02),
            ]
            wood.append(side_prism(leg if sign > 0 else leg[::-1], 0.032, x))
            wood.append(slab(x - 0.03, x + 0.03, sign * 0.235, sign * 0.485, 0.375, 0.423))
            iron.append(bolt((x, sign * 0.27, 0.03), 0.016, "Y" if sign > 0 else "-Y"))
            iron.append(slab(x - 0.055, x + 0.055, sign * 0.27, sign * 0.274, 0.0, 0.012, 0.001))
    wood.append(slab(-1.8, 1.8, -0.022, 0.022, 0.2, 0.28))
    for x in (-1.82, 1.82):
        wood.append(slab(x - 0.012, x + 0.012, -0.012, 0.012, 0.17, 0.31, 0.003))
    mesh(owner, "Tread", join(*deal))
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


def bench_seat(at):
    owner = part("bench_seat", at)
    slats, count = [], 5
    gap = 0.012
    wide = (0.5 - gap * (count - 1)) / count
    for index in range(count):
        y0 = -0.25 + index * (wide + gap)
        # Its front and back slats rounded over where a knee meets them.
        slats.append(
            slab(-0.5, 0.5, y0, y0 + wide, 0.42, 0.45, 0.009 if index in (0, count - 1) else 0.005)
        )
    iron = []
    for sign in (-1, 1):
        iron.append(slab(-0.5, 0.5, sign * 0.17, sign * 0.21, 0.413, 0.421, 0.001))
        iron.append(slab(-0.5, 0.5, sign * 0.186, sign * 0.194, 0.375, 0.414, 0.001))
    mesh(owner, "Wood", join(*slats))
    mesh(owner, "Iron", join(*iron))
    return owner


def bench_end(at):
    owner = part("bench_end", at)
    # A cast standard: two splayed legs on pads, an arch between them, a web under the seat.
    outline = [
        (-0.25, 0.0),
        (-0.165, 0.0),
        (-0.165, 0.018),
        (-0.185, 0.03),
        (-0.14, 0.16),
        (-0.085, 0.25),
        (0.0, 0.285),
        (0.085, 0.25),
        (0.14, 0.16),
        (0.185, 0.03),
        (0.165, 0.018),
        (0.165, 0.0),
        (0.25, 0.0),
        (0.25, 0.018),
        (0.225, 0.032),
        (0.18, 0.18),
        (0.155, 0.29),
        (0.17, 0.345),
        (0.24, 0.38),
        (0.24, 0.407),
        (-0.24, 0.407),
        (-0.24, 0.38),
        (-0.17, 0.345),
        (-0.155, 0.29),
        (-0.18, 0.18),
        (-0.225, 0.032),
        (-0.25, 0.018),
    ]
    iron = [side_prism(outline, 0.02, 0.0, 0.004)]
    # The flange a casting is stiffened by, along the top and round each foot.
    iron.append(slab(-0.025, 0.025, -0.24, 0.24, 0.4, 0.41, 0.002))
    for sign in (-1, 1):
        iron.append(slab(-0.025, 0.025, sign * 0.165, sign * 0.25, 0.0, 0.012, 0.003))
        iron.append(move(cylinder(0.03, 0.026, 14, "X", 0.003, -0.013), (0.0, sign * 0.115, 0.335)))
    mesh(owner, "Iron", join(*iron))
    return owner


def buttoned(x0, x1, z0, z1, y, columns, rows, deep=0.012, slope=0.0):
    """A buttoned back facing -Y: its stuffing swells between the buttons, drawn in at each."""
    across, up = columns * 6, rows * 5
    lines = []
    wide, high = x1 - x0, z1 - z0
    for j in range(up + 1):
        v = j / up
        line = []
        for i in range(across + 1):
            u = i / across
            swell = 1.0
            for row in range(rows + 1):
                shift = 0.5 if row % 2 else 0.0
                near = (u * columns - shift) - round(u * columns - shift)
                reach = math.hypot(near * wide / columns, (v * rows - row) * high / rows)
                if 0 < row < rows:
                    swell = min(swell, 1.0 - math.exp(-((reach / 0.035) ** 2)))
            edge = min(u, 1 - u, 1.0) * wide
            rim = min(edge / 0.03, v * high / 0.03, (1 - v) * high / 0.03, 1.0)
            out = deep * swell * math.sin(rim * math.pi / 2)
            line.append((x0 + wide * u, y - out + slope * v, z0 + high * v))
        lines.append(line)
    made = bmesh.new()
    grid = [[made.verts.new(point) for point in line] for line in lines]
    for j in range(up):
        for i in range(across):
            made.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
    # Its edge turned back to the frame behind it.
    rim = [grid[0][i] for i in range(across + 1)]
    rim += [grid[j][across] for j in range(1, up + 1)]
    rim += [grid[up][i] for i in range(across - 1, -1, -1)]
    rim += [grid[j][0] for j in range(up - 1, 0, -1)]
    back = [made.verts.new((vert.co.x, y + 0.02 + slope, vert.co.z)) for vert in rim]
    for index in range(len(rim)):
        after = (index + 1) % len(rim)
        made.faces.new((rim[index], back[index], back[after], rim[after]))
    made.faces.new(back)
    spots = []
    for row in range(1, rows):
        shift = 0.5 if row % 2 else 0.0
        for column in range(columns + 1):
            u = (column + shift) / columns
            if 0.04 < u < 0.96:
                spots.append(
                    (x0 + wide * u, y + slope * row / rows - 0.0005, z0 + high * row / rows)
                )
    head = [(0.0, 0.0), (0.0085, 0.0), (0.0075, 0.0035), (0.0, 0.005)]
    return made, [move(lathe(head, 8, "-Y"), spot) for spot in spots]


def upholstered(name, at, length, arm):
    """A seat LENGTH long, 0.8 deep, its seat's top at 0.45, arms ARM wide to 0.62, its back to 0.78:
    buttoned back, rolled arms with pleated fronts, loose cushions, on turned feet with castors."""
    owner = part(name, at)
    half = length / 2
    inner = half - arm
    wood, brass = [], []
    foot = [
        (0.012, 0.022),
        (0.02, 0.03),
        (0.026, 0.045),
        (0.018, 0.058),
        (0.022, 0.066),
        (0.031, 0.08),
        (0.03, 0.095),
    ]
    for sign_x in (-1, 1):
        for sign_y in (-1, 1):
            spot = (sign_x * (half - 0.055), sign_y * 0.335, 0.0)
            wood.append(move(turned(foot, 12, 2), spot))
            brass.append(move(cylinder(0.013, 0.012, 10, "Z", 0.002, 0.018), spot))
            brass.append(
                move(cylinder(0.013, 0.014, 12, "X", 0.003, -0.007), (spot[0], spot[1], 0.013))
            )
    rail = [
        (0.004, 0.0),
        (0.0, 0.006),
        (0.0, 0.062),
        (0.007, 0.068),
        (0.001, 0.076),
        (0.001, 0.088),
        (0.006, 0.095),
    ]
    wood.append(on_top(-half + 0.012, half - 0.012, -0.388, 0.388, rail, 0.092, 0.01, filled=True))
    wood.append(slab(-half + 0.02, half - 0.02, -0.38, 0.38, 0.09, 0.1, 0.0))
    cloth = [slab(-inner - 0.01, inner + 0.01, -0.372, 0.24, 0.185, 0.36, 0.02)]
    count = 3 if length > 1.2 else 1
    wide = 2 * inner / count
    for index in range(count):
        x0 = -inner + index * wide + 0.003
        cloth.append(
            cushion(x0, x0 + wide - 0.006, -0.398, 0.2, 0.35, 0.462, 0.016, 0.034, 0.045, 0.0055)
        )
    # The back: a frame rolled over at its top, its buttoned face leaning from the seat.
    roll = []
    for turn in range(-70, 231, 25):
        angle = math.radians(turn)
        roll.append((0.305 - 0.088 * math.cos(angle), 0.69 + 0.09 * math.sin(angle)))
    outline = [(0.39, 0.186), (0.4025, 0.6), *reversed(roll), (0.235, 0.6), (0.225, 0.186)]
    cloth.append(side_prism(outline, 2 * half - 0.004, 0.0, 0.006))
    columns = max(2, round((2 * inner) / 0.21))
    face, buttons = buttoned(
        -inner + 0.004, inner - 0.004, 0.44, 0.705, 0.236, columns, 3, 0.03, 0.006
    )
    cloth.append(face)
    cloth.extend(buttons)
    for sign in (-1, 1):
        middle = sign * (half - arm / 2)
        cloth.append(
            slab(
                middle - arm / 2 + 0.008, middle + arm / 2 - 0.004, -0.37, 0.26, 0.185, 0.565, 0.012
            )
        )
        # The arm's roll, swelling a little to its front, and the pleated scroll that closes it.
        rows = []
        for y, radius in (
            (0.28, 0.056),
            (0.1, 0.058),
            (-0.2, 0.062),
            (-0.36, arm / 2 - 0.001),
            (-0.385, arm / 2 - 0.002),
        ):
            line = []
            for step in range(16):
                angle = 2 * math.pi * step / 16
                line.append(
                    (
                        middle + radius * math.cos(angle),
                        y,
                        0.62 - arm / 2 + radius * math.sin(angle),
                    )
                )
            rows.append(line)
        cloth.append(loft(rows))
        scroll = [
            (arm / 2 - 0.004, 0.0),
            (arm / 2 - 0.004, 0.008),
            (arm / 2 - 0.012, 0.014),
            (0.02, 0.009),
            (0.012, 0.01),
            (0.0, 0.014),
        ]
        cloth.append(move(lathe(scroll, 18, "-Y"), (middle, -0.386, 0.62 - arm / 2)))
        nail = [(0.0, 0.0), (0.0042, 0.0), (0.003, 0.0022), (0.0, 0.003)]
        for step in range(9):
            z = 0.2 + step * 0.036
            for x in (middle - arm / 2 + 0.016, middle + arm / 2 - 0.012):
                brass.append(move(lathe(nail, 6, "-Y"), (x, -0.37, z)))
    mesh(owner, "Upholstery", join(*cloth), 60.0)
    mesh(owner, "Wood", join(*wood))
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def settee(at):
    return upholstered("settee", at, 2.0, 0.15)


def armchair(at):
    return upholstered("armchair", at, 0.8, 0.13)


def counter_bay(at):
    owner = part("counter_bay", at)
    # Its ends are flush: a counter is bays side by side.
    wood = [
        slab(-0.5, 0.5, -0.35, 0.35, 0.965, 1.0, 0.007),
        slab(-0.5, 0.5, -0.338, 0.338, 0.95, 0.967, 0.006),
        slab(-0.5, 0.5, -0.32, 0.32, 0.085, 0.952, 0.0),
        slab(-0.5, 0.5, -0.3, 0.3, 0.0, 0.086, 0.0),
    ]
    for sign in (-1, 1):
        # Stiles and rails proud of the carcass, a fielded panel in each of the two lights.
        for x0, x1 in ((-0.5, -0.45), (-0.03, 0.03), (0.45, 0.5)):
            wood.append(slab(x0, x1, sign * 0.318, sign * 0.332, 0.085, 0.952, 0.002))
        for x0, x1 in ((-0.45, -0.03), (0.03, 0.45)):
            for z0, z1 in ((0.085, 0.17), (0.7, 0.75), (0.905, 0.952)):
                wood.append(slab(x0, x1, sign * 0.318, sign * 0.332, z0, z1, 0.002))
            wood.append(fielded(x0 + 0.002, x1 - 0.002, 0.172, 0.698, sign * 0.319, sign))
            wood.append(fielded(x0 + 0.002, x1 - 0.002, 0.752, 0.903, sign * 0.319, sign, 0.8))
    mesh(owner, "Wood", join(*wood))
    brass = []
    for sign in (-1, 1):
        for x in (-0.24, 0.24):
            brass.append(move(knob(0.011, "-Y" if sign < 0 else "Y"), (x, sign * 0.327, 0.83)))
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def oven_door(x0, x1, z0, z1, y, sign):
    """A cast oven door: a frame, a sunk field and its raised boss; (iron, bright, brass)."""
    axis = "-Y" if sign < 0 else "Y"
    profile = (
        (0, 0),
        (0, 0.012),
        (0.005, 0.016),
        (0.022, 0.016),
        (0.03, 0.009),
        (0.04, 0.009),
        (0.05, 0.013),
    )
    iron = [moulded(x0, x1, z0, z1, profile, y, sign, 0.012, filled=True)]
    # Strap hinges at one side, the latch at the other.
    bright = []
    for z in (z0 + 0.05, z1 - 0.05):
        bright.append(
            slab(
                x0 - 0.02, x0 + 0.09, y + sign * 0.014, y + sign * 0.02, z - 0.011, z + 0.011, 0.002
            )
        )
        bright.append(
            move(cylinder(0.008, 0.036, 8, "Z", 0.002, -0.018), (x0 - 0.02, y + sign * 0.013, z))
        )
    bright.append(
        slab(
            x1 - 0.05,
            x1 + 0.02,
            y + sign * 0.014,
            y + sign * 0.022,
            (z0 + z1) / 2 - 0.01,
            (z0 + z1) / 2 + 0.01,
            0.002,
        )
    )
    grip = [(0.0, 0.0), (0.006, 0.0), (0.005, 0.008), (0.011, 0.013), (0.012, 0.02), (0.0, 0.0245)]
    brass = [move(lathe(grip, 10, axis), (x1 - 0.03, y + sign * 0.02, (z0 + z1) / 2))]
    return iron, bright, brass


def range_bay(at):
    owner = part("range_bay", at)
    iron = [
        slab(-0.6, 0.6, -0.555, 0.555, 0.1, 0.862, 0.0),
        slab(-0.6, 0.6, -0.52, 0.52, 0.0, 0.102, 0.0),
    ]
    bright, brass = [], []
    for sign in (-1, 1):
        # Corner pilasters and mouldings cast in the face; its ends flush with the next bay.
        for x0, x1 in ((-0.6, -0.545), (0.545, 0.6), (0.09, 0.135)):
            iron.append(slab(x0, x1, sign * 0.553, sign * 0.572, 0.1, 0.835, 0.003))
        iron.append(slab(-0.6, 0.6, sign * 0.553, sign * 0.584, 0.832, 0.864, 0.008))
        iron.append(slab(-0.6, 0.6, sign * 0.553, sign * 0.58, 0.1, 0.13, 0.006))
        for doors in (
            oven_door(-0.51, 0.055, 0.2, 0.74, sign * 0.555, sign),
            oven_door(0.175, 0.505, 0.5, 0.74, sign * 0.555, sign),
            oven_door(0.175, 0.505, 0.2, 0.44, sign * 0.555, sign),
        ):
            iron.extend(doors[0])
            bright.extend(doors[1])
            brass.extend(doors[2])
        # The rail a cloth hangs on, and a cook holds by in a seaway.
        brass.append(
            tube([(-0.6, sign * 0.59, 0.79), (0.6, sign * 0.59, 0.79)], 0.0085, 8, caps=False)
        )
        for x in (-0.45, 0.0, 0.45):
            brass.append(
                move(cylinder(0.006, 0.035, 8, "Y", 0.0, -0.0175), (x, sign * 0.5725, 0.79))
            )
            brass.append(
                move(cylinder(0.0125, 0.02, 10, "X", 0.002, -0.01), (x, sign * 0.59, 0.79))
            )
    # The top: ground plates with their rings let in, a fiddle round it to hold the pots.
    plates = []
    for x0, x1 in ((-0.6, -0.003), (0.003, 0.6)):
        for y0, y1 in ((-0.6, -0.003), (0.003, 0.6)):
            plates.append(slab(x0, x1, y0, y1, 0.862, 0.884, 0.003))
    iron.extend(plates)
    ring = [
        (0.13, 0.0),
        (0.13, 0.0035),
        (0.127, 0.005),
        (0.092, 0.005),
        (0.089, 0.0035),
        (0.086, 0.005),
        (0.05, 0.005),
        (0.047, 0.0035),
        (0.044, 0.005),
        (0.0, 0.005),
    ]
    for x in (-0.3, 0.3):
        for y in (-0.3, 0.3):
            bright.append(move(lathe(ring, 22), (x, y, 0.883)))
    for sign in (-1, 1):
        bright.append(
            tube([(-0.6, sign * 0.585, 0.8925), (0.6, sign * 0.585, 0.8925)], 0.0075, 7, caps=False)
        )
        for x in (-0.55, -0.18, 0.18, 0.55):
            bright.append(move(cylinder(0.005, 0.01, 6, "Z"), (x, sign * 0.585, 0.88)))
    mesh(owner, "Iron", join(*iron))
    mesh(owner, "Bright", join(*bright), 45.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def stores_crate(at):
    owner = part("stores_crate", at)
    wood = [slab(-0.325, 0.325, -0.325, 0.325, 0.012, 0.585, 0.0)]
    count = 5
    high = (0.6 - 0.004 * (count - 1)) / count
    for side in range(4):
        turn = Matrix.Rotation(math.pi / 2 * side, 4, "Z")
        face = []
        for index in range(count):
            z0 = index * (high + 0.004)
            # Boards sawn by hand: none quite as proud as the next.
            proud = 0.0016 * ((index * 7 + side * 3) % 4)
            face.append(slab(-0.331, 0.331, -0.338 + proud, -0.32, z0, z0 + high, 0.0025))
        for x0, x1 in ((-0.35, -0.29), (0.29, 0.338)):
            face.append(slab(x0, x1, -0.35, -0.336, 0.0, 0.6, 0.003))
        wood.append(move(join(*face), matrix=turn))
    for index in range(6):
        wide = (0.676 - 0.004 * 5) / 6
        y0 = -0.338 + index * (wide + 0.004)
        wood.append(slab(-0.338, 0.338, y0, y0 + wide, 0.583, 0.594 + 0.0012 * (index % 3), 0.0025))
    for x in (-0.25, 0.25):
        wood.append(slab(x - 0.03, x + 0.03, -0.32, 0.32, 0.592, 0.6, 0.002))
    mesh(owner, "Tread", join(*wood))
    # Clout nails where each board crosses a batten, a hoop-iron band round it.
    nails = []
    head = [(0.0, 0.0), (0.0046, 0.0), (0.0036, 0.0014), (0.0, 0.0019)]
    for side in range(4):
        turn = Matrix.Rotation(math.pi / 2 * side, 4, "Z")
        for x in (-0.32, 0.314):
            for index in range(count):
                z = index * (high + 0.004) + high / 2 + 0.02 * (1 if index % 2 else -1)
                nails.append(
                    move(lathe(head, 5, "-Y"), matrix=turn @ Matrix.Translation((x, -0.35, z)))
                )
    mesh(owner, "Iron", join(*nails), 45.0)
    return owner


def apparatus(at):
    owner = part("apparatus", at)
    iron = [
        slab(-0.7, 0.7, -0.3, 0.3, 0.06, 0.92, 0.01),
        slab(-0.75, 0.75, -0.35, 0.35, 0.0, 0.05, 0.006),
        slab(-0.72, 0.72, -0.32, 0.32, 0.048, 0.075, 0.01),
        slab(-0.73, 0.73, -0.33, 0.33, 0.895, 0.925, 0.008),
    ]
    brass, bright = [], []
    for sign in (-1, 1):
        axis = "-Y" if sign < 0 else "Y"
        for x0, x1 in ((-0.66, -0.24), (-0.21, 0.21), (0.24, 0.66)):
            iron.append(fielded(x0, x1, 0.13, 0.85, sign * 0.3, sign, 1.6))
        for x in (-0.68, -0.225, 0.225, 0.68):
            for z in (0.12, 0.36, 0.6, 0.86):
                iron.append(bolt((x, sign * 0.3, z), 0.016, axis, 0.006))
        plate = ((0, 0), (0, 0.004), (0.003, 0.006), (0.008, 0.006), (0.01, 0.0045))
        brass.append(
            moulded(-0.13, 0.13, 0.58, 0.68, plate, sign * 0.309, sign, 0.012, filled=True)
        )
        wheel = [
            (
                0.09 * math.cos(k * math.pi / 10),
                sign * 0.341,
                0.38 + 0.09 * math.sin(k * math.pi / 10),
            )
            for k in range(20)
        ]
        bright.append(tube(wheel, 0.008, 7, closed=True))
        bright.append(move(cylinder(0.02, 0.045, 12, axis, 0.003), (0.0, sign * 0.305, 0.38)))
        for k in range(4):
            angle = k * math.pi / 2 + 0.4
            bright.append(
                tube(
                    [
                        (0.0, sign * 0.343, 0.38),
                        (0.088 * math.cos(angle), sign * 0.341, 0.38 + 0.088 * math.sin(angle)),
                    ],
                    0.0055,
                    6,
                )
            )
    mesh(owner, "Iron", join(*iron))
    mesh(
        owner,
        "Leather",
        cushion(-0.75, 0.75, -0.35, 0.35, 0.92, 1.0, 0.012, 0.03, 0.05, 0.006),
        60.0,
    )
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Bright", join(*bright), 45.0)
    return owner


def berth(at):
    """A cot of framed oak: its made-up mattress, a sheet turned over its blanket, a pillow."""
    owner = part("berth", at)
    wood = [
        slab(-0.915, 0.915, -0.318, 0.318, 0.19, 0.215, 0.0),
        slab(-0.915, 0.915, -0.32, -0.3, 0.0, 0.07),
    ]
    for sign in (-1, 1):
        # The leeboards, a panel let into each, their top edges rounded for a sleeper's arm.
        wood.append(slab(-0.915, 0.915, sign * 0.322, sign * 0.342, 0.062, 0.29, 0.003))
        wood.append(slab(-0.915, 0.915, sign * 0.316, sign * 0.35, 0.278, 0.302, 0.008))
        wood.append(slab(-0.915, 0.915, sign * 0.318, sign * 0.35, 0.05, 0.09, 0.004))
        for x0, x1 in ((-0.86, -0.02), (0.02, 0.86)):
            wood.append(fielded(x0, x1, 0.098, 0.272, sign * 0.341, sign, 0.9))
        # The ends: posts, a shaped rail over a panel.
        x = sign * 0.931
        for y in (-0.33, 0.33):
            wood.append(slab(x - 0.019, x + 0.019, y - 0.02, y + 0.02, 0.0, 0.425, 0.004))
            wood.append(slab(x - 0.019, x + 0.019, y - 0.02, y + 0.02, 0.425, 0.436, 0.005))
        wood.append(slab(x - 0.011, x + 0.011, -0.312, 0.312, 0.07, 0.4, 0.002))
        wood.append(slab(x - 0.019, x + 0.019, -0.312, 0.312, 0.392, 0.44, 0.009))
        wood.append(slab(x - 0.016, x + 0.016, -0.312, 0.312, 0.05, 0.1, 0.004))
    mesh(owner, "Wood", join(*wood))
    mattress = cushion(-0.905, 0.905, -0.312, 0.312, 0.212, 0.356, 0.008, 0.03, 0.05)
    pillow = cushion(0.53, 0.885, -0.25, 0.25, 0.335, 0.441, 0.045, 0.06, 0.07)
    # The sheet's turn-down over the blanket's head.
    fold = draped(0.3, 0.46, 0.0055, 0.0055, 8)
    mesh(owner, "Linen", join(mattress, pillow, fold), 60.0)
    mesh(owner, "Canvas", draped(-0.9, 0.33, 0.0, 0.007, 44), 60.0)
    return owner


# The creases a slept-under blanket keeps: from (x, y) to (x, y), how high and how wide.
CREASES = (
    ((-0.82, -0.26), (-0.45, 0.06), 0.011, 0.022),
    ((-0.78, 0.27), (-0.3, 0.05), 0.009, 0.026),
    ((-0.5, -0.29), (-0.02, -0.12), 0.012, 0.024),
    ((-0.22, 0.29), (0.1, -0.02), 0.013, 0.021),
    ((-0.12, -0.05), (0.3, -0.2), 0.008, 0.028),
    ((0.02, 0.2), (0.31, 0.29), 0.01, 0.02),
    ((-0.62, 0.02), (-0.18, 0.16), 0.007, 0.03),
)


def creased(x, y):
    """How far a blanket is ruckled up off the bed at a place on it: never under it."""
    lift = 0.0025 * (1.0 + math.sin(x * 9.0 + y * 4.0) * math.sin(y * 8.0 - x * 3.0))
    for (ax, ay), (bx, by), high, wide in CREASES:
        run, across = bx - ax, by - ay
        share = max(
            0.0, min(1.0, ((x - ax) * run + (y - ay) * across) / (run * run + across * across))
        )
        bow = 0.02 * math.sin(math.pi * share)
        off = math.hypot(x - ax - share * run, y - ay - share * across - bow)
        lift += high * math.sin(math.pi * (0.12 + 0.76 * share)) * math.exp(-((off / wide) ** 2))
    return lift


def draped(x0, x1, over, thick, steps):
    """A blanket across the mattress from x0 to x1, lying over it and tucked at its sides, creased,
    its ends hemmed down to the bed."""
    edge = [(0.317, 0.25), (0.319, 0.298), (0.313, 0.333), (0.292, 0.3575)]
    flat = [
        (y, 0.3655 + 0.0065 * (1.0 - (y / 0.26) ** 2)) for y in (k * 0.26 / 7 for k in range(-7, 8))
    ]
    section = [(-y, z) for y, z in edge] + flat + [(y, z) for y, z in reversed(edge)]

    def row(x, down):
        line = []
        for y, z in section:
            inside = max(0.0, 1.0 - (abs(y) / 0.292) ** 6)
            sway = 0.002 * (1.0 + math.sin(x * 23.0)) if abs(y) > 0.3 else 0.0
            line.append(
                (
                    x,
                    y + math.copysign(sway + over * 0.3, y),
                    z + over + creased(x, y) * inside - down,
                )
            )
        return line

    rows = [row(x0, thick), row(x0 + 0.001, thick * 0.3)]
    rows += [row(x0 + 0.004 + (x1 - x0 - 0.008) * step / steps, 0.0) for step in range(steps + 1)]
    rows += [row(x1 - 0.001, thick * 0.3), row(x1, thick)]
    return loft(rows, first=False, last=False, closed=False)


clear()
stage()
spots = (
    (table_cloth, 0, 0),
    (table_board, 1, 0),
    (table_leg, 2, 0),
    (card_table, 3.5, 0),
    (writing_desk, 7, 0),
    (mess_table, 0, 2.5),
    (bench_seat, 3, 2.5),
    (bench_end, 4.5, 2.5),
    (settee, 6.5, 2.5),
    (armchair, 0, 5),
    (counter_bay, 1.8, 5),
    (range_bay, 3.6, 5),
    (stores_crate, 5.2, 5),
    (apparatus, 7.5, 5),
    (berth, 9.5, 0),
)
for make, x, y in spots:
    make((x, y, 0.0))
print(triangles())
if bpy.app.background:
    save("furniture")
