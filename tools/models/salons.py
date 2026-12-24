"""Her first class's rooms furnished as they were photographed, built in Blender: run it headless and
it writes art/models/salons/salons.blend, which tools/export_assets.py exports as
assets/models/salons.glb.

    blender -b --factory-startup -P tools/models/salons.py

A floor piece stands on its pivot, centred over it, its back toward +Y and its front toward -Y, made
to the box its blocker is (the client scales it to the box: furniture_fittings):

tub_chair     - 0.8 x 0.8 x 0.45 to its seat, its back to 0.84: the lounge's low round chair in a
                figured cloth, its back sweeping down into its arms, on carved cabriole legs
lounge_settee - 2.0 x 0.8 x 0.45, its back to 0.88: rolled arms and a rolled back in the same cloth, two
                loose cushions, on short cabriole feet
lounge_table  - 0.7 x 0.7 x 0.7: a top with bowed sides and a raised rim on four tall cabriole legs
wing_chair    - 0.8 x 0.8 x 0.45, its back to 1.1: the smoking room's winged chair in nailed leather
club_chair    - 0.8 x 0.8 x 0.45, its back to 0.86: its low one, the back and the arms rolled over
pedestal_table - 0.9 x 0.9 x 0.75: a square top with a raised rim on a carved pillar and four claw feet
salon_chair   - 0.8 x 0.8 x 0.45, its back to 0.97: the reading room's chair in the figured cloth, its
                arms open and of wood
cane_chair    - 0.8 x 0.8 x 0.45, its back to 0.9: the reception room's armchair of woven cane on legs, a
                darker band round it, a green cushion
cane_settee   - 2.0 x 0.8 x 0.45: the second class's entrances' settee of the same cane
round_table   - 0.7 x 0.7 x 0.7: a round white top on four legs of cane
palm_stand    - 0.45 x 0.45 x 0.5 to its top, its leaves to 2.05: a kentia palm in a glazed pot on a
                Moorish stand
fireplace     - 1.9 x 0.42 x 1.2 to its shelf, its overmantel to 2.44: a white marble mantel, a grate and
                a fender, an oval mirror over them
smoking_fireplace - the same mantel, a seascape over it in mahogany
tapestry      - 3.81 x 2.01 on a wall's face, its pivot in its middle: a hunt woven in wools
                (tools/weave_tapestry.py) in a gilt fillet and a carved white moulding
upright_piano - 1.5 x 0.62 x 1.3, its keys open
grand_piano   - 1.5 x 2.1 x 1.0, its tail toward +Y

On a loose dining table (props.glb's dining_table, in that part's own space):

covers_four   - the restaurant's covers for four, a rose-shaded lamp of cut crystal among white roses
covers_two    - the same for two, one before and one behind

Hung from a deckhead, its pivot there:

bowl_light    - 0.67 wide, 0.35 down: a bowl of cut glass under a plaster rose
tulip_cluster - 0.84 wide, 0.31 down: twelve tulip shades on brass arms, the smoking room's
holder_light  - 0.19 wide, 0.22 down: a bare frosted bulb in a china holder

On a wall's face, its pivot the middle of its glass:

casement      - 0.8 x 1.36 of glass in an architrave under a moulded head, in small panes
casement_curtains - over the casement: two curtains tied back under a pelmet
arched_casement - 0.8 wide, 1.5 to its crown: small panes under a fanlight, in an arched architrave
leaded_casement - the same frame about leaded glass: the reception room's and the saloon's
stained_casement - the same frame about stained glass, a barque in an oval: the smoking room's
stained_landfall - the same, a lighthouse in its oval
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
    clear,
    cushion,
    cylinder,
    faced,
    fielded,
    join,
    lathe,
    leaf,
    loft,
    loop,
    mesh,
    moulded,
    move,
    on_top,
    part,
    prism,
    side_prism,
    slab,
    spline,
    stage,
    swept,
    tapered,
    triangles,
    tube,
    turned,
)

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(REPO, "art", "models", "salons", "salons.blend")

# How far apart the parts stand in the file, to be seen side by side.
SPACING = 2.6


def eased(points, girths, steps=2, sides=10, flat=1.0):
    """A round bar drawn smooth through its points, its radius eased between those given."""
    line = spline([(*point, girth) for point, girth in zip(points, girths)], steps)
    return swept([tuple(at)[:3] for at in line], [at[3] for at in line], sides, flat)


def cabriole(at, out, high, stout=1.0, carved=True):
    """A cabriole leg down from (x, y, high): its knee swells the way out, its ankle draws in, its toe
    turns out in a scroll on a small pad, a leaf carved on its knee."""
    way = Vector((out[0], out[1], 0.0)).normalized()
    foot = Vector((at[0], at[1], 0.0))
    bows = (
        (0.000, 1.00, 0.030),
        (0.016, 0.90, 0.034),
        (0.021, 0.76, 0.030),
        (0.012, 0.54, 0.0205),
        (-0.003, 0.31, 0.0145),
        (-0.006, 0.17, 0.0128),
        (0.004, 0.075, 0.0150),
        (0.019, 0.045, 0.0125),
    )
    points = [foot + way * bow * stout + Vector((0.0, 0.0, high * up)) for bow, up, _ in bows]
    points[-1].z, points[-2].z = 0.021, max(0.034, points[-2].z)
    made = [eased(points, [girth * stout for _, _, girth in bows])]
    toe = foot + way * 0.022 * stout
    pad = [(0.0, 0.0), (0.017, 0.0), (0.020, 0.004), (0.020, 0.010), (0.0165, 0.0165), (0.0, 0.020)]
    made.append(move(lathe([(r * stout, z) for r, z in pad], 12), toe))
    if carved:
        knee = [
            foot + way * (bow * stout + girth * stout * 0.94) + Vector((0.0, 0.0, high * up))
            for bow, up, girth in (
                (0.006, 0.97, 0.031),
                (0.019, 0.86, 0.033),
                (0.020, 0.72, 0.029),
                (0.014, 0.58, 0.0225),
                (0.007, 0.47, 0.019),
            )
        ]
        wides = [0.004, 0.019, 0.017, 0.009, 0.0015]
        made.append(leaf(knee, [w * stout for w in wides], way, 0.0045 * stout, -0.35))
    return join(*made)


def shell(at, size, out=(0.0, -1.0, 0.0)):
    """A carved scallop on an apron: seven ribs fanned up from its foot, a bead under them."""
    ribs = []
    for index in range(7):
        turn_ = math.radians(-66.0 + 22.0 * index)
        reach = size * (1.0 - 0.18 * abs(index - 3) / 3.0)
        tip = Vector((math.sin(turn_) * reach, 0.0, math.cos(turn_) * reach))
        line = [
            Vector(at)
            + tip * t
            + Vector(out) * (0.004 + 0.010 * math.sin(math.pi * t)) * size / 0.05
            for t in (0.0, 0.35, 0.7, 1.0)
        ]
        ribs.append(swept(line, [size * g for g in (0.05, 0.10, 0.13, 0.06)], 6))
    bead = lathe([(0.0, 0.0), (0.24, 0.0), (0.2, 0.12), (0.0, 0.18)], 10, "-Y")
    ribs.append(move(bead, matrix=Matrix.Translation(at) @ Matrix.Scale(size, 4)))
    return join(*ribs)


def apron(x0, x1, y, high, deep, sag, thick=0.022, steps=14):
    """A front rail seen from -Y, its lower edge in a serpentine that sags to the middle."""
    middle, half = (x0 + x1) / 2, (x1 - x0) / 2
    under = []
    for index in range(steps + 1):
        u = -1.0 + 2.0 * index / steps
        dip = deep * (0.62 + 0.38 * abs(u) ** 2.4) + sag * math.exp(-((u / 0.24) ** 2))
        under.append((middle + half * u, high - dip))
    outline = [(x1, high), (x0, high), *under]
    made = prism(outline, thick, "-Y", 0.004, 1)
    return move(made, (0.0, y, 0.0))


# A tub's plan, its stuffing's middle line from its right front round its back to its left.
TUB = [(0.330, -0.330), (0.338, -0.14), (0.330, 0.06), (0.272, 0.236), (0.150, 0.318), (0.0, 0.338)]


def tub_line(steps=3):
    whole = TUB + [(-x, y) for x, y in reversed(TUB[:-1])]
    return [
        Vector((x, y, 0.0))
        for x, y in (tuple(p)[:2] for p in spline([(*p, 0.0) for p in whole], steps))
    ]


def outward_of(line, index):
    ahead = line[min(index + 1, len(line) - 1)] - line[max(index - 1, 0)]
    return Vector((ahead.y, -ahead.x, 0.0)).normalized()


def tub_wall(line, top, foot, thick, flare):
    """A stuffed wall along a plan: rolled over at its top, its two ends rounded off."""
    rows = []
    for index, at in enumerate(line):
        out, head = outward_of(line, index), top(at)
        section = [
            (thick, foot),
            (thick + 0.001, foot + 0.10),
            (thick + 0.45 * flare, head - 0.12),
            (thick + 0.85 * flare, head - 0.048),
            (thick + flare, head - 0.026),
            (thick + 0.88 * flare, head - 0.007),
            (0.5 * thick + 0.5 * flare, head),
            (-0.35 * thick, head - 0.006),
            (-0.86 * thick, head - 0.024),
            (-thick, head - 0.058),
            (-1.12 * thick, head - 0.15),
            (-1.02 * thick, foot + 0.10),
            (-thick, foot),
        ]
        rows.append([at + out * o + Vector((0.0, 0.0, z)) for o, z in section])

    def ended(row, way):
        """The wall's end stuffed round: its section drawn in as it runs on."""
        middle = sum(row, Vector()) / len(row)
        made = []
        for on, keep in ((0.013, 0.975), (0.024, 0.90), (0.031, 0.76), (0.034, 0.55)):
            made.append([middle + (point - middle) * keep + way * on for point in row])
        return made

    first = ended(rows[0], Vector((0.0, -1.0, 0.0)))
    last = ended(rows[-1], Vector((0.0, -1.0, 0.0)))
    return loft([*reversed(first), *rows, *last])


def pad(outline, middle, profile):
    """A stuffed seat on a plan drawn in toward its middle: the profile's (scale, height) points."""
    rows = [
        [(middle[0] + (x - middle[0]) * s, middle[1] + (y - middle[1]) * s, z) for x, y in outline]
        for s, z in profile
    ]
    return loft(rows)


SEAT = (
    (0.95, 0.335),
    (0.99, 0.348),
    (1.0, 0.376),
    (0.994, 0.408),
    (0.968, 0.432),
    (0.90, 0.446),
    (0.72, 0.457),
    (0.45, 0.463),
    (0.18, 0.465),
)


def tub_chair(at):
    owner = part("tub_chair", at)
    line = tub_line()

    def top(place):
        behind = max(0.0, (place.y + 0.33) / 0.668)
        return 0.635 + 0.195 * behind**1.55

    cloth = [tub_wall(line, top, 0.292, 0.029, 0.030)]
    inner = [at_ - outward_of(line, index) * 0.029 for index, at_ in enumerate(line)]
    front = [
        (-0.292, -0.352),
        (-0.19, -0.376),
        (-0.065, -0.388),
        (0.065, -0.388),
        (0.19, -0.376),
        (0.292, -0.352),
    ]
    outline = [(p.x, p.y) for p in inner] + front
    cloth.append(pad(outline, (0.0, -0.03), SEAT))
    piping = [(0.0 + x * 1.004, -0.03 + (y + 0.03) * 1.004, 0.392) for x, y in outline]
    cloth.append(tube(piping, 0.0048, 6, closed=True))
    # The stuffing drawn down to the rail in front, under the cushion.
    cloth.append(slab(-0.31, 0.31, -0.352, -0.30, 0.292, 0.345, 0.008, 2))
    mesh(owner, "Brocade", join(*cloth), 60.0)

    wood = [apron(-0.325, 0.325, -0.352, 0.302, 0.036, 0.022)]
    rail = []
    for index, at_ in enumerate(line):
        out = outward_of(line, index)
        section = [
            (0.034, 0.262),
            (0.037, 0.270),
            (0.037, 0.290),
            (0.030, 0.300),
            (-0.012, 0.300),
            (-0.012, 0.262),
        ]
        rail.append([at_ + out * o + Vector((0.0, 0.0, z)) for o, z in section])
    wood.append(loft(rail))
    wood.append(shell((0.0, -0.364, 0.252), 0.036))
    for x, y, out in (
        (0.318, -0.330, (0.7, -0.8)),
        (-0.318, -0.330, (-0.7, -0.8)),
        (0.232, 0.262, (0.6, 0.8)),
        (-0.232, 0.262, (-0.6, 0.8)),
    ):
        wood.append(cabriole((x, y), out, 0.284))
    mesh(owner, "Wood", join(*wood), 45.0)
    return owner


def rolled_arm(sign, inner, z0, front, back, seat, radius=0.080, high=0.645):
    """A sofa's arm: up from its seat, rolled over outward and curled in under itself, stuffed at its front."""
    centre = (inner + 1.15 * radius, high - radius)
    section = [(inner, z0), (inner - 0.004, seat), (inner - 0.002, high - 1.8 * radius)]
    for step in range(11):
        turn_ = math.radians(176.0 - 24.5 * step)
        section.append((centre[0] + radius * math.cos(turn_), centre[1] + radius * math.sin(turn_)))
    out = 1.3 * radius
    section += [
        (inner + 0.9 * out, high - 2.4 * radius),
        (inner + 0.94 * out, 0.34),
        (inner + out, z0),
    ]
    middle = (sum(x for x, _ in section) / len(section), sum(z for _, z in section) / len(section))
    rows = []
    for y, keep in (
        (back, 1.0),
        (0.0, 1.0),
        (front + 0.03, 1.0),
        (front + 0.012, 0.985),
        (front + 0.003, 0.95),
        (front, 0.88),
    ):
        rows.append(
            [
                (sign * (middle[0] + (x - middle[0]) * keep), y, middle[1] + (z - middle[1]) * keep)
                for x, z in section
            ]
        )
    return loft(rows), (sign * centre[0], front, centre[1]), radius


def pillow(size, thick, place):
    """A loose square cushion, piped round its seam, drawn in at its corners."""
    count, rows = 9, []
    for side in (1.0, -1.0):
        sheet = []
        for j in range(count):
            line = []
            for i in range(count):
                u, v = -1.0 + 2.0 * i / (count - 1), -1.0 + 2.0 * j / (count - 1)
                draw = 1.0 - 0.075 * (1.0 - v * v) * abs(u) ** 6
                drawn = 1.0 - 0.075 * (1.0 - u * u) * abs(v) ** 6
                puff = ((1.0 - u**4) * (1.0 - v**4)) ** 0.55
                line.append((size / 2 * u * draw, size / 2 * v * drawn, side * thick / 2 * puff))
            sheet.append(line)
        rows.append(sheet)
    bm = bmesh.new()
    for sheet in rows:
        grid = [[bm.verts.new(point) for point in line] for line in sheet]
        for j in range(count - 1):
            for i in range(count - 1):
                bm.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return move(bm, matrix=place)


def lounge_settee(at):
    owner = part("lounge_settee", at)
    inner = 0.80
    cloth, wood = [], []
    # The back, its face leaning from the seat to a roll thrown over behind.
    outline = [(0.215, 0.165), (0.205, 0.44), (0.228, 0.62), (0.246, 0.735)]
    for step in range(10):
        turn_ = math.radians(168.0 - 26.0 * step)
        outline.append((0.314 + 0.068 * math.cos(turn_), 0.812 + 0.068 * math.sin(turn_)))
    outline += [(0.322, 0.70), (0.338, 0.45), (0.345, 0.165)]
    cloth.append(side_prism(outline, 2 * 0.906, 0.0, 0.012))
    cloth.append(slab(-0.905, 0.905, -0.352, 0.24, 0.165, 0.352, 0.02, 2))
    # Three cushions on the seat.
    wide = 2 * (inner - 0.006) / 3
    for index in range(3):
        x0 = -inner + 0.006 + index * wide + 0.002
        cloth.append(
            cushion(x0, x0 + wide - 0.004, -0.385, 0.205, 0.340, 0.466, 0.018, 0.036, 0.05, 0.0052)
        )
    for sign in (-1, 1):
        arm, middle, radius = rolled_arm(sign, inner, 0.165, -0.366, 0.30, 0.40)
        cloth.append(arm)
        ring = [
            (
                middle[0] + (radius - 0.006) * math.cos(a),
                middle[1] + 0.004,
                middle[2] + (radius - 0.006) * math.sin(a),
            )
            for a in (2 * math.pi * k / 24 for k in range(24))
        ]
        cloth.append(tube(ring, 0.0048, 6, closed=True))
        button = [(0.0, -0.004), (0.017, 0.0), (0.014, 0.006), (0.0, 0.010)]
        cloth.append(move(lathe(button, 12, "-Y"), middle))
    mesh(owner, "Brocade", join(*cloth), 60.0)
    pillows = []
    for sign, lean, spun in ((-1, 0.98, 0.16), (1, 0.98, -0.14)):
        place = (
            Matrix.Translation((sign * 0.585, 0.098, 0.652))
            @ Matrix.Rotation(sign * 0.42, 4, "Z")
            @ Matrix.Rotation(lean + 0.18, 4, "X")
            @ Matrix.Rotation(spun, 4, "Z")
        )
        pillows.append(pillow(0.40, 0.15, place))
    mesh(owner, "Baize", join(*pillows), 60.0)
    rail = [
        (0.010, 0.0),
        (0.0, 0.006),
        (0.0, 0.020),
        (0.006, 0.026),
        (0.006, 0.034),
        (0.014, 0.040),
    ]
    wood.append(on_top(-0.925, 0.925, -0.372, 0.352, rail, 0.135, 0.01, filled=True))
    wood.append(slab(-0.91, 0.91, -0.36, 0.34, 0.130, 0.140, 0.0))
    wood.append(apron(-0.88, 0.88, -0.360, 0.140, 0.020, 0.022, 0.020, 18))
    wood.append(shell((0.0, -0.371, 0.104), 0.034))
    for x, y, out in (
        (0.875, -0.325, (0.6, -0.8)),
        (-0.875, -0.325, (-0.6, -0.8)),
        (0.875, 0.300, (0.6, 0.8)),
        (-0.875, 0.300, (-0.6, 0.8)),
        (0.0, 0.300, (0.0, 1.0)),
        (0.30, -0.335, (0.0, -1.0)),
        (-0.30, -0.335, (0.0, -1.0)),
    ):
        wood.append(cabriole((x, y), out, 0.142, 0.95, carved=y < 0.0))
    mesh(owner, "Wood", join(*wood), 45.0)
    return owner


def bowed(half, bow, corner, steps=8):
    """A square plan whose sides bow out to their middles, its corners cut round."""
    side = []
    for index in range(steps + 1):
        u = -1.0 + 2.0 * index / steps
        side.append(((half - corner) * u, -(half - bow) - bow * (1.0 - u * u)))
    points = []
    for quarter in range(4):
        turn_ = math.pi / 2 * quarter
        c, s = math.cos(turn_), math.sin(turn_)
        points += [(x * c - y * s, x * s + y * c) for x, y in side]
    return points


def lounge_table(at):
    owner = part("lounge_table", at)
    plan = bowed(0.35, 0.030, 0.045)
    top = [
        (0.950, 0.656),
        (0.985, 0.660),
        (1.000, 0.669),
        (1.000, 0.680),
        (0.986, 0.687),
        (0.982, 0.695),
        (0.968, 0.700),
        (0.950, 0.6985),
        (0.938, 0.6925),
        (0.915, 0.6915),
    ]
    wood = [pad(plan, (0.0, 0.0), top)]
    for quarter in range(4):
        rail = apron(-0.235, 0.235, -0.268, 0.660, 0.052, 0.026, 0.020, 14)
        rail = join(rail, shell((0.0, -0.278, 0.590), 0.040))
        wood.append(move(rail, matrix=Matrix.Rotation(math.pi / 2 * quarter, 4, "Z")))
    for sx in (-1, 1):
        for sy in (-1, 1):
            wood.append(cabriole((sx * 0.262, sy * 0.262), (sx, sy), 0.660, 1.18))
    mesh(owner, "Wood", join(*wood), 45.0)
    return owner


def studded(points, step=0.034):
    """A line of brass nails, one every step along it, each looking the way given with its place."""
    heads, run = [], 0.0
    for (here, out), (there, _) in zip(points, points[1:]):
        here, there = Vector(here), Vector(there)
        length = (there - here).length
        while run < length:
            turned_to = Vector((0.0, 0.0, 1.0)).rotation_difference(Vector(out).normalized())
            nail = lathe([(0.0062, 0.0), (0.0050, 0.0028), (0.0, 0.0042)], 6)
            place = (
                Matrix.Translation(here.lerp(there, run / length)) @ turned_to.to_matrix().to_4x4()
            )
            heads.append(move(nail, matrix=place))
            run += step
        run -= length
    return join(*heads)


def standing(outline, middle, profile, y, z, lean):
    """A pad stood up to look toward -Y: its plan's (across, up) points, its height out of the plane at y,
    leant back by an angle about its foot at z."""
    made = pad(outline, middle, profile)
    place = (
        Matrix.Translation((0.0, y, z))
        @ Matrix.Rotation(-lean, 4, "X")
        @ Matrix.Rotation(math.pi / 2, 4, "X")
    )
    return move(made, matrix=place)


STUFFED = (
    (0.985, 0.0),
    (1.0, 0.022),
    (0.992, 0.048),
    (0.955, 0.068),
    (0.86, 0.081),
    (0.62, 0.091),
    (0.3, 0.096),
)


def wing_chair(at):
    owner = part("wing_chair", at)
    # Each side in one sweep: the arm's front, its top, up the wing's hollow and over its ear.
    edge = [
        (-0.318, 0.190),
        (-0.324, 0.33),
        (-0.330, 0.47),
        (-0.300, 0.578),
        (-0.160, 0.604),
        (-0.046, 0.648),
        (-0.012, 0.748),
        (-0.052, 0.870),
        (-0.040, 0.985),
        (0.050, 1.048),
        (0.190, 1.066),
        (0.318, 1.058),
    ]
    line = [tuple(p)[:2] for p in spline([(y, z, 0.0) for y, z in edge], 3)]
    leather, brass, wood = [], [], []
    for sign in (-1, 1):
        outline = [(-0.318, 0.165), *line, (0.362, 1.040), (0.352, 0.60), (0.345, 0.165)]
        leather.append(side_prism(outline, 0.058, sign * 0.334, 0.008))
        girths = [
            0.036 if z < 0.66 else 0.036 - 0.008 * min(1.0, (z - 0.66) / 0.2) for _, z in line
        ]
        leather.append(swept([(sign * 0.340, y, z - 0.010) for y, z in line], girths, 10))
        leather.append(
            move(
                lathe([(0.0, 0.0), (0.035, 0.0), (0.0, 0.030)], 10, "-Z"),
                (sign * 0.340, -0.318, 0.182),
            )
        )
        brass.append(
            studded(
                [
                    ((sign * 0.3635, -0.300, 0.184), (sign, 0.0, 0.0)),
                    ((sign * 0.3635, 0.330, 0.184), (sign, 0, 0)),
                ]
            )
        )
    outline = [
        (0.225, 0.165),
        (0.236, 0.44),
        (0.262, 0.80),
        (0.284, 1.030),
        (0.302, 1.072),
        (0.336, 1.082),
        (0.366, 1.058),
        (0.354, 0.60),
        (0.345, 0.165),
    ]
    leather.append(side_prism(outline, 2 * 0.312, 0.0, 0.010))
    back = loop(-0.296, 0.296, 0.0, 0.615, 0.06, 4)
    leather.append(standing(back, (0.0, 0.33), STUFFED, 0.243, 0.440, 0.085))
    leather.append(slab(-0.312, 0.312, -0.330, 0.26, 0.165, 0.350, 0.012, 2))
    leather.append(cushion(-0.298, 0.298, -0.372, 0.205, 0.335, 0.468, 0.020, 0.040, 0.05, 0.0050))
    brass.append(
        studded(
            [((-0.300, -0.3305, 0.184), (0.0, -1.0, 0.0)), ((0.300, -0.3305, 0.184), (0, -1, 0))]
        )
    )
    mesh(owner, "Leather", join(*leather), 60.0)
    for x in (-0.318, 0.318):
        wood.append(cabriole((x, -0.295), (x, -0.30), 0.172, 0.98))
        wood.append(raked(x * 0.94, 0.300, 0.172))
    mesh(owner, "Wood", join(*wood), 45.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def raked(x, y, high):
    """A square back leg raked out behind."""
    rows = []
    for z, off, half in ((0.0, 0.050, 0.014), (0.05, 0.038, 0.0155), (high, 0.0, 0.021)):
        rows.append([(x + a, y + off + b, z) for a, b in loop(-half, half, -half, half, 0.003, 1)])
    return loft(rows)


def club_chair(at):
    owner = part("club_chair", at)
    inner, radius = 0.262, 0.058
    leather, brass, wood = [], [], []
    # The back leant well off its seat and thrown over behind in one fat roll.
    outline = [(0.185, 0.165), (0.170, 0.44), (0.205, 0.62), (0.232, 0.725)]
    for step in range(10):
        turn_ = math.radians(166.0 - 27.0 * step)
        outline.append((0.312 + 0.076 * math.cos(turn_), 0.782 + 0.076 * math.sin(turn_)))
    outline += [(0.318, 0.655), (0.330, 0.45), (0.338, 0.165)]
    leather.append(side_prism(outline, 2 * 0.334, 0.0, 0.014))
    leather.append(slab(-0.325, 0.325, -0.335, 0.24, 0.165, 0.350, 0.014, 2))
    leather.append(
        cushion(
            -inner + 0.004, inner - 0.004, -0.382, 0.190, 0.335, 0.470, 0.024, 0.042, 0.05, 0.0050
        )
    )
    for sign in (-1, 1):
        arm, middle, _ = rolled_arm(sign, inner, 0.165, -0.352, 0.285, 0.40, radius, 0.612)
        leather.append(arm)
        ring = [
            (
                (
                    middle[0] + (radius - 0.010) * math.cos(a),
                    middle[1] - 0.0005,
                    middle[2] + (radius - 0.010) * math.sin(a),
                ),
                (0.0, -1.0, 0.0),
            )
            for a in (math.radians(-40.0 + 26.0 * k) for k in range(12))
        ]
        brass.append(studded(ring, 0.026))
        brass.append(
            studded(
                [
                    ((sign * (inner + 0.010), -0.3525, 0.186), (0, -1, 0)),
                    ((sign * (inner + 0.010), -0.3525, 0.47), (0, -1, 0)),
                ],
                0.03,
            )
        )
    brass.append(
        studded([((-0.255, -0.3355, 0.186), (0, -1, 0)), ((0.255, -0.3355, 0.186), (0, -1, 0))])
    )
    mesh(owner, "Leather", join(*leather), 60.0)
    for x in (-0.292, 0.292):
        for y in (-0.300, 0.290):
            wood.append(tapered(x, y, 0.034, 0.170, 0.017, 0.026))
            brass.append(move(cylinder(0.016, 0.014, 12, "X", 0.003, -0.007), (x, y, 0.016)))
            brass.append(move(cylinder(0.0195, 0.022, 12, "Z", 0.003), (x, y, 0.026)))
    mesh(owner, "Wood", join(*wood), 45.0)
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def clipped(half, cut):
    """A square plan with its corners cut across."""
    k = half - cut
    return [
        (-k, -half),
        (k, -half),
        (half, -k),
        (half, k),
        (k, half),
        (-k, half),
        (-half, k),
        (-half, -k),
    ]


def pedestal_table(at):
    owner = part("pedestal_table", at)
    top = [
        (0.955, 0.704),
        (0.985, 0.708),
        (1.0, 0.716),
        (1.0, 0.727),
        (0.990, 0.733),
        (0.987, 0.744),
        (0.975, 0.750),
        (0.955, 0.7485),
        (0.946, 0.7385),
        (0.915, 0.7375),
    ]
    plan = clipped(0.45, 0.075)
    wood = [pad(plan, (0.0, 0.0), top)]
    wood.append(slab(-0.30, 0.30, -0.030, 0.030, 0.672, 0.706, 0.006))
    wood.append(slab(-0.030, 0.030, -0.30, 0.30, 0.672, 0.706, 0.006))
    pillar = [
        (0.092, 0.700),
        (0.095, 0.680),
        (0.060, 0.662),
        (0.040, 0.640),
        (0.036, 0.615),
        (0.047, 0.598),
        (0.041, 0.580),
        (0.055, 0.545),
        (0.070, 0.498),
        (0.064, 0.452),
        (0.043, 0.412),
        (0.039, 0.392),
        (0.056, 0.376),
        (0.056, 0.362),
        (0.046, 0.350),
        (0.060, 0.318),
        (0.063, 0.270),
        (0.046, 0.232),
        (0.020, 0.216),
    ]
    wood.append(turned(pillar, 20, 2))
    # The bulb's leaves, standing round it.
    for index in range(8):
        turn_ = 2 * math.pi * index / 8
        way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
        spine = [
            way * r + Vector((0.0, 0.0, z))
            for r, z in (
                (0.044, 0.420),
                (0.066, 0.455),
                (0.073, 0.498),
                (0.066, 0.532),
                (0.064, 0.552),
            )
        ]
        wood.append(leaf(spine, [0.010, 0.020, 0.022, 0.014, 0.002], way, 0.004, -0.2))
    for quarter in range(4):
        turn_ = math.pi / 4 + math.pi / 2 * quarter
        way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
        up = Vector((0.0, 0.0, 1.0))
        run = [
            (0.040, 0.300, 0.034),
            (0.100, 0.312, 0.037),
            (0.166, 0.262, 0.033),
            (0.214, 0.170, 0.026),
            (0.258, 0.092, 0.021),
            (0.312, 0.052, 0.021),
        ]
        wood.append(
            eased([way * r + up * z for r, z, _ in run], [g for _, _, g in run], 3, 10, 0.86)
        )
        spine = [
            way * r + up * z
            for r, z in ((0.080, 0.350), (0.130, 0.336), (0.185, 0.262), (0.222, 0.186))
        ]
        wood.append(leaf(spine, [0.010, 0.025, 0.018, 0.003], way + up * 0.8, 0.006, -0.3))
        # A lion's paw: four toes over a block.
        side = Vector((-way.y, way.x, 0.0))
        for toe in (-1.5, -0.5, 0.5, 1.5):
            line = [
                way * 0.296 + side * toe * 0.011 + up * 0.052,
                way * 0.330 + side * toe * 0.0155 + up * 0.050,
                way * 0.352 + side * toe * 0.0165 + up * 0.030,
                way * 0.358 + side * toe * 0.0165 + up * 0.012,
            ]
            wood.append(eased(line, [0.012, 0.0125, 0.0115, 0.008], 2, 7))
        pad_ = move(
            lathe([(0.0, 0.0), (0.032, 0.0), (0.034, 0.005), (0.031, 0.014), (0.0, 0.016)], 14),
            way * 0.330,
        )
        wood.append(pad_)
    mesh(owner, "Wood", join(*wood), 45.0)
    field = [(x * 0.92, y * 0.92) for x, y in plan]
    mesh(
        owner,
        "Baize",
        loft([[(x, y, 0.734) for x, y in field], [(x, y, 0.7388) for x, y in field]]),
        40.0,
    )
    return owner


def salon_chair(at):
    owner = part("salon_chair", at)
    wood, cloth = [], []
    for sign in (-1, 1):
        post = [
            (sign * 0.236, 0.372, 0.0),
            (sign * 0.246, 0.318, 0.20),
            (sign * 0.250, 0.292, 0.42),
            (sign * 0.262, 0.318, 0.68),
            (sign * 0.250, 0.358, 0.885),
        ]
        wood.append(eased(post, [0.0165, 0.0190, 0.0215, 0.0185, 0.0165], 3, 10))
        wood.append(cabriole((sign * 0.284, -0.318), (sign * 0.6, -0.8), 0.402, 1.0))
        arm = [
            (sign * 0.260, 0.306, 0.655),
            (sign * 0.300, 0.190, 0.668),
            (sign * 0.330, 0.020, 0.660),
            (sign * 0.334, -0.140, 0.640),
            (sign * 0.326, -0.216, 0.612),
        ]
        wood.append(eased(arm, [0.0150, 0.0165, 0.0180, 0.0200, 0.0165], 3, 10))
        scroll = lathe(
            [(0.0, -0.020), (0.020, -0.019), (0.0245, 0.0), (0.020, 0.019), (0.0, 0.020)], 14, "X"
        )
        wood.append(move(scroll, (sign * 0.326, -0.222, 0.600)))
        prop = [
            (sign * 0.292, -0.190, 0.392),
            (sign * 0.312, -0.118, 0.460),
            (sign * 0.326, -0.112, 0.550),
            (sign * 0.330, -0.150, 0.632),
        ]
        wood.append(eased(prop, [0.0200, 0.0175, 0.0150, 0.0160], 3, 10))
        wood.append(
            move(slab(-0.011, 0.011, -0.318, 0.292, 0.345, 0.405, 0.004), (sign * 0.272, 0.0, 0.0))
        )
        rest = [
            (sign * 0.304, 0.170, 0.678),
            (sign * 0.324, 0.060, 0.682),
            (sign * 0.332, -0.050, 0.676),
            (sign * 0.334, -0.130, 0.662),
        ]
        cloth.append(eased(rest, [0.012, 0.0215, 0.0215, 0.012], 3, 8))
    crest = [
        (-0.252, 0.356, 0.880),
        (-0.205, 0.362, 0.928),
        (-0.105, 0.366, 0.926),
        (0.0, 0.369, 0.946),
        (0.105, 0.366, 0.926),
        (0.205, 0.362, 0.928),
        (0.252, 0.356, 0.880),
    ]
    wood.append(eased(crest, [0.0165, 0.0180, 0.0165, 0.0200, 0.0165, 0.0180, 0.0165], 3, 10))
    wood.append(shell((0.0, 0.352, 0.932), 0.030))
    wood.append(
        eased(
            [(-0.252, 0.297, 0.505), (0.0, 0.302, 0.500), (0.252, 0.297, 0.505)],
            [0.013, 0.015, 0.013],
            3,
            8,
        )
    )
    wood.append(apron(-0.276, 0.276, -0.330, 0.405, 0.052, 0.022))
    wood.append(shell((0.0, -0.342, 0.342), 0.032))
    wood.append(slab(-0.245, 0.245, 0.285, 0.307, 0.345, 0.405, 0.004))
    mesh(owner, "Wood", join(*wood), 45.0)
    outline = loop(-0.232, 0.232, 0.0, 0.385, 0.075, 4)
    cloth.append(
        standing(outline, (0.0, 0.2), [(s, 0.62 * h) for s, h in STUFFED], 0.312, 0.520, 0.150)
    )
    behind = standing(outline, (0.0, 0.2), [(s, 0.24 * h) for s, h in STUFFED], 0.0, 0.0, 0.0)
    place = (
        Matrix.Translation((0.0, 0.312, 0.520))
        @ Matrix.Rotation(-0.150, 4, "X")
        @ Matrix.Rotation(math.pi, 4, "Z")
    )
    cloth.append(move(behind, matrix=place))
    seat = [
        (-0.248, 0.268),
        (-0.268, 0.0),
        (-0.292, -0.318),
        (-0.270, -0.345),
        (-0.140, -0.362),
        (0.0, -0.367),
        (0.140, -0.362),
        (0.270, -0.345),
        (0.292, -0.318),
        (0.268, 0.0),
        (0.248, 0.268),
        (0.0, 0.275),
    ]
    rise = [
        (0.97, 0.396),
        (1.0, 0.408),
        (0.996, 0.426),
        (0.968, 0.442),
        (0.90, 0.453),
        (0.70, 0.463),
        (0.42, 0.468),
        (0.16, 0.470),
    ]
    cloth.append(pad(seat, (0.0, -0.04), rise))
    mesh(owner, "Brocade", join(*cloth), 60.0)
    return owner


def woven(point, along, canes, wrap=False):
    """A sheet of basketwork: point(a, b) gives its middle and its outward way over 0 to 1, its canes
    one over another, each before a stake and behind the next, its two faces and its edges closed."""
    sheets = []
    for hand in (1.0, -1.0):
        rows = []
        for row in range(2 * canes + 1):
            line = []
            for column in range(along + (0 if wrap else 1)):
                place, out = point(column / along, row / (2 * canes))
                over = hand if (column // 2 + row // 2) % 2 else -hand
                proud = 0.0075 + 0.0030 * over if row % 2 else 0.0030
                line.append(Vector(place) + Vector(out) * hand * proud)
            rows.append(line)
        sheets.append(rows)
    outer, inner = sheets
    return loft([*outer, *reversed(inner), outer[0]], first=False, last=False, closed=wrap)


def ringed_leg(points, girth):
    """A leg of cane, bound round at its foot and its head."""
    leg = [eased(points, [girth] * len(points), 2, 8)]
    for share in (0.06, 0.12, 0.86):
        spot = (
            Vector(points[-1]).lerp(Vector(points[-2]), share * 2.0)
            if share < 0.5
            else Vector(points[0]).lerp(Vector(points[1]), (1.0 - share) * 2.0)
        )
        leg.append(
            move(
                lathe(
                    [
                        (0.0, -0.007),
                        (girth * 1.22, -0.006),
                        (girth * 1.36, 0.0),
                        (girth * 1.22, 0.006),
                        (0.0, 0.007),
                    ],
                    8,
                ),
                spot,
            )
        )
    return join(*leg)


def cane_seat(owner, plan, top, legs, along, pads):
    """A seat of woven cane on legs: its wall round its plan from its right front to its left, two darker
    bands round it, a rolled rim, an open arch of cane between its legs, cushions on it."""
    whole = plan + [(-x, y) for x, y in reversed(plan[:-1])]
    line = [
        Vector((x, y, 0.0))
        for x, y in (tuple(q)[:2] for q in spline([(*q, 0.0) for q in whole], 4))
    ]
    count = len(line) - 1

    def plan_at(a):
        spot = a * count
        index = min(int(spot), count - 1)
        here = line[index].lerp(line[index + 1], spot - index)
        return here, outward_of(line, index).lerp(
            outward_of(line, index + 1), spot - index
        ).normalized()

    foot = 0.285

    def wall(a, b):
        here, out = plan_at(a)
        head = top(here)
        flare = 0.004 + 0.030 * b**1.6
        return here + out * flare + Vector((0.0, 0.0, foot + (head - foot) * b)), out

    def strip(low, high):
        return lambda a, b: wall(a, low + (high - low) * b)

    canes = [woven(strip(0.0, 0.36), along, 5), woven(strip(0.50, 1.0), along, 7)]
    dark = [woven(strip(0.36, 0.50), along, 2)]
    # The front below its seat, woven too.
    x0, y0 = line[0].x, line[0].y

    def front(a, b):
        x = -x0 + 2.0 * x0 * a
        return Vector((x, y0 - 0.012 - 0.030 * (1.0 - (x / x0) ** 2), 0.285 + 0.105 * b)), Vector(
            (0.0, -1.0, 0.0)
        )

    canes.append(woven(front, max(16, along // 3), 4))
    rim = [wall(k / (2 * count), 1.0)[0] for k in range(2 * count + 1)]
    down = [Vector((end.x * 0.985, y0 - 0.006, 0.300)) for end in (rim[0], rim[-1])]
    canes.append(tube([down[0], *rim, down[1]], 0.0185, 8))
    # The wound edge's binding, a darker turn every few inches of it.
    for k in range(3, len(rim) - 1, 6):
        ahead = (rim[k + 1] - rim[k - 1]).normalized()
        spun = Vector((0.0, 0.0, 1.0)).rotation_difference(ahead).to_matrix().to_4x4()
        bind = lathe(
            [(0.0, -0.006), (0.0196, -0.0055), (0.0208, 0.0), (0.0196, 0.0055), (0.0, 0.006)], 8
        )
        dark.append(move(bind, matrix=Matrix.Translation(rim[k]) @ spun))
    sill = [front(k / 16, 1.0)[0] for k in range(17)]
    dark.append(tube(sill, 0.012, 7))
    hoop = [
        plan_at(k / (2 * count))[0] + plan_at(k / (2 * count))[1] * 0.004
        for k in range(2 * count + 1)
    ]
    for z in (0.286, 0.276):
        dark.append(tube([(at_.x, at_.y, z) for at_ in hoop], 0.0085, 6))
        dark.append(
            tube(
                [(at_.x, at_.y, z) for at_ in (front(k / 16, 0.0)[0] for k in range(17))], 0.0085, 6
            )
        )
    for x, y, out in legs:
        way = Vector((out[0], out[1], 0.0)).normalized()
        run = [
            Vector((x, y, 0.36)),
            Vector((x, y, 0.24)) + way * 0.004,
            Vector((x, y, 0.12)) + way * 0.018,
            Vector((x, y, 0.0)) + way * 0.040,
        ]
        canes.append(ringed_leg(run, 0.0175))
    # Between each two legs a double arch of cane under the wall.
    for (ax, ay, _), (bx, by, _) in zip(legs, legs[1:] + legs[:1]):
        a_, b_ = Vector((ax, ay, 0.0)), Vector((bx, by, 0.0))
        for drop, high, girth in ((0.110, 0.268, 0.0080), (0.165, 0.272, 0.0065)):
            arch = []
            for k in range(13):
                t_ = k / 12
                rise = 1.0 - abs(2.0 * t_ - 1.0) ** 2.6
                bulge = Vector((0.0, 0.0, 0.0))
                if ay > 0.0 and by > 0.0:
                    bulge.y = 0.040 * math.sin(math.pi * t_)
                arch.append(
                    a_.lerp(b_, t_) + bulge + Vector((0.0, 0.0, drop + (high - drop) * rise))
                )
            canes.append(tube(arch, girth, 6))
    canes.append(slab(-x0 + 0.02, x0 - 0.02, y0, 0.27, 0.383, 0.396, 0.0))
    mesh(owner, "Canvas", join(*canes), 60.0)
    mesh(owner, "Hemp", join(*dark), 60.0)
    mesh(owner, "Baize", join(*pads), 55.0)


CANE_LEGS = [
    (0.318, -0.318, (0.7, -0.7)),
    (0.262, 0.282, (0.6, 0.8)),
    (-0.262, 0.282, (-0.6, 0.8)),
    (-0.318, -0.318, (-0.7, -0.7)),
]


def cane_chair(at):
    owner = part("cane_chair", at)
    plan = [
        (0.334, -0.330),
        (0.342, -0.120),
        (0.336, 0.110),
        (0.292, 0.262),
        (0.160, 0.320),
        (0.0, 0.332),
    ]

    def top(place):
        behind = max(0.0, min(1.0, (place.y + 0.12) / 0.44))
        return 0.655 + 0.225 * (3.0 * behind**2 - 2.0 * behind**3)

    seat = [
        (-0.300, -0.340),
        (0.300, -0.340),
        (0.312, -0.10),
        (0.302, 0.12),
        (0.248, 0.245),
        (0.130, 0.290),
        (-0.130, 0.290),
        (-0.248, 0.245),
        (-0.302, 0.12),
        (-0.312, -0.10),
    ]
    outline = [tuple(q)[:2] for q in spline([(*q, 0.0) for q in seat + seat[:1]], 3)][:-1]
    rise = [
        (0.965, 0.396),
        (0.995, 0.406),
        (1.0, 0.424),
        (0.985, 0.444),
        (0.94, 0.456),
        (0.74, 0.466),
        (0.42, 0.470),
        (0.16, 0.471),
    ]
    pads = [pad(outline, (0.0, -0.02), rise)]
    cane_seat(owner, plan, top, CANE_LEGS, 52, pads)
    return owner


def cane_settee(at):
    owner = part("cane_settee", at)
    plan = [
        (0.932, -0.330),
        (0.940, -0.120),
        (0.934, 0.120),
        (0.880, 0.272),
        (0.720, 0.326),
        (0.360, 0.332),
        (0.0, 0.333),
    ]

    def top(place):
        behind = max(0.0, min(1.0, (place.y + 0.12) / 0.44))
        return (
            0.655
            + 0.215 * (3.0 * behind**2 - 2.0 * behind**3)
            + 0.012 * math.cos(math.pi * place.x / 0.95)
        )

    legs = [
        (0.915, -0.318, (0.7, -0.7)),
        (0.862, 0.292, (0.6, 0.8)),
        (0.0, 0.322, (0.0, 1.0)),
        (-0.862, 0.292, (-0.6, 0.8)),
        (-0.915, -0.318, (-0.7, -0.7)),
        (0.0, -0.350, (0.0, -1.0)),
    ]
    pads = []
    for index in range(3):
        x0 = -0.900 + index * 0.600 + 0.002
        pads.append(
            cushion(x0, x0 + 0.596, -0.352, 0.292, 0.396, 0.472, 0.016, 0.034, 0.05, 0.0048)
        )
    cane_seat(owner, plan, top, legs, 84, pads)
    return owner


def round_table(at):
    owner = part("round_table", at)
    top = [
        (0.0, 0.672),
        (0.335, 0.672),
        (0.344, 0.677),
        (0.346, 0.686),
        (0.342, 0.695),
        (0.332, 0.700),
        (0.0, 0.7005),
    ]
    mesh(owner, "White", lathe(top, 40), 40.0)

    def skirt(a, b):
        turn_ = 2 * math.pi * a
        r = 0.300 + 0.012 * b
        return (r * math.cos(turn_), r * math.sin(turn_), 0.575 + 0.092 * b), (
            math.cos(turn_),
            math.sin(turn_),
            0.0,
        )

    canes, dark = [woven(skirt, 52, 4, wrap=True)], []
    for r, z, girth in ((0.334, 0.666, 0.011), (0.304, 0.574, 0.0085), (0.206, 0.205, 0.0085)):
        dark.append(
            tube(
                [
                    (r * math.cos(a), r * math.sin(a), z)
                    for a in (2 * math.pi * k / 40 for k in range(40))
                ],
                girth,
                7,
                closed=True,
            )
        )
    for quarter in range(4):
        turn_ = math.pi / 4 + math.pi / 2 * quarter
        way, up = Vector((math.cos(turn_), math.sin(turn_), 0.0)), Vector((0.0, 0.0, 1.0))
        run = [
            way * 0.272 + up * 0.665,
            way * 0.248 + up * 0.46,
            way * 0.216 + up * 0.21,
            way * 0.262 + up * 0.0,
        ]
        canes.append(ringed_leg(run, 0.0165))
        beside = Vector((math.cos(turn_ + math.pi / 2), math.sin(turn_ + math.pi / 2), 0.0))
        arch = [
            way.lerp(beside, k / 12).normalized() * 0.258
            + up * (0.42 + 0.150 * (1.0 - abs(k / 6 - 1.0) ** 2.4))
            for k in range(13)
        ]
        canes.append(tube(arch, 0.0070, 6))
    mesh(owner, "Canvas", join(*canes), 60.0)
    mesh(owner, "Hemp", join(*dark), 60.0)
    return owner


def leaflet(foot, way, up, length, wide):
    """A palm's leaflet: a thin blade folded down its rib, drooping to its tip."""
    way, up = Vector(way).normalized(), Vector(up)
    side = way.cross(up).normalized()
    over = side.cross(way).normalized()
    bm = bmesh.new()
    front, back = [], []
    drop = Vector((0.0, 0.0, -1.0))
    for along, half, sink in ((0.0, 0.30, 0.0), (0.50, 1.0, 0.075), (1.0, 0.0, 0.34)):
        spine = Vector(foot) + way * length * along + drop * length * sink
        if half == 0.0:
            front.append([bm.verts.new(spine)])
            back.append(front[-1])
            continue
        for hold, lift in ((front, 0.0007), (back, -0.0007)):
            hold.append(
                [
                    bm.verts.new(
                        spine - side * wide * half - over * wide * half * 0.45 + over * lift
                    ),
                    bm.verts.new(spine + over * lift),
                    bm.verts.new(
                        spine + side * wide * half - over * wide * half * 0.45 + over * lift
                    ),
                ]
            )
    for rows, turned_to in ((front, False), (back, True)):
        for low, high in zip(rows, rows[1:]):
            for k in range(2):
                face = (
                    [low[k], low[k + 1], high[k + 1], high[k]]
                    if len(high) == 3
                    else [low[k], low[k + 1], high[0]]
                )
                bm.faces.new(list(reversed(face)) if turned_to else face)
    for low, high in ((0, 1), (1, 2)):
        for edge in (0, 2):
            a, b = front[low][edge], front[high][edge if len(front[high]) == 3 else 0]
            c, d = back[high][edge if len(back[high]) == 3 else 0], back[low][edge]
            ring_ = [a, b, d] if b is c else [a, b, c, d]
            bm.faces.new(ring_ if edge == 0 else list(reversed(ring_)))
    bm.faces.new([front[0][0], back[0][0], back[0][1], front[0][1]])
    bm.faces.new([front[0][1], back[0][1], back[0][2], front[0][2]])
    return bm


def palm_stand(at):
    owner = part("palm_stand", at)
    wood = []
    side = 0.205
    wood.append(
        on_top(
            -side - 0.02,
            side + 0.02,
            -side - 0.02,
            side + 0.02,
            [(0.006, 0.0), (0.0, 0.005), (0.0, 0.016), (0.008, 0.022), (0.012, 0.024)],
            0.476,
            0.0,
            filled=True,
        )
    )
    wood.append(slab(-side - 0.014, side + 0.014, -side - 0.014, side + 0.014, 0.470, 0.478, 0.0))
    leg = [
        (0.012, 0.0),
        (0.019, 0.010),
        (0.020, 0.030),
        (0.012, 0.045),
        (0.017, 0.075),
        (0.021, 0.130),
        (0.014, 0.172),
        (0.020, 0.186),
        (0.020, 0.200),
    ]
    for sx in (-1, 1):
        for sy in (-1, 1):
            spot = (sx * (side - 0.012), sy * (side - 0.012), 0.0)
            wood.append(move(turned(leg, 10, 2), spot))
            wood.append(
                slab(
                    spot[0] - 0.019,
                    spot[0] + 0.019,
                    spot[1] - 0.019,
                    spot[1] + 0.019,
                    0.198,
                    0.472,
                    0.003,
                )
            )
    # Moorish fretwork between the posts: a horseshoe arch under a lattice of turned beads.
    for quarter in range(4):
        fret = []
        span = side - 0.030
        fret.append(slab(-span, span, -0.009, 0.009, 0.440, 0.470, 0.002))
        fret.append(slab(-span, span, -0.007, 0.007, 0.356, 0.370, 0.002))
        for k in range(9):
            x = -span + 0.022 + k * (2 * span - 0.044) / 8
            spindle = [
                (0.0032, 0.368),
                (0.0075, 0.386),
                (0.0038, 0.404),
                (0.0075, 0.424),
                (0.0032, 0.442),
            ]
            fret.append(move(turned(spindle, 6, 1), (x, 0.0, 0.0)))
        outer = [(-span, 0.358), (-span, 0.198), (-0.118, 0.198)]
        for k in range(13):
            turn_ = math.radians(212.0 - 244.0 * k / 12)
            outer.append((0.0 + 0.112 * math.cos(turn_), 0.255 + 0.088 * math.sin(turn_)))
        outer += [(0.118, 0.198), (span, 0.198), (span, 0.358)]
        fret.append(prism(outer, 0.012, "-Y", 0.0))
        wood.append(
            move(
                join(*fret),
                matrix=Matrix.Rotation(math.pi / 2 * quarter, 4, "Z")
                @ Matrix.Translation((0.0, -side + 0.008, 0.0)),
            )
        )
    mesh(owner, "Wood", join(*wood), 45.0)
    pot = [
        (0.0, 0.500),
        (0.088, 0.500),
        (0.094, 0.508),
        (0.090, 0.516),
        (0.118, 0.548),
        (0.143, 0.600),
        (0.148, 0.648),
        (0.139, 0.686),
        (0.146, 0.694),
        (0.158, 0.700),
        (0.158, 0.710),
        (0.146, 0.712),
        (0.134, 0.704),
        (0.132, 0.672),
        (0.0, 0.672),
    ]
    mesh(owner, "Celadon", lathe(pot, 28), 40.0)
    soil = [(0.0, 0.670), (0.131, 0.670), (0.131, 0.676), (0.07, 0.686), (0.0, 0.690)]
    stems, blades = [lathe(soil, 16)], []
    chance = random.Random(5)
    for index in range(9):
        turn_ = 2 * math.pi * (index * 0.381966) + 0.25 * chance.random()
        way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
        tall = 1.34 - 0.046 * index + 0.06 * chance.random()
        reach = 0.27 + 0.026 * index
        run = []
        for out, up in (
            (0.03, 0.0),
            (0.10, 0.36),
            (0.30, 0.70),
            (0.62, 0.92),
            (0.86, 0.95),
            (1.06, 0.88),
        ):
            run.append(way * reach * out + Vector((0.0, 0.0, 0.68 + tall * up)))
        line = spline(run, 7)
        girths = [0.0085 * (1.0 - 0.82 * k / (len(line) - 1)) for k in range(len(line))]
        stems.append(swept(line, girths, 5))
        first = int(len(line) * 0.36)
        for k in range(first, len(line)):
            share = (k - first) / (len(line) - 1 - first)
            ahead = (line[min(k + 1, len(line) - 1)] - line[k - 1]).normalized()
            across = ahead.cross(Vector((0.0, 0.0, 1.0))).normalized()
            over = across.cross(ahead).normalized()
            length = 0.34 * math.sin(math.pi * (0.20 + 0.74 * share)) ** 0.8 + 0.03
            for hand in (-1.0, 1.0):
                for half in (0.0, 0.5) if index % 3 == 0 else (0.25,):
                    spot = line[k].lerp(line[min(k + 1, len(line) - 1)], half)
                    lean = (
                        across * hand * (0.92 - 0.35 * share)
                        + ahead * (0.42 + 0.55 * share)
                        + over * (0.22 - 0.1 * chance.random())
                    )
                    blades.append(
                        leaflet(spot, lean, over, length * (0.92 + 0.12 * chance.random()), 0.0145)
                    )
    mesh(owner, "Tread", join(*stems), 45.0)
    mesh(owner, "Baize", join(*blades), 25.0)
    return owner


def rose(bm_list, radius, deep=0.030):
    """A plaster rose on the deckhead: rings of moulding and a wreath of leaves about them."""
    profile = [
        (0.0, 0.0),
        (radius, 0.0),
        (radius * 0.985, -0.35 * deep),
        (radius * 0.90, -0.45 * deep),
        (radius * 0.86, -0.90 * deep),
        (radius * 0.78, -deep),
        (radius * 0.72, -0.62 * deep),
        (radius * 0.42, -0.55 * deep),
        (radius * 0.38, -0.95 * deep),
        (radius * 0.30, -deep),
        (0.0, -deep),
    ]
    bm_list.append(lathe(profile, 36))
    for index in range(16):
        turn_ = 2 * math.pi * index / 16
        way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
        spine = [
            way * radius * r + Vector((0.0, 0.0, z * deep))
            for r, z in ((0.46, -0.62), (0.56, -0.95), (0.66, -0.95), (0.735, -0.66))
        ]
        bm_list.append(
            leaf(
                spine,
                [radius * w for w in (0.030, 0.075, 0.055, 0.008)],
                (0.0, 0.0, -1.0),
                0.18 * deep,
                -0.2,
            )
        )


def bowl_light(at):
    owner = part("bowl_light", at)
    white, brass, glass = [], [], []
    rose(white, 0.335)
    mesh(owner, "White", join(*white), 40.0)
    rim, high = 0.235, -0.150
    gallery = [
        (rim - 0.008, high - 0.012),
        (rim + 0.008, high - 0.012),
        (rim + 0.014, high - 0.004),
        (rim + 0.010, high + 0.004),
        (rim + 0.004, high + 0.010),
        (rim + 0.007, high + 0.026),
        (rim + 0.002, high + 0.030),
        (rim - 0.004, high + 0.026),
        (rim - 0.008, high + 0.006),
        (rim - 0.008, high - 0.012),
    ]
    brass.append(lathe(gallery, 40))
    for index in range(20):
        turn_ = 2 * math.pi * index / 20
        way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
        spine = [way * (rim + 0.006) + Vector((0.0, 0.0, high + z)) for z in (0.022, 0.036, 0.052)]
        brass.append(leaf(spine, [0.013, 0.016, 0.002], way, 0.003, 0.1))
    for index in range(3):
        turn_ = 2 * math.pi * index / 3 + 0.4
        way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
        brass.append(
            tube(
                [
                    way * 0.085 + Vector((0.0, 0.0, -0.026)),
                    way * (rim - 0.002) + Vector((0.0, 0.0, high + 0.012)),
                ],
                0.0045,
                7,
            )
        )
        brass.append(
            move(
                lathe([(0.0, -0.010), (0.010, -0.005), (0.012, 0.0), (0.0, 0.010)], 8),
                way * (rim + 0.001) + Vector((0.0, 0.0, high + 0.016)),
            )
        )
    # The bowl of cut glass: its flutes ground in, a finial under it.
    rows = []
    for r, z in (
        (0.226, 0.000),
        (0.228, -0.022),
        (0.220, -0.052),
        (0.198, -0.086),
        (0.160, -0.118),
        (0.108, -0.142),
        (0.050, -0.154),
        (0.016, -0.156),
    ):
        line = []
        for k in range(56):
            turn_ = 2 * math.pi * k / 56
            cut = 1.0 - 0.020 * (k % 2) * min(1.0, r / 0.1)
            line.append((r * cut * math.cos(turn_), r * cut * math.sin(turn_), high - 0.004 + z))
        rows.append(line)
    glass.append(loft(rows))
    mesh(owner, "Opal", join(*glass), 14.0)
    finial = [
        (0.0, 0.004),
        (0.022, 0.002),
        (0.026, -0.006),
        (0.014, -0.012),
        (0.018, -0.022),
        (0.010, -0.034),
        (0.0, -0.040),
    ]
    brass.append(move(lathe(finial, 14), (0.0, 0.0, high - 0.158)))
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def tulip(mouth, long):
    """A tulip shade, its foot at the origin, opening down: ground glass, waisted, its lip turned out."""
    outer = [
        (0.016, 0.0),
        (0.030, -0.10 * long),
        (0.88 * mouth, -0.36 * long),
        (0.94 * mouth, -0.56 * long),
        (0.84 * mouth, -0.80 * long),
        (mouth, -long),
    ]
    line = [tuple(q)[:2] for q in spline([(r, z, 0.0) for r, z in outer], 3)]
    inner = [(max(0.004, r - 0.003), z + 0.001) for r, z in reversed(line)]
    return lathe([*line, *inner, line[0]], 16)


def tulip_cluster(at):
    owner = part("tulip_cluster", at)
    brass, glass = [], []
    top = [
        (0.0, 0.0),
        (0.128, 0.0),
        (0.132, -0.008),
        (0.120, -0.018),
        (0.090, -0.026),
        (0.070, -0.044),
        (0.040, -0.058),
        (0.030, -0.080),
        (0.046, -0.104),
        (0.060, -0.128),
        (0.050, -0.156),
        (0.026, -0.174),
        (0.030, -0.190),
        (0.014, -0.208),
        (0.0, -0.216),
    ]
    brass.append(lathe(top, 24))
    for ring_, count, reach, drop, start in ((0, 8, 0.345, 0.118, 0.0), (1, 4, 0.175, 0.176, 0.39)):
        for index in range(count):
            turn_ = 2 * math.pi * index / count + start
            way, up = Vector((math.cos(turn_), math.sin(turn_), 0.0)), Vector((0.0, 0.0, 1.0))
            run = [
                way * 0.045 - up * (0.118 + 0.02 * ring_),
                way * 0.40 * reach - up * (0.070 + 0.05 * ring_),
                way * 0.78 * reach - up * (0.062 + 0.06 * ring_),
                way * 0.98 * reach - up * (0.088 + 0.06 * ring_),
                way * reach - up * drop,
            ]
            brass.append(eased(run, [0.0095, 0.0080, 0.0075, 0.0075, 0.0090], 3, 7))
            spine = [
                run[1] + up * 0.007,
                run[1].lerp(run[2], 0.5) + up * 0.020,
                run[2] + up * 0.026,
            ]
            brass.append(leaf(spine, [0.006, 0.014, 0.002], up, 0.003, 0.2))
            cup = [
                (0.0, 0.010),
                (0.014, 0.008),
                (0.022, -0.002),
                (0.030, -0.016),
                (0.026, -0.020),
                (0.0, -0.020),
            ]
            lean = Matrix.Translation(way * reach - up * drop) @ Matrix.Rotation(
                -0.20 if ring_ == 0 else -0.10, 4, Vector((-way.y, way.x, 0.0))
            )
            brass.append(move(lathe(cup, 12), matrix=lean))
            glass.append(
                move(tulip(0.052, 0.112), matrix=lean @ Matrix.Translation((0.0, 0.0, -0.014)))
            )
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Opal", join(*glass), 45.0)
    return owner


def holder_light(at):
    owner = part("holder_light", at)
    china = [
        (0.0, 0.0),
        (0.092, 0.0),
        (0.095, -0.008),
        (0.088, -0.018),
        (0.070, -0.024),
        (0.062, -0.034),
        (0.046, -0.042),
        (0.040, -0.052),
        (0.0, -0.052),
    ]
    mesh(owner, "White", lathe(china, 26), 40.0)
    cap = [
        (0.0, -0.048),
        (0.030, -0.050),
        (0.034, -0.060),
        (0.029, -0.070),
        (0.031, -0.086),
        (0.026, -0.092),
        (0.0, -0.092),
    ]
    mesh(owner, "Brass", lathe(cap, 18), 45.0)
    bulb = [
        (0.0, -0.088),
        (0.022, -0.089),
        (0.030, -0.104),
        (0.052, -0.132),
        (0.060, -0.160),
        (0.054, -0.188),
        (0.034, -0.210),
        (0.010, -0.219),
        (0.0, -0.220),
    ]
    mesh(owner, "Opal", lathe(bulb, 20), 60.0)
    return owner


# A hall's window inside: its glass, and the border its architrave takes round it.
CASEMENT = (0.80, 1.36)
ARCHITRAVE = 0.088


def casement(at):
    """A hall's tall window: an architrave under a moulded head, a sill on two scrolls, its glass in
    small panes between bars; its pivot the middle of its glass on the wall's face."""
    owner = part("casement", at)
    half_w, half_h, b = CASEMENT[0] / 2, CASEMENT[1] / 2, ARCHITRAVE
    profile = [
        (0.0, 0.0),
        (0.0, 0.020),
        (0.006, 0.026),
        (0.016, 0.026),
        (0.020, 0.020),
        (0.052, 0.017),
        (0.056, 0.021),
        (0.064, 0.022),
        (0.070, 0.016),
        (0.078, 0.014),
        (b, 0.010),
        (b, 0.0),
    ]
    wood = [moulded(-half_w - b, half_w + b, -half_h - b, half_h + b, profile)]
    head = [
        (0.0, 0.0),
        (0.030, 0.0),
        (0.030, 0.010),
        (0.024, 0.014),
        (0.024, 0.052),
        (0.034, 0.060),
        (0.046, 0.074),
        (0.050, 0.086),
        (0.050, 0.094),
        (0.0, 0.094),
    ]
    foot = half_h + b
    outline = [(-out, foot + up) for out, up in head]
    wood.append(side_prism(outline, 2 * (half_w + b) + 0.036, 0.0, 0.004))
    sill = [
        (0.0, -0.034),
        (0.030, -0.034),
        (0.034, -0.026),
        (0.050, -0.020),
        (0.054, -0.008),
        (0.050, 0.0),
        (0.0, 0.0),
    ]
    wood.append(
        side_prism(
            [(-out, -half_h - b + up) for out, up in sill], 2 * (half_w + b) + 0.050, 0.0, 0.003
        )
    )
    bar = 0.0115
    for x in (-half_w / 3.0, half_w / 3.0):
        wood.append(slab(x - bar, x + bar, -0.0155, -0.004, -half_h, half_h, 0.003))
    for k in range(1, 5):
        z = -half_h + CASEMENT[1] * k / 5.0
        wood.append(slab(-half_w, half_w, -0.0150, -0.004, z - bar, z + bar, 0.003))
    mesh(owner, "Wood", join(*wood), 45.0)
    pane = [(-half_w, -half_h), (half_w, -half_h), (half_w, half_h), (-half_w, half_h)]
    mesh(owner, "Dark", move(prism(pane, 0.002, "-Y"), (0.0, -0.005, 0.0)))
    catch = [
        cylinder(0.009, 0.010, 12, "-Y", 0.002, 0.014),
        move(cylinder(0.0055, 0.060, 8, "X", 0.0015, -0.012), (half_w / 3.0, -0.026, 0.0)),
    ]
    mesh(owner, "Brass", join(move(catch[0], (half_w / 3.0, 0.0, 0.0)), catch[1]), 45.0)
    return owner


def curtain(sign, half, top, tie, foot):
    """One curtain hung in folds from its rail, drawn back to its side by a band and let fall under it."""
    rows, across = [], 27
    levels = 19
    for j in range(levels):
        v = j / (levels - 1)
        z = top + (foot - top) * v
        drawn = tie[1]
        if z >= tie[0]:
            t_ = (top - z) / (top - tie[0])
            edge = 0.012 + (half - drawn - 0.012) * (0.5 - 0.5 * math.cos(math.pi * t_**0.82))
            fold = 0.017 * (1.0 - 0.45 * t_)
        else:
            t_ = (tie[0] - z) / (tie[0] - foot)
            edge = half - drawn - 0.055 * math.sin(math.pi * 0.5 * t_)
            fold = 0.0095 + 0.010 * t_
        line = []
        for i in range(across):
            u = i / (across - 1)
            x = edge + (half - edge) * u
            y = (
                -0.052
                - fold * math.sin(2 * math.pi * 5.0 * u + 0.6 * math.sin(3.0 * v))
                - 0.008 * math.sin(math.pi * u)
            )
            line.append((sign * x, y, z))
        rows.append(line)
    front = [[Vector(q) for q in line] for line in rows]
    back = [[q + Vector((0.0, 0.0028, 0.0)) for q in line] for line in front]
    loops = [line + list(reversed(behind)) for line, behind in zip(front, back)]
    return loft(loops)


def casement_curtains(at):
    """The curtains of a hall's casement: two of the figured cloth tied back under a pelmet with a brass
    rail, over a net; its pivot the casement's."""
    owner = part("casement_curtains", at)
    half, top = CASEMENT[0] / 2 + ARCHITRAVE - 0.004, CASEMENT[1] / 2 + 0.050
    foot = -CASEMENT[1] / 2 - ARCHITRAVE + 0.012
    cloth, brass = [], []
    for sign in (-1, 1):
        cloth.append(curtain(sign, half, top, (-0.10, 0.150), foot))
        band = [
            (sign * (half - 0.155), -0.050, -0.092),
            (sign * (half - 0.150), -0.078, -0.104),
            (sign * (half - 0.075), -0.086, -0.100),
            (sign * (half - 0.004), -0.072, -0.084),
            (sign * (half + 0.004), -0.030, -0.078),
        ]
        cloth.append(eased(band, [0.0115] * 5, 3, 8, 0.55))
        boss = [(0.0, 0.0), (0.017, 0.0), (0.020, 0.008), (0.013, 0.018), (0.0, 0.022)]
        brass.append(move(lathe(boss, 14, "-Y"), (sign * (half + 0.006), -0.026, -0.076)))
    # The pelmet: a valance of the same cloth, scalloped along its foot.
    swag, count = [], 41
    for j in range(5):
        line = []
        for i in range(count):
            u = i / (count - 1)
            x = -half - 0.010 + 2 * (half + 0.010) * u
            scallop = 0.055 * abs(math.sin(math.pi * 4.0 * u)) ** 0.7
            z = top + 0.030 - (0.105 + scallop) * j / 4
            y = -0.076 - 0.0060 * math.sin(2 * math.pi * 16.0 * u) * (0.4 + 0.6 * j / 4)
            line.append(Vector((x, y, z)))
        swag.append(line)
    cloth.append(
        loft([line + [q + Vector((0.0, 0.0030, 0.0)) for q in reversed(line)] for line in swag])
    )
    mesh(owner, "Brocade", join(*cloth), 60.0)
    fringe = [swag[-1][k] + Vector((0.0, 0.0015, -0.006)) for k in range(count)]
    mesh(owner, "Hemp", tube(fringe, 0.0068, 6), 50.0)
    brass.append(
        move(
            cylinder(0.0105, 2 * half + 0.070, 12, "X", 0.0, -half - 0.035),
            (0.0, -0.062, top + 0.036),
        )
    )
    for sign in (-1, 1):
        end = [(0.0, -0.022), (0.012, -0.018), (0.0185, 0.0), (0.012, 0.018), (0.0, 0.022)]
        brass.append(move(lathe(end, 12, "X"), (sign * (half + 0.050), -0.062, top + 0.036)))
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


# Over the pivot, where an arched window's head springs from its sides; its crown is half its glass higher.
SPRING = 0.42


def arched(half, foot, spring, steps=22):
    """An arched window's edge as (x, z) points, from its left foot over its crown to its right one."""
    line = [(-half, foot), (-half, spring)]
    for index in range(1, steps):
        turn = math.pi * index / steps
        line.append((-half * math.cos(turn), spring + half * math.sin(turn)))
    return line + [(half, spring), (half, foot)]


def arched_frame():
    """The wood round an arched window: its architrave, a key block on its crown, an impost at each
    side where the arch springs, a sill and the board under it."""
    half, foot, b = CASEMENT[0] / 2, -CASEMENT[1] / 2, ARCHITRAVE
    profile = [
        (0.0, 0.0),
        (0.0, 0.024),
        (0.007, 0.030),
        (0.018, 0.030),
        (0.023, 0.023),
        (0.052, 0.019),
        (0.057, 0.025),
        (0.068, 0.027),
        (0.076, 0.018),
        (b, 0.012),
        (b, 0.0),
    ]
    lines = [arched(half + out, foot, SPRING) for out, _ in profile]
    ribs = [
        [Vector((line[index][0], -deep, line[index][1])) for line, (_, deep) in zip(lines, profile)]
        for index in range(len(lines[0]))
    ]
    wood = [loft(ribs)]
    crown = SPRING + half
    key = [
        (-0.030, crown - 0.012),
        (0.030, crown - 0.012),
        (0.047, crown + 0.116),
        (-0.047, crown + 0.116),
    ]
    wood.append(prism(key, 0.046, "-Y"))
    cap = [
        (-0.058, crown + 0.112),
        (0.058, crown + 0.112),
        (0.062, crown + 0.120),
        (0.062, crown + 0.128),
        (-0.062, crown + 0.128),
        (-0.062, crown + 0.120),
    ]
    wood.append(prism(cap, 0.054, "-Y"))
    for sign in (-1, 1):
        a, c = sorted((sign * (half - 0.004), sign * (half + b + 0.010)))
        wood.append(slab(a, c, -0.038, 0.0, SPRING - 0.040, SPRING + 0.004, 0.004))
        wood.append(slab(a, c, -0.046, 0.0, SPRING - 0.006, SPRING + 0.012, 0.004))
    wide = half + b + 0.024
    wood.append(slab(-wide, wide, -0.056, 0.0, foot - 0.030, foot + 0.002, 0.006))
    wood.append(slab(-wide + 0.030, wide - 0.030, -0.026, 0.0, foot - 0.100, foot - 0.028, 0.006))
    return wood


def arched_glass(owner):
    pane = arched(CASEMENT[0] / 2, -CASEMENT[1] / 2, SPRING)
    mesh(owner, "Dark", move(prism(pane, 0.002, "-Y"), (0.0, -0.005, 0.0)))


def arched_casement(at):
    """An arched window in small panes under a fanlight, as the gymnasium's, the verandah café's and
    those about the head of the grand staircase; its pivot the middle of its straight sides' glass."""
    owner = part("arched_casement", at)
    half, foot, bar = CASEMENT[0] / 2, -CASEMENT[1] / 2, 0.0115
    wood = arched_frame()
    for x in (-half / 3.0, half / 3.0):
        wood.append(slab(x - bar, x + bar, -0.0165, -0.004, foot, SPRING, 0.003))
    for k in range(1, 5):
        z = foot + (SPRING - foot) * k / 4.0
        wood.append(slab(-half, half, -0.0160, -0.004, z - bar, z + bar, 0.003))
    hub = 0.44 * half
    fan = [(-hub * math.cos(math.pi * k / 12), hub * math.sin(math.pi * k / 12)) for k in range(13)]
    wood.append(tube([(x, -0.010, SPRING + z) for x, z in fan], 0.0095, 6))
    for turn in (0.25, 0.5, 0.75):
        way = (-math.cos(math.pi * turn), math.sin(math.pi * turn))
        ends = [(way[0] * r, -0.010, SPRING + way[1] * r) for r in (hub, half + 0.004)]
        wood.append(tube(ends, 0.0095, 6))
    mesh(owner, "Wood", join(*wood), 45.0)
    arched_glass(owner)
    return owner


def in_arch(half, foot, spring):
    """Whether a point of the wall lies within an arched window's edge."""
    return lambda x, z: (
        z >= foot and (abs(x) <= half if z <= spring else x * x + (z - spring) ** 2 <= half * half)
    )


def leaded_casement(at):
    """The reception room's and the saloon's arched window of leaded glass: a border strip, a lattice of
    small panes and a wreath in it, in the arched window's frame; its pivot that window's."""
    owner = part("leaded_casement", at)
    half, foot = CASEMENT[0] / 2, -CASEMENT[1] / 2
    mesh(owner, "Wood", join(*arched_frame()), 45.0)
    arched_glass(owner)
    cames, y = [], -0.0085
    inset = 0.062

    def came(points, girth=0.0036, closed=False):
        cames.append(tube([(x, y, z) for x, z in points], girth, 4, closed=closed))

    inner = arched(half - inset, foot + inset, SPRING, 20)
    came(inner + [inner[0]], 0.0046)
    # The border's short bars, from its inner line out to the frame.
    outer = arched(half, foot, SPRING, 20)
    for index in range(2, len(inner) - 2, 2):
        came([inner[index], outer[index]])
    for k in range(1, 9):
        z = foot + inset + (SPRING - foot - inset) * k / 9.0
        came([(-half, z), (-half + inset, z)])
        came([(half - inset, z), (half, z)])
    for x in (-0.6, -0.2, 0.2, 0.6):
        came([(x * (half - inset), foot), (x * (half - inset), foot + inset)])
    # The lattice, each came cut where it meets the border's line or the wreath's.
    middle, wreath = 0.06, 0.150
    held = in_arch(half - inset, foot + inset, SPRING)

    def clear_of(x, z):
        return held(x, z) and x * x + (z - middle) ** 2 >= wreath * wreath

    across, rise = 0.112, 0.176
    for lean in (-1, 1):
        for start in range(-14, 15):
            run, before = [], None
            for step in range(0, 421):
                z = foot + 1.55 * step / 420.0
                x = start * across + lean * (z - foot) * across / rise
                if clear_of(x, z):
                    before = before or (x, z)
                    last = (x, z)
                elif before is not None:
                    run.append((before, last))
                    before = None
            if before is not None:
                run.append((before, last))
            for a, b in run:
                if math.dist(a, b) > 0.03:
                    came([a, b])
    for girth, radius in ((0.0046, wreath), (0.0036, 0.62 * wreath)):
        ring = [
            (
                radius * math.cos(2 * math.pi * k / 20),
                middle + radius * math.sin(2 * math.pi * k / 20),
            )
            for k in range(20)
        ]
        came(ring, girth, closed=True)
    for k in range(8):
        way = (math.cos(2 * math.pi * k / 8), math.sin(2 * math.pi * k / 8))
        came([(way[0] * r, middle + way[1] * r) for r in (0.62 * wreath, wreath)])
    mesh(owner, "Iron", join(*cames))
    return owner


# The oval a stained window's picture is in: its middle's height, its half width and half height.
OVAL = (0.075, 0.262, 0.250)


class Glazier:
    """Lays lead and three glasses over a window's plane: pale, amber and sea blue."""

    def __init__(self):
        self.lead, self.pale, self.amber, self.sea = [], [], [], []

    def came(self, points, girth=0.0034, closed=False):
        run = [(x, -0.0092, z) for x, z in points]
        self.lead.append(tube(run, girth, 4, closed=closed))

    def glass(self, into, outline, layer):
        into.append(move(prism(outline, 0.0012, "-Y"), (0.0, -0.0052 - 0.0009 * layer, 0.0)))

    def shape(self, outline):
        self.lead.append(move(prism(outline, 0.003, "-Y"), (0.0, -0.0092, 0.0)))

    def leaded(self, into, outline, layer, girth=0.0021):
        self.glass(into, outline, layer)
        self.came(outline, girth, True)

    def water(self, level, ripples):
        """The sea across the oval up to `level`, and its ripples: how far down, how wide a share."""
        middle, rx, rz = OVAL
        low = [(x, z) for x, z in rounded(0.0, middle, rx, rz, 32) if z < level]
        low.sort(key=lambda q: -math.atan2(q[0], middle - q[1]))
        edge = rx * math.sqrt(1.0 - ((level - middle) / rz) ** 2)
        waves = [
            (edge * (1.0 - 2.0 * k / 16), level + 0.0065 * math.sin(math.pi * k * 0.75))
            for k in range(1, 16)
        ]
        self.glass(self.sea, [(-edge, level), *reversed(low), (edge, level), *waves], 2)
        self.came([(edge, level), *waves, (-edge, level)], 0.0030)
        for down, wide in ripples:
            run = [
                (
                    rx * wide * (2.0 * k / 10 - 1.0),
                    level - down + 0.005 * math.sin(math.pi * k * 0.7),
                )
                for k in range(11)
            ]
            self.came(run, 0.0024)


def rounded(x, z, rx, rz=None, steps=16):
    return [
        (
            x + rx * math.cos(2 * math.pi * k / steps),
            z + (rz or rx) * math.sin(2 * math.pi * k / steps),
        )
        for k in range(steps)
    ]


def barque(window):
    """A barque under sail, the moon over her."""
    middle, water = OVAL[0], -0.012
    window.water(water, ((0.050, 0.78), (0.098, 0.56), (0.140, 0.30)))
    window.shape(
        [
            (-0.150, water + 0.026),
            (-0.138, water - 0.014),
            (0.120, water - 0.014),
            (0.176, water + 0.034),
            (0.105, water + 0.018),
            (-0.090, water + 0.014),
        ]
    )
    for mast, top in ((-0.090, 0.222), (0.008, 0.262), (0.096, 0.232)):
        window.came([(mast, water + 0.014), (mast, water + top)], 0.0030)
        for low, high, wide, narrow in (
            (0.10, 0.40, 0.043, 0.037),
            (0.43, 0.68, 0.036, 0.029),
            (0.71, 0.90, 0.027, 0.018),
        ):
            z0, z1 = water + 0.020 + low * (top - 0.02), water + 0.020 + high * (top - 0.02)
            belly = 0.010 * wide / 0.043
            sail = [
                (mast - wide, z0),
                (mast, z0 + belly),
                (mast + wide, z0),
                (mast + narrow + belly, (z0 + z1) / 2),
                (mast + narrow, z1),
                (mast - narrow, z1),
                (mast - narrow - belly * 0.2, (z0 + z1) / 2),
            ]
            window.leaded(window.pale, sail, 3)
    jib = [(0.172, water + 0.050), (0.102, water + 0.215), (0.108, water + 0.070)]
    window.leaded(window.pale, jib, 3)
    window.came([(0.168, water + 0.030), (0.222, water + 0.060)], 0.0028)
    window.leaded(window.pale, rounded(-0.160, middle + 0.125, 0.024, steps=12), 3, 0.0024)


def landfall(window):
    """A lighthouse on its rock, lit, a cutter standing in under it."""
    middle, rx, rz = OVAL
    water, tower, lamp = -0.045, 0.082, 0.213
    window.water(water, ((0.040, 0.72), (0.082, 0.50), (0.118, 0.26)))

    def rim(turn_):
        """Where a beam from the lamp meets the oval."""
        way = (math.cos(turn_), math.sin(turn_))
        a = (way[0] / rx) ** 2 + (way[1] / rz) ** 2
        b = tower * way[0] / rx**2 + (lamp - middle) * way[1] / rz**2
        c = (tower / rx) ** 2 + ((lamp - middle) / rz) ** 2 - 1.0
        far = (-b + math.sqrt(b * b - a * c)) / a
        return (tower + way[0] * far, lamp + way[1] * far)

    for turn_, wide in ((203.0, 5.0), (172.0, 4.2), (141.0, 3.6), (-18.0, 5.5), (24.0, 4.5)):
        beam = [
            (tower, lamp),
            rim(math.radians(turn_ - wide)),
            rim(math.radians(turn_)),
            rim(math.radians(turn_ + wide)),
        ]
        window.leaded(window.pale, beam, 2, 0.0019)
    window.shape(
        [
            (-0.050, water - 0.010),
            (0.236, water - 0.010),
            (0.240, water + 0.020),
            (0.205, water + 0.034),
            (0.176, water + 0.030),
            (0.150, water + 0.058),
            (0.122, water + 0.066),
            (0.042, water + 0.066),
            (0.022, water + 0.040),
            (-0.010, water + 0.030),
        ]
    )
    foot, bands = water + 0.066, 4
    for k in range(bands):
        low, high = k / bands, (k + 1) / bands
        z0, z1 = foot + low * (0.196 - foot), foot + high * (0.196 - foot)
        w0, w1 = 0.031 - 0.011 * low, 0.031 - 0.011 * high
        stage_ = [(tower - w0, z0), (tower + w0, z0), (tower + w1, z1), (tower - w1, z1)]
        window.leaded(window.sea if k % 2 else window.pale, stage_, 4, 0.0024)
    window.shape(
        [
            (tower - 0.029, 0.196),
            (tower + 0.029, 0.196),
            (tower + 0.029, 0.202),
            (tower - 0.029, 0.202),
        ]
    )
    lantern = [
        (tower - 0.014, 0.202),
        (tower + 0.014, 0.202),
        (tower + 0.014, 0.226),
        (tower - 0.014, 0.226),
    ]
    window.leaded(window.pale, lantern, 4, 0.0024)
    window.shape([(tower - 0.020, 0.226), (tower + 0.020, 0.226), (tower, 0.248)])
    cutter = -0.128
    window.shape(
        [
            (cutter - 0.058, water + 0.018),
            (cutter - 0.046, water - 0.008),
            (cutter + 0.042, water - 0.008),
            (cutter + 0.064, water + 0.020),
        ]
    )
    window.came([(cutter + 0.006, water + 0.016), (cutter + 0.006, water + 0.156)], 0.0028)
    main = [
        (cutter - 0.054, water + 0.030),
        (cutter + 0.002, water + 0.026),
        (cutter + 0.002, water + 0.124),
        (cutter - 0.034, water + 0.146),
    ]
    head = [
        (cutter + 0.010, water + 0.030),
        (cutter + 0.064, water + 0.030),
        (cutter + 0.010, water + 0.138),
    ]
    for sail in (main, head):
        window.leaded(window.pale, sail, 3)
    for x, z, wide in ((-0.150, 0.222, 0.026), (-0.098, 0.252, 0.020), (-0.060, 0.205, 0.016)):
        gull = [(x - wide, z + 0.008), (x - wide * 0.45, z + 0.012), (x, z)]
        gull += [(2 * x - a, c) for a, c in reversed(gull[:-1])]
        window.came(gull, 0.0024)


def stained(at, name, picture):
    """The smoking room's arched window of stained glass: a picture in an oval under a red sky, a lattice
    of lozenges about it, a border of bottle ends; its pivot the arched window's."""
    owner = part(name, at)
    half, foot = CASEMENT[0] / 2, -CASEMENT[1] / 2
    mesh(owner, "Wood", join(*arched_frame()), 45.0)
    window, inset = Glazier(), 0.080
    window.glass(window.pale, arched(half, foot, SPRING), 0)
    inner = arched(half - inset, foot + inset, SPRING, 20)
    window.came(inner + [inner[0]], 0.0052)
    # The border: a bottle end in a lead ring every hand's breadth.
    line = arched(half - inset / 2, foot + inset / 2, SPRING, 40)
    line = [*line, *[(half - inset / 2 - k * 0.0905, foot + inset / 2) for k in range(1, 8)]]
    run = [Vector((x, z)) for x, z in line]
    walked, due, rings = 0.0, 0.0, []
    for a, b in zip(run, run[1:]):
        long = (b - a).length
        while due <= walked + long:
            rings.append(a.lerp(b, (due - walked) / long))
            due += 0.0905
        walked += long
    for spot in rings:
        window.came(rounded(spot.x, spot.y, 0.030, steps=10), 0.0030, True)
        window.glass(window.amber, rounded(spot.x, spot.y, 0.012, steps=6), 1)
    middle, rx, rz = OVAL
    oval = rounded(0.0, middle, rx, rz, 32)
    window.glass(window.amber, oval, 1)
    picture(window)
    window.came(oval, 0.0062, True)
    window.came(rounded(0.0, middle, rx + 0.020, rz + 0.020, 32), 0.0032, True)
    for k in range(24):
        turn_ = 2 * math.pi * k / 24
        way = (math.cos(turn_), math.sin(turn_))
        ends = [(way[0] * (rx + r), middle + way[1] * (rz + r)) for r in (0.0, 0.020)]
        window.came(ends, 0.0024)
    # The field: a lattice of lead cut where it meets the oval's ring, a lozenge in each of its panes.
    held = in_arch(half - inset, foot + inset, SPRING)

    def clear_of(x, z, by=0.0):
        a, c = rx + 0.020 + by, rz + 0.020 + by
        return held(x, z) and (x / a) ** 2 + ((z - middle) / c) ** 2 >= 1.0

    across, rise = 0.080, 0.110
    for lean in (-1, 1):
        for start in range(-26, 27, 2):
            before, last = None, None
            for step in range(0, 421):
                z = foot + inset + 1.36 * step / 420.0
                x = start * across / 2 + lean * (z - foot - inset) * across / rise
                if clear_of(x, z):
                    before, last = before or (x, z), (x, z)
                    if step < 420:
                        continue
                if before is not None and math.dist(before, last) > 0.022:
                    window.came([before, last], 0.0026)
                before = None
    for row in range(26):
        for column in range(-6, 7):
            x = (column + 0.5 * (row % 2)) * across
            z = foot + inset + (row + 1) * rise / 2
            size = 0.0175
            corners = ((x - size * 0.73, z), (x, z - size), (x + size * 0.73, z), (x, z + size))
            if all(clear_of(a, c, 0.004) and held(a * 1.03, c) for a, c in corners):
                window.leaded(window.amber if row % 2 else window.sea, corners, 1, 0.0018)
    mesh(owner, "PaleGlass", join(*window.pale), 30.0)
    mesh(owner, "AmberGlass", join(*window.amber), 30.0)
    mesh(owner, "SeaGlass", join(*window.sea), 30.0)
    mesh(owner, "Iron", join(*window.lead))
    return owner


def stained_casement(at):
    return stained(at, "stained_casement", barque)


def stained_landfall(at):
    return stained(at, "stained_landfall", landfall)


def swag(ends, drop, count, size, y):
    """Carved leaves and fruit hung in a loop between two points of a wall."""
    a, b = (Vector((x, y, z)) for x, z in ends)
    bits = []
    for index in range(count):
        t = (index + 0.5) / count
        spot = a.lerp(b, t) - Vector((0.0, 0.0, 4.0 * drop * t * (1.0 - t)))
        slope = math.atan2(b.z - a.z - 4.0 * drop * (1.0 - 2.0 * t), b.x - a.x)
        full = size * (0.62 + 0.75 * math.sin(math.pi * t))
        for lean in (-0.75, 0.75):
            way = Vector((math.cos(slope + lean), 0.0, math.sin(slope + lean)))
            spine = [spot - way * full * 0.15, spot + way * full * 0.45, spot + way * full]
            for q, out in zip(spine, (0.004, 0.011, 0.004)):
                q.y -= out
            bits.append(
                leaf(spine, [full * 0.10, full * 0.30, full * 0.03], (0.0, -1.0, 0.0), 0.004)
            )
        fruit = [(full * 0.24, 0.0), (full * 0.20, full * 0.14), (0.0, full * 0.25)]
        bits.append(move(lathe(fruit, 7, "-Y"), spot + Vector((0.0, -0.006, 0.0))))
    return bits


def oval_ring(centre, rx, rz, profile, y, steps=36):
    """A moulding round an oval on a wall: its profile's (in, out) points."""
    ribs = []
    for k in range(steps):
        way = (math.cos(2 * math.pi * k / steps), math.sin(2 * math.pi * k / steps))
        ribs.append(
            [
                Vector((way[0] * (rx - into), y - out, centre + way[1] * (rz - into)))
                for into, out in profile
            ]
        )
    return loft([*ribs, ribs[0]], first=False, last=False)


# A chimneypiece as it stands in her data: its shelf's length, its fender's reach, its shelf's height.
CHIMNEY = (1.90, 0.42, 1.20)


def mantel():
    """A white marble mantel on scrolled brackets about a hearth of green tiles: its grate of coals, a
    copper hood over it, a brass fender before it, by finish. Its back is on the wall, +Y."""
    wall = CHIMNEY[1] / 2
    front = wall - 0.200
    white = []
    for sign in (-1, 1):
        a, b = sorted((sign * 0.640, sign * 0.840))
        white.append(slab(a, b, front, wall, 0.0, 1.080, 0.004))
        white.append(slab(a - 0.016, b + 0.016, front - 0.016, wall, 0.0, 0.130, 0.006))
        white.append(slab(a - 0.008, b + 0.008, front - 0.008, wall, 0.128, 0.146, 0.004))
        sunk = [(0.0, 0.0), (0.004, 0.007), (0.012, 0.007), (0.017, 0.0)]
        white.append(moulded(a + 0.030, b - 0.030, 0.190, 0.640, sunk, front))
        scroll = [
            (front, 0.700),
            (front - 0.016, 0.712),
            (front - 0.026, 0.742),
            (front - 0.020, 0.776),
            (front - 0.008, 0.806),
            (front - 0.010, 0.850),
            (front - 0.030, 0.910),
            (front - 0.058, 0.960),
            (front - 0.076, 1.010),
            (front - 0.078, 1.050),
            (front - 0.070, 1.080),
            (front, 1.080),
        ]
        white.append(side_prism(scroll, 0.128, sign * 0.740, 0.005))
        spine = [
            (sign * 0.740, front - 0.024, 0.734),
            (sign * 0.740, front - 0.013, 0.800),
            (sign * 0.740, front - 0.028, 0.880),
            (sign * 0.740, front - 0.066, 0.965),
        ]
        white.append(leaf(spine, [0.012, 0.044, 0.050, 0.010], (0.0, -1.0, 0.25), 0.007, -0.15))
    white.append(slab(-0.650, 0.650, front + 0.024, wall, 0.930, 1.080, 0.004))
    white.append(slab(-0.190, 0.190, front + 0.008, front + 0.030, 0.945, 1.066, 0.004))
    white += swag(((-0.150, 1.040), (0.150, 1.040)), 0.050, 7, 0.036, front + 0.008)
    for z0, z1, out in (
        (1.076, 1.100, 0.092),
        (1.098, 1.114, 0.104),
        (1.112, 1.146, 0.122),
        (1.144, 1.160, 0.138),
        (1.158, 1.200, 0.152),
    ):
        wide = CHIMNEY[0] / 2 - (0.152 - out)
        white.append(slab(-wide, wide, front - out, wall, z0, z1, 0.005))
    for k in range(30):
        x = -0.855 + 1.71 * k / 29
        white.append(slab(x - 0.014, x + 0.014, front - 0.116, front - 0.080, 1.090, 1.112, 0.003))
    back = front + 0.060
    tiles = [
        slab(-0.644, -0.300, back, wall, 0.0, 0.935, 0.0),
        slab(0.300, 0.644, back, wall, 0.0, 0.935, 0.0),
        slab(-0.302, 0.302, back, wall, 0.680, 0.935, 0.0),
        slab(-0.880, 0.880, -wall + 0.030, back + 0.004, 0.0, 0.022, 0.004),
    ]
    iron, coals, embers = [], [], []
    for side in (-1, 1):
        a, b = sorted((side * 0.285, side * 0.305))
        iron.append(slab(a, b, back - 0.012, wall - 0.012, 0.0, 0.690, 0.003))
        iron.append(
            tube(
                [(side * 0.245, back - 0.075, 0.020), (side * 0.245, back - 0.075, 0.300)], 0.010, 8
            )
        )
        iron.append(
            move(
                lathe([(0.0, 0.0), (0.016, 0.004), (0.018, 0.018), (0.0, 0.036)], 10),
                (side * 0.245, back - 0.075, 0.298),
            )
        )
    for k in range(5):
        z = 0.095 + 0.044 * k
        bow = [
            (0.245 * math.sin(turn_), back - 0.075 - 0.045 * math.cos(turn_), z)
            for turn_ in (-1.571, -1.05, -0.52, 0.0, 0.52, 1.05, 1.571)
        ]
        iron.append(tube(bow, 0.0065, 6))
    iron.append(slab(-0.250, 0.250, back - 0.110, wall - 0.014, 0.078, 0.092, 0.003))
    chance = random.Random(11)
    for index in range(44):
        x = 0.225 * (2.0 * chance.random() - 1.0)
        depth = chance.random()
        high = 0.120 + 0.155 * chance.random() * (0.55 + 0.45 * depth)
        lump = [(0.0, -0.8), (0.75, -0.45), (1.0, 0.1), (0.6, 0.7), (0.0, 0.9)]
        size = 0.024 + 0.016 * chance.random()
        stone = lathe([(r * size, z * size) for r, z in lump], 6)
        lie = Matrix.Translation((x, back - 0.085 + 0.13 * depth, high)) @ Matrix.Rotation(
            6.28 * chance.random(), 4, Vector((chance.random(), chance.random(), 0.3)).normalized()
        )
        (embers if index % 6 == 0 else coals).append(move(stone, matrix=lie))
    brass = []
    hood = []
    for z, wide, out in (
        (0.500, 0.262, 0.098),
        (0.512, 0.268, 0.102),
        (0.540, 0.256, 0.092),
        (0.620, 0.236, 0.062),
        (0.700, 0.226, 0.018),
        (0.720, 0.226, 0.006),
    ):
        hood.append(
            [
                (wide * math.sin(turn_), back - out * math.cos(turn_) ** 0.7, z)
                for turn_ in [-1.5 + 3.0 * k / 14 for k in range(15)]
            ]
            + [(wide, back + 0.010, z), (-wide, back + 0.010, z)]
        )
    brass.append(loft(hood))
    brass.append(shell((0.0, back - 0.088, 0.560), 0.085))
    # The fender: a pierced plate on ball feet, two rails over it on posts with finials.
    fore, wide = -wall + 0.014, 0.860
    path = [(-wide, back - 0.012), (-wide, fore), (wide, fore), (wide, back - 0.012)]
    for z, girth in ((0.040, 0.007), (0.105, 0.007), (0.175, 0.010)):
        for (x0, y0), (x1, y1) in zip(path, path[1:]):
            brass.append(tube([(x0, y0, z), (x1, y1, z)], girth, 8))
    for x, y in [*path, (-0.43, fore), (0.0, fore), (0.43, fore)]:
        post = [
            (0.0, 0.0),
            (0.013, 0.004),
            (0.015, 0.014),
            (0.007, 0.028),
            (0.007, 0.165),
            (0.013, 0.176),
            (0.007, 0.188),
            (0.015, 0.204),
            (0.009, 0.220),
            (0.0, 0.226),
        ]
        brass.append(move(lathe(post, 10), (x, y, 0.0)))
    for (x0, y0), (x1, y1), count in (
        (path[0], path[1], 3),
        (path[1], path[2], 34),
        (path[2], path[3], 3),
    ):
        for k in range(count):
            t = (k + 0.5) / count
            x, y = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
            brass.append(tube([(x, y, 0.040), (x, y, 0.105)], 0.0030, 5))
    return {
        "White": white,
        "Celadon": tiles,
        "Bore": [slab(-0.306, 0.306, wall - 0.030, wall - 0.010, 0.0, 0.700, 0.0)],
        "Iron": iron,
        "Coal": coals,
        "Signal": embers,
        "Brass": brass,
    }


def finished(owner, made, sharp=40.0):
    """A part's shapes by finish, each finish one mesh."""
    for name, shapes in made.items():
        mesh(owner, name, join(*shapes), 20.0 if name in ("Coal", "Signal") else sharp)


def fireplace(at):
    """The lounge's and the reading room's: over the mantel a white panel in relief, an oval mirror in a
    gilt frame under swags of fruit, and a clock on its shelf."""
    owner = part("fireplace", at)
    made, wall = mantel(), CHIMNEY[1] / 2
    face = wall - 0.050
    white = [
        slab(-0.860, 0.860, face, wall, 1.198, 2.390, 0.004),
        slab(-0.890, 0.890, face - 0.030, wall, 2.388, 2.412, 0.005),
        slab(-0.910, 0.910, face - 0.046, wall, 2.410, 2.440, 0.005),
    ]
    relief = [
        (0.0, 0.0),
        (0.004, 0.012),
        (0.012, 0.016),
        (0.022, 0.012),
        (0.030, 0.004),
        (0.034, 0.0),
    ]
    bead = [(0.0, 0.0), (0.004, 0.008), (0.010, 0.008), (0.014, 0.0)]
    white.append(moulded(-0.800, 0.800, 1.270, 2.330, relief, face))
    white.append(moulded(-0.700, 0.700, 1.350, 2.250, bead, face))
    for sx in (-1, 1):
        for z in (1.350, 2.250):
            white.append(
                slab(
                    sx * 0.700 - 0.052,
                    sx * 0.700 + 0.052,
                    face - 0.013,
                    face,
                    z - 0.052,
                    z + 0.052,
                    0.004,
                )
            )
            flower = [(0.034, 0.0), (0.030, 0.007), (0.012, 0.010), (0.010, 0.016), (0.0, 0.018)]
            white.append(move(lathe(flower, 10, "-Y"), (sx * 0.700, face - 0.012, z)))
        white += swag(((sx * 0.040, 2.205), (sx * 0.470, 2.130)), 0.060, 9, 0.062, face)
        for k in range(8):
            spot = Vector((sx * 0.520, face, 2.080 - 0.062 * k))
            size = 0.052 * (1.0 - 0.07 * k)
            for lean in (-0.55, 0.55):
                way = Vector((math.sin(lean), 0.0, -math.cos(lean)))
                spine = [spot, spot + way * size * 0.6, spot + way * size * 1.25]
                for q, out in zip(spine, (0.004, 0.012, 0.004)):
                    q.y -= out
                white.append(
                    leaf(spine, [size * 0.12, size * 0.34, size * 0.04], (0.0, -1.0, 0.0), 0.004)
                )
    made["White"] += white
    centre, rx, rz = 1.780, 0.385, 0.275
    gilt = [
        (-0.062, 0.0),
        (-0.062, 0.012),
        (-0.052, 0.024),
        (-0.038, 0.026),
        (-0.030, 0.018),
        (-0.012, 0.016),
        (-0.004, 0.022),
        (0.004, 0.020),
        (0.008, 0.008),
        (0.008, 0.0),
    ]
    brass = [oval_ring(centre, rx, rz, gilt, face, 40)]
    for k in range(28):
        turn_ = 2 * math.pi * k / 28
        spot = (
            (rx + 0.021) * math.cos(turn_),
            face - 0.016,
            centre + (rz + 0.021) * math.sin(turn_),
        )
        brass.append(move(lathe([(0.0085, 0.0), (0.0065, 0.006), (0.0, 0.0085)], 7, "-Y"), spot))
    glass = [
        (rx * math.cos(2 * math.pi * k / 40), centre + rz * math.sin(2 * math.pi * k / 40))
        for k in range(40)
    ]
    mesh(owner, "Mirror", move(prism(glass, 0.002, "-Y"), (0.0, face - 0.007, 0.0)))
    # The clock: an arched case on bun feet, its dial in a gilt bezel.
    top, y0 = CHIMNEY[2], wall - 0.130
    case = [(-0.098, 0.026), (0.098, 0.026), (0.098, 0.190)]
    case += [
        (0.098 * math.cos(t_), 0.190 + 0.070 * math.sin(t_)) for t_ in (0.5, 1.05, 1.57, 2.09, 2.64)
    ]
    case += [(-0.098, 0.190)]
    clock = [move(prism([(x, top + z) for x, z in case], 0.100, "-Y", 0.003, 1), (0.0, y0, 0.0))]
    clock.append(slab(-0.118, 0.118, y0 - 0.062, y0 + 0.062, top + 0.010, top + 0.030, 0.004))
    mesh(owner, "Wood", join(*clock), 45.0)
    dial = cylinder(0.058, 0.004, 24, "-Y")
    mesh(owner, "Linen", move(dial, (0.0, y0 - 0.049, top + 0.168)))
    bezel = [
        (0.056, 0.0),
        (0.056, 0.008),
        (0.063, 0.011),
        (0.069, 0.006),
        (0.069, 0.0),
        (0.056, 0.0),
    ]
    brass.append(move(lathe(bezel, 24, "-Y"), (0.0, y0 - 0.049, top + 0.168)))
    for sx in (-1, 1):
        for sy in (-1, 1):
            foot = [(0.0, 0.0), (0.011, 0.003), (0.012, 0.009), (0.0, 0.013)]
            brass.append(move(lathe(foot, 8), (sx * 0.095, y0 + sy * 0.045, top)))
    made["Brass"] += brass
    hands = [
        move(slab(-0.0022, 0.0022, -0.0015, 0.0, 0.0, 0.044, 0.0), (0.0, y0 - 0.0535, top + 0.168)),
        move(
            slab(-0.0028, 0.0028, -0.0015, 0.0, 0.0, 0.031, 0.0),
            matrix=Matrix.Translation((0.0, y0 - 0.0545, top + 0.168))
            @ Matrix.Rotation(1.9, 4, "Y"),
        ),
    ]
    made["Iron"] += hands
    finished(owner, made)
    return owner


def smoking_fireplace(at):
    """The smoking room's: the same mantel under a seascape in a gilt frame, set in carved mahogany."""
    owner = part("smoking_fireplace", at)
    made, wall = mantel(), CHIMNEY[1] / 2
    face = wall - 0.050
    wood = [
        slab(-0.950, 0.950, face, wall, 1.198, 2.380, 0.004),
        slab(-0.980, 0.980, face - 0.030, wall, 2.378, 2.404, 0.005),
        slab(-1.000, 1.000, face - 0.050, wall, 2.402, 2.440, 0.005),
    ]
    for sx in (-1, 1):
        a, b = sorted((sx * 0.780, sx * 0.930))
        wood.append(slab(a, b, face - 0.022, face, 1.200, 2.380, 0.003))
        for k in range(4):
            x = a + 0.030 + 0.030 * k
            wood.append(slab(x - 0.006, x + 0.006, face - 0.030, face - 0.020, 1.300, 2.240, 0.003))
        wood.append(slab(a - 0.010, b + 0.010, face - 0.034, face, 1.200, 1.270, 0.005))
        wood.append(slab(a - 0.010, b + 0.010, face - 0.040, face, 2.270, 2.380, 0.005))
    bed = [(0.0, 0.0), (0.0, 0.014), (0.012, 0.020), (0.026, 0.016), (0.034, 0.004), (0.034, 0.0)]
    wood.append(moulded(-0.760, 0.760, 1.260, 2.330, bed, face))
    wood += swag(((-0.62, 2.300), (0.62, 2.300)), 0.012, 19, 0.044, face)
    mesh(owner, "Wood", join(*wood), 45.0)
    half, low, high = 0.660, 1.330, 2.080
    frame = [
        (0.0, 0.0),
        (0.0, 0.030),
        (0.010, 0.038),
        (0.022, 0.034),
        (0.034, 0.022),
        (0.050, 0.018),
        (0.060, 0.022),
        (0.066, 0.014),
        (0.070, 0.006),
        (0.070, 0.0),
    ]
    brass = [moulded(-half - 0.070, half + 0.070, low - 0.070, high + 0.070, frame, face)]
    for sx in (-1, 1):
        for z in (low - 0.030, high + 0.030):
            spot = Vector((sx * (half + 0.030), face - 0.030, z))
            for lean in range(6):
                way = Vector((math.cos(lean * 1.047), 0.0, math.sin(lean * 1.047)))
                spine = [spot, spot + way * 0.026 - Vector((0.0, 0.008, 0.0)), spot + way * 0.052]
                brass.append(leaf(spine, [0.005, 0.015, 0.002], (0.0, -1.0, 0.0), 0.004))
    made["Brass"] += brass
    finished(owner, made)
    canvas = bmesh.new()
    layer = canvas.loops.layers.uv.verify()
    corners = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    around = [(x * half, face - 0.006, (low + high) / 2 + z * (high - low) / 2) for x, z in corners]
    sheet = canvas.faces.new([canvas.verts.new(point) for point in around])
    # The barque at sundown: the first cell of tools/paint_pictures.py's four by two, its middle.
    for loop_, (x, z) in zip(sheet.loops, corners):
        u, v = 0.5 + x * 0.485, 0.545 + z * 0.275
        loop_[layer].uv = (u / 4.0, 1.0 - (1.0 - v) / 2.0)
    mesh(owner, "Painting", faced(canvas, lambda _: Vector((0.0, -1.0, 0.0))), 40.0, uv=False)
    return owner


TAPESTRY = (3.60, 1.80)


def tapestry(at):
    """The reception room's, facing the grand staircase: a cloth hung a little full in a gilt fillet and a
    carved moulding, a patera at each corner."""
    owner = part("tapestry", at)
    half, tall = TAPESTRY[0] / 2, TAPESTRY[1] / 2
    fillet = [
        (0.0, 0.0),
        (0.0, 0.016),
        (0.006, 0.023),
        (0.014, 0.021),
        (0.022, 0.012),
        (0.022, 0.0),
    ]
    mesh(
        owner,
        "Brass",
        moulded(-half - 0.022, half + 0.022, -tall - 0.022, tall + 0.022, fillet),
        45.0,
    )
    x, z = half + 0.087, tall + 0.087
    carved = [
        (0.0, 0.0),
        (0.0, 0.018),
        (0.007, 0.029),
        (0.022, 0.034),
        (0.036, 0.027),
        (0.048, 0.019),
        (0.057, 0.023),
        (0.065, 0.015),
        (0.065, 0.0),
    ]
    white = [moulded(-x, x, -z, z, carved)]
    for sx in (-1, 1):
        for sz in (-1, 1):
            spot = Vector((sx * (x - 0.034), -0.030, sz * (z - 0.034)))
            for lean in range(8):
                way = Vector((math.cos(lean * math.pi / 4), 0.0, math.sin(lean * math.pi / 4)))
                spine = [spot, spot + way * 0.026 - Vector((0.0, 0.010, 0.0)), spot + way * 0.050]
                white.append(leaf(spine, [0.006, 0.013, 0.002], (0.0, -1.0, 0.0), 0.004))
    mesh(owner, "White", join(*white), 45.0)
    cloth = bmesh.new()
    layer = cloth.loops.layers.uv.verify()
    across, down = 36, 12
    rows = []
    for row in range(down + 1):
        v = row / down
        line = []
        for column in range(across + 1):
            u = column / across
            # Its own weight draws it in folds no deeper than a finger's breadth.
            full = 0.0035 * math.sin(u * 21.0 + 0.8 * math.sin(v * 3.0)) * (1.0 - 0.6 * v)
            line.append(cloth.verts.new(((2 * u - 1) * half, -0.009 - full, (2 * v - 1) * tall)))
        rows.append(line)
    for row in range(down):
        for column in range(across):
            corners = ((0, 0), (0, 1), (1, 1), (1, 0))
            face = cloth.faces.new([rows[row + a][column + b] for a, b in corners])
            for loop_, (a, b) in zip(face.loops, corners):
                loop_[layer].uv = ((column + b) / across, (row + a) / down)
    mesh(owner, "Tapestry", faced(cloth, lambda _: Vector((0.0, -1.0, 0.0))), 60.0, uv=False)
    return owner


def keyboard(low, high, x0, x1, z):
    """A piano's keys between two depths: fifty-two white ones, and the black ones between them."""
    white, black = [], []
    wide = (x1 - x0) / 52
    for index in range(52):
        a = x0 + index * wide
        white.append(slab(a + 0.0006, a + wide - 0.0006, low, high, z - 0.020, z, 0.0012))
        # From the A it starts at: no black key after a B or an E.
        if index < 51 and index % 7 not in (1, 4):
            b = a + wide
            black.append(
                slab(b - 0.0055, b + 0.0055, low + 0.052, high, z - 0.004, z + 0.011, 0.002)
            )
    return join(*white), join(*black)


# Pianos as they stand in her data: how long, how deep, how high.
UPRIGHT = (1.50, 0.62, 1.30)
GRAND = (1.50, 2.10, 1.00)


def upright_piano(at):
    """An upright piano, its back on the wall, +Y: its keys open, a song on its desk, three pedals."""
    owner = part("upright_piano", at)
    wall, top = UPRIGHT[1] / 2, UPRIGHT[2]
    wood = [
        slab(-0.700, 0.700, 0.040, wall, 0.060, top - 0.040, 0.003),
        slab(-0.739, 0.739, -0.020, wall - 0.003, 0.028, 0.115, 0.005),
        slab(-0.750, 0.750, -0.012, wall, top - 0.042, top - 0.022, 0.004),
        slab(-0.735, 0.735, 0.0, wall, top - 0.024, top, 0.006),
        slab(-0.690, 0.690, -wall + 0.030, 0.050, 0.590, 0.640, 0.004),
        slab(-0.690, 0.690, -wall + 0.022, -wall + 0.040, 0.638, 0.664, 0.003),
        slab(-0.690, 0.690, -0.105, 0.042, 0.640, 0.668, 0.003),
        slab(-0.420, 0.420, -0.040, 0.042, 0.872, 0.888, 0.004),
        slab(-0.420, 0.420, -0.040, -0.030, 0.886, 0.900, 0.003),
    ]
    fall = slab(-0.690, 0.690, -0.009, 0.009, 0.0, 0.180, 0.004)
    wood.append(
        move(fall, matrix=Matrix.Translation((0.0, -0.098, 0.664)) @ Matrix.Rotation(-0.34, 4, "X"))
    )
    cheek = [
        (wall, 0.030),
        (wall, top - 0.040),
        (0.020, top - 0.040),
        (0.010, 0.930),
        (-0.030, 0.860),
        (-0.100, 0.800),
        (-wall + 0.050, 0.775),
        (-wall + 0.012, 0.750),
        (-wall, 0.715),
        (-wall, 0.620),
        (-wall + 0.020, 0.590),
        (-0.020, 0.560),
        (0.0, 0.500),
        (0.0, 0.030),
    ]
    for sx in (-1, 1):
        wood.append(side_prism(cheek, 0.048, sx * 0.711, 0.005))
        a, b = sorted((sx * 0.640, sx * 0.735))
        wood.append(slab(a, b, -wall, 0.0, 0.022, 0.085, 0.008))
        leg = [
            (0.030, 0.082),
            (0.034, 0.096),
            (0.024, 0.112),
            (0.029, 0.130),
            (0.020, 0.170),
            (0.026, 0.300),
            (0.038, 0.440),
            (0.033, 0.500),
            (0.022, 0.520),
            (0.034, 0.540),
            (0.036, 0.592),
        ]
        wood.append(move(turned(leg, 14, 2), (sx * 0.688, -wall + 0.062, 0.0)))
        spine = [(sx * 0.688, -wall + 0.022, z) for z in (0.360, 0.430, 0.500)]
        wood.append(leaf(spine, [0.004, 0.020, 0.012], (0.0, -1.0, 0.0), 0.006))
    wood.append(fielded(-0.640, 0.640, 0.150, 0.550, 0.040))
    for x0, x1 in ((-0.660, -0.260), (-0.225, 0.225), (0.260, 0.660)):
        wood.append(fielded(x0, x1, 0.905, 1.215, 0.040))
    wood += swag(((-0.110, 1.090), (0.110, 1.090)), 0.045, 7, 0.036, 0.036)
    mesh(owner, "Oak", join(*wood), 45.0)
    white, black = keyboard(-wall + 0.040, -0.118, -0.612, 0.612, 0.664)
    mesh(owner, "Coal", black, 40.0)
    brass = []
    for x in (-0.075, 0.0, 0.075):
        brass.append(slab(x - 0.014, x + 0.014, -0.120, 0.0, 0.052, 0.062, 0.004))
    for sx in (-1, 1):
        for y in (-wall + 0.050, wall - 0.060):
            brass.append(
                move(cylinder(0.018, 0.020, 12, "X", 0.003, -0.010), (sx * 0.690, y, 0.018))
            )
        plate = [(0.024, 0.0), (0.021, 0.005), (0.008, 0.008), (0.0, 0.009)]
        brass.append(move(lathe(plate, 12, "-Y"), (sx * 0.560, 0.034, 1.060)))
        arm = [(sx * 0.560, 0.028, 1.060), (sx * 0.560, -0.040, 1.036), (sx * 0.560, -0.080, 1.062)]
        brass.append(tube(spline(arm, 4), 0.0045, 6))
        cup = [(0.0, 0.0), (0.012, 0.002), (0.021, 0.012), (0.017, 0.014), (0.0, 0.014)]
        brass.append(move(lathe(cup, 12), (sx * 0.560, -0.080, 1.060)))
    mesh(owner, "Brass", join(*brass), 45.0)
    paper = [
        move(cylinder(0.0085, 0.075, 10, "Z", 0.002), (sx * 0.560, -0.080, 1.072)) for sx in (-1, 1)
    ]
    for lean, x in ((-0.05, -0.112), (0.05, 0.112)):
        page = slab(-0.108, 0.108, -0.0012, 0.0, 0.0, 0.290, 0.0)
        paper.append(
            move(
                page,
                matrix=Matrix.Translation((x, -0.022, 0.890))
                @ Matrix.Rotation(lean, 4, "Z")
                @ Matrix.Rotation(-0.13, 4, "X"),
            )
        )
    mesh(owner, "Linen", join(white, *paper), 40.0)
    return owner


def grand_piano(at):
    """The reception room's grand piano in oak, its keys toward -Y and its tail toward the wall: its lid
    down but for the leaf turned back over the music desk, a song on it."""
    owner = part("grand_piano", at)
    back, top = GRAND[1] / 2, GRAND[2]
    line = spline(
        [
            (0.735, -0.760, 0.0),
            (0.735, -0.480, 0.0),
            (0.700, -0.250, 0.0),
            (0.560, -0.040, 0.0),
            (0.300, 0.150, 0.0),
            (0.080, 0.370, 0.0),
            (-0.060, 0.640, 0.0),
            (-0.140, 0.880, 0.0),
            (-0.270, 1.010, 0.0),
            (-0.450, back - 0.012, 0.0),
            (-0.630, 1.000, 0.0),
            (-0.735, 0.860, 0.0),
        ],
        3,
    )
    plan = [(q.x, q.y) for q in line] + [(-0.735, -0.760)]
    centre = Vector((sum(x for x, _ in plan) / len(plan), sum(y for _, y in plan) / len(plan)))

    def grown(by):
        out = []
        for index, (x, y) in enumerate(plan):
            (ax, ay), (bx, by_) = plan[index - 1], plan[(index + 1) % len(plan)]
            side = Vector((by_ - ay, -(bx - ax))).normalized()
            if side.dot(Vector((x, y)) - centre) < 0.0:
                side = -side
            out.append((x + side.x * by, y + side.y * by))
        return out

    def ring(by, z):
        return [(x, y, z) for x, y in grown(by)]

    wood = [
        loft(
            [
                ring(-0.030, 0.640),
                ring(0.0, 0.646),
                ring(0.0, 0.700),
                ring(-0.006, 0.706),
                ring(-0.006, 0.936),
                ring(0.0, 0.942),
                ring(0.0, 0.960),
            ]
        ),
        loft([ring(0.010, 0.962), ring(0.014, 0.968), ring(0.014, 0.980), ring(0.008, 0.986)]),
    ]
    # The lid's fore part turned back on itself, and the desk that stands where it lay.
    wood.append(slab(-0.735, 0.690, -0.430, -0.110, 0.986, top, 0.005))
    desk = slab(-0.360, 0.360, -0.008, 0.008, 0.0, 0.250, 0.006)
    lean = Matrix.Translation((0.0, -0.560, 0.984)) @ Matrix.Rotation(-0.30, 4, "X")
    wood.append(move(desk, matrix=lean))
    wood.append(slab(-0.380, 0.380, -0.640, -0.540, 0.982, 0.996, 0.004))
    cheek = [
        (-0.740, 0.646),
        (-0.740, 0.940),
        (-0.800, 0.930),
        (-0.880, 0.880),
        (-0.985, 0.850),
        (-1.030, 0.832),
        (-back, 0.795),
        (-back, 0.690),
        (-1.030, 0.655),
        (-0.980, 0.646),
    ]
    for sx in (-1, 1):
        wood.append(side_prism(cheek, 0.056, sx * 0.707, 0.006))
    wood.append(slab(-0.690, 0.690, -back + 0.026, -0.740, 0.646, 0.696, 0.004))
    wood.append(slab(-0.690, 0.690, -back + 0.020, -back + 0.040, 0.690, 0.722, 0.003))
    fall = slab(-0.684, 0.684, -0.008, 0.008, 0.0, 0.170, 0.004)
    wood.append(
        move(fall, matrix=Matrix.Translation((0.0, -0.852, 0.720)) @ Matrix.Rotation(-0.30, 4, "X"))
    )
    wood.append(slab(-0.690, 0.690, -0.855, -0.740, 0.694, 0.724, 0.003))
    leg = [
        (0.030, 0.045),
        (0.040, 0.060),
        (0.030, 0.082),
        (0.036, 0.100),
        (0.030, 0.140),
        (0.046, 0.340),
        (0.062, 0.500),
        (0.050, 0.540),
        (0.066, 0.560),
        (0.060, 0.580),
        (0.072, 0.600),
        (0.072, 0.648),
    ]
    feet = [(-0.600, -0.700), (0.600, -0.700), (-0.440, 0.720)]
    for x, y in feet:
        wood.append(move(turned(leg, 18, 2), (x, y, 0.0)))
        for k in range(8):
            turn_ = 2 * math.pi * k / 8
            way = Vector((math.cos(turn_), math.sin(turn_), 0.0))
            spine = [
                Vector((x, y, z)) + way * r
                for z, r in ((0.360, 0.048), (0.440, 0.057), (0.505, 0.063))
            ]
            wood.append(leaf(spine, [0.004, 0.017, 0.010], way, 0.005))
    # The lyre and its pedals.
    for sx in (-1, 1):
        bow = [
            (sx * 0.060, -0.640, 0.650),
            (sx * 0.125, -0.640, 0.540),
            (sx * 0.105, -0.640, 0.400),
            (sx * 0.055, -0.640, 0.280),
            (sx * 0.075, -0.640, 0.160),
        ]
        wood.append(eased(bow, [0.016, 0.019, 0.018, 0.015, 0.017], 4, 8, 0.7))
    wood.append(slab(-0.140, 0.140, -0.710, -0.590, 0.095, 0.165, 0.008))
    mesh(owner, "Oak", join(*wood), 45.0)
    white, black = keyboard(-back + 0.044, -0.868, -0.612, 0.612, 0.724)
    mesh(owner, "Coal", black, 40.0)
    brass = []
    for x in (-0.018, 0.0, 0.018):
        brass.append(tube([(x, -0.640, 0.160), (x, -0.640, 0.648)], 0.0035, 6))
    for x in (-0.070, 0.0, 0.070):
        brass.append(slab(x - 0.013, x + 0.013, -0.830, -0.700, 0.104, 0.113, 0.004))
    for x, y in feet:
        brass.append(move(cylinder(0.024, 0.026, 14, "X", 0.004, -0.013), (x, y - 0.010, 0.024)))
        brass.append(move(cylinder(0.030, 0.018, 14, "Z", 0.003, 0.036), (x, y, 0.0)))
    mesh(owner, "Brass", join(*brass), 45.0)
    paper = []
    for turn_, x in ((-0.05, -0.112), (0.05, 0.112)):
        page = slab(-0.108, 0.108, -0.0012, 0.0, 0.0, 0.290, 0.0)
        paper.append(
            move(
                page,
                matrix=lean
                @ Matrix.Translation((x, -0.012, 0.010))
                @ Matrix.Rotation(turn_, 4, "Z"),
            )
        )
    mesh(owner, "Linen", join(white, *paper), 40.0)
    return owner


# A dining table's cloth, and how far in from its middle a cover is laid.
CLOTH = 0.751
COVER_OFF = 0.335


def china(radius, rise):
    """A plate, the gilt at its rim, and the green line at its shoulder."""
    outline = [
        (0.0, 0.0025),
        (radius * 0.52, 0.0),
        (radius * 0.58, 0.003),
        (radius * 0.72, rise * 0.72),
        (radius, rise),
        (radius * 0.985, rise + 0.0028),
        (radius * 0.72, rise * 0.72 + 0.003),
        (radius * 0.62, 0.0064),
        (0.0, 0.0058),
    ]

    def line(r0, r1):
        lift = [rise * (0.72 + (r - 0.72) / 0.265 * 0.28) + 0.0036 for r in (r0, r1)]
        return lathe([(radius * r0, lift[0]), (radius * r1, lift[1])], 28)

    return lathe(outline, 28), line(0.94, 0.985), line(0.80, 0.85)


def mitre():
    """A napkin folded to a bishop's mitre, standing on its plate."""
    rows, sides = [], 24
    for z, across, deep, cleft in (
        (0.0, 0.040, 0.026, 0.0),
        (0.028, 0.043, 0.027, 0.0),
        (0.062, 0.036, 0.022, 0.004),
        (0.092, 0.021, 0.013, 0.014),
        (0.116, 0.005, 0.004, 0.012),
    ):
        around = [2 * math.pi * k / sides for k in range(sides)]
        rows.append(
            [
                (across * math.cos(a), deep * math.sin(a), z - cleft * (1 - abs(math.sin(a))))
                for a in around
            ]
        )
    return loft(rows)


def cutlery(x, tines):
    """A knife or a fork beside a plate: its handle, its neck, its blade or its tines."""
    z = 0.0022
    handle = [(x, -0.095, z), (x, -0.045, z), (x, -0.006, z + 0.001)]
    made = [swept(handle, [0.0082, 0.0066, 0.0034], 8, 0.34)]
    if not tines:
        blade = [(x, -0.006, z), (x, 0.03, z), (x, 0.075, z), (x, 0.098, z)]
        return join(*made, swept(blade, [0.0034, 0.0088, 0.0092, 0.002], 8, 0.16))
    root = [(x, -0.006, z + 0.001), (x, 0.03, z + 0.002), (x, 0.05, z + 0.002)]
    made.append(swept(root, [0.0034, 0.0098, 0.0104], 8, 0.2))
    for k in range(4):
        at = x + (k - 1.5) * 0.0054
        tine = [(at, 0.046, z + 0.002), (at, 0.075, z + 0.003), (at, 0.096, z + 0.006)]
        made.append(swept(tine, [0.0018, 0.0016, 0.0008], 5))
    return join(*made)


def stemmed(high, wide):
    """A wine glass: its foot, its stem, its bowl, hollow."""
    outline = [
        (0.0, 0.0),
        (wide * 0.92, 0.0),
        (wide * 0.9, 0.0018),
        (0.0045, 0.0065),
        (0.0034, high * 0.24),
        (0.0052, high * 0.42),
        (wide * 0.72, high * 0.56),
        (wide, high * 0.76),
        (wide * 0.9, high),
    ]
    inner = [(wide * 0.86, high), (wide * 0.955, high * 0.76), (wide * 0.66, high * 0.58)]
    return lathe([*outline, *inner, (0.0, high * 0.475)], 16)


def rose_head(at, size, turn):
    """A blown rose: five petals about a shut heart."""
    rows, sides = [], 15
    for out, up, lobes in (
        (0.30, 0.00, 0.0),
        (0.86, 0.30, 0.05),
        (1.00, 0.62, 0.10),
        (0.80, 0.86, 0.12),
        (0.58, 0.74, 0.08),
        (0.50, 0.96, 0.10),
        (0.30, 0.86, 0.06),
        (0.16, 1.02, 0.0),
    ):
        row = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            r = size * (out + lobes * math.cos(5 * a + turn + 6.0 * out))
            row.append((at[0] + r * math.cos(a), at[1] + r * math.sin(a), at[2] + size * up))
        rows.append(row)
    return loft(rows)


def shade():
    """The lamp's rose silk, pleated on its wires, its foot in scallops: its outside and its inside."""
    sides, skins = 96, []
    for thick in (0.0, 0.0012):
        rows = []
        for z, r in ((0.0, 0.100), (0.014, 0.0945), (0.045, 0.078), (0.076, 0.0635), (0.1, 0.055)):
            row = []
            for k in range(sides):
                a = 2 * math.pi * k / sides
                pleat = 0.0011 if k % 2 else -0.0011
                hem = -0.0075 * abs(math.sin(4 * a)) if z == 0.0 else 0.0
                reach = r + pleat - thick
                row.append((reach * math.cos(a), reach * math.sin(a), z + hem))
            rows.append(row)
        skins.append(rows)
    outside, inside = skins
    return loft([*outside, *reversed(inside)], first=False, last=False)


def table_lamp():
    """A standard of cut crystal in gilt mounts, its bulb under a rose shade, by finish."""
    foot = [
        (0.0, 0.0),
        (0.046, 0.0),
        (0.047, 0.006),
        (0.034, 0.013),
        (0.016, 0.019),
        (0.010, 0.030),
    ]
    baluster = [
        (0.010, 0.036),
        (0.017, 0.050),
        (0.0205, 0.070),
        (0.018, 0.092),
        (0.0105, 0.116),
        (0.008, 0.138),
        (0.0, 0.140),
    ]
    gilt = [
        lathe([(0.0098, 0.028), (0.0128, 0.031), (0.0128, 0.035), (0.0098, 0.038)], 14),
        lathe(
            [
                (0.0, 0.136),
                (0.0105, 0.137),
                (0.0125, 0.143),
                (0.0085, 0.150),
                (0.0075, 0.176),
                (0.010, 0.180),
                (0.010, 0.198),
                (0.0, 0.200),
            ],
            14,
        ),
    ]
    # The gallery that carries the shade, off the bulb's holder.
    for k in range(3):
        a = 2 * math.pi * k / 3
        c, s = math.cos(a), math.sin(a)
        arm = [(c * 0.008, s * 0.008, 0.186), (c * 0.036, s * 0.036, 0.205)]
        gilt.append(tube([*arm, (c * 0.0535, s * 0.0535, 0.284)], 0.0012, 5))
    for r, z in ((0.0555, 0.2855), (0.0965, 0.1955)):
        gilt.append(lathe([(r, z - 0.002), (r + 0.002, z), (r, z + 0.002), (r - 0.002, z)], 40))
    bulb = [(0.0, 0.198), (0.009, 0.200), (0.0165, 0.222), (0.0165, 0.236), (0.009, 0.252)]
    made = {
        "Clear": lathe([*foot, *baluster], 10),
        "Brass": join(*gilt),
        "RoseSilk": join(move(shade(), (0.0, 0.0, 0.186)), lathe([*bulb, (0.0, 0.256)], 14)),
    }
    stood = Matrix.Translation((0.0, 0.0, CLOTH)) @ Matrix.Diagonal((1.04, 1.04, 1.2, 1.0))
    return {finish: move(bm, matrix=stood) for finish, bm in made.items()}


def laid(name, at, sides):
    """Covers on a dining table's cloth, one to each of its sides (0 before, then on by quarters)."""
    owner = part(name, at)
    bags = {finish: [lit] for finish, lit in table_lamp().items()}
    bags.update({finish: [] for finish in ("White", "Celadon", "Silver", "Linen", "Baize")})
    for side in sides:
        turn = Matrix.Rotation(math.radians(side * 90), 4, "Z")

        def put(finish, bm, x, y, z=0.0, turn=turn):
            bags[finish].append(move(move(bm, (x, y, CLOTH + z)), matrix=turn))

        for radius, rise, x, y in ((0.115, 0.017, 0.0, 0.0), (0.062, 0.010, -0.200, 0.072)):
            plate, gilt, green = china(radius, rise)
            put("White", plate, x, y - COVER_OFF)
            put("Brass", gilt, x, y - COVER_OFF)
            put("Celadon", green, x, y - COVER_OFF)
        put("Linen", mitre(), 0.0, -COVER_OFF, 0.0062)
        put("Silver", cutlery(-0.138, True), 0.0, -COVER_OFF)
        put("Silver", cutlery(0.136, False), 0.0, -COVER_OFF)
        put("Clear", stemmed(0.150, 0.032), 0.128, -COVER_OFF + 0.140)
        put("Clear", stemmed(0.120, 0.026), 0.186, -COVER_OFF + 0.112)
    for index in range(8):
        around = index * math.pi / 4 + 0.2
        c, s = math.cos(around), math.sin(around)
        high = CLOTH + 0.010 + 0.006 * (index % 2)
        bags["Linen"].append(rose_head((c * 0.071, s * 0.071, high), 0.0225, index * 1.7))
        for lean in (-0.42, 0.42):
            a = around + lean
            spine = [
                (math.cos(a) * r, math.sin(a) * r, CLOTH + z)
                for r, z in ((0.060, 0.006), (0.084, 0.017), (0.106, 0.004))
            ]
            green = leaf(spine, [0.004, 0.0135, 0.0008], (0.0, 0.0, 1.0), 0.0012, 0.2)
            bags["Baize"].append(green)
    for finish, made in bags.items():
        # The standard's ten cuts stay sharp, the glasses' sixteen sides round.
        mesh(owner, finish, join(*made), 30.0 if finish == "Clear" else 45.0)
    return owner


def covers_four(at):
    return laid("covers_four", at, range(4))


def covers_two(at):
    return laid("covers_two", at, (0, 2))


PARTS = [
    tub_chair,
    lounge_settee,
    lounge_table,
    wing_chair,
    club_chair,
    pedestal_table,
    salon_chair,
    cane_chair,
    cane_settee,
    round_table,
    palm_stand,
    bowl_light,
    tulip_cluster,
    holder_light,
    casement,
    casement_curtains,
    arched_casement,
    leaded_casement,
    stained_casement,
    stained_landfall,
    fireplace,
    smoking_fireplace,
    tapestry,
    upright_piano,
    grand_piano,
    covers_four,
    covers_two,
]


def build():
    clear()
    for index, make in enumerate(PARTS):
        make((index * SPACING, 0.0, 0.0))
    stage()
    print("salons: triangles", triangles())


build()
if bpy.data.filepath != OUT:
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("salons: saved", OUT)
