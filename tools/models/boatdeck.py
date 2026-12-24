"""What stands on the Titanic's boat deck, about her promenades' houses and on her bridge, built in Blender:
run it headless and it writes art/models/boatdeck/boatdeck.blend, which tools/export_assets.py exports as
assets/models/boatdeck.glb. Drawn from photographs of her and of the Olympic.

    blender -b --factory-startup -P tools/models/boatdeck.py

welin_davit: Welin's quadrant davit, its arm upright over a boat stowed under it: a tapered arm of I
section on a toothed quadrant that rolls along a rack bolted to the deck, the crank and the screw that
drive it, the upper block of its purchase, and the post whose sheave leads the fall to the pins it is
belayed on. Its pivot is on the deck at the deck's edge; it stands in toward -Y, HEAD in to its head and
TOE to its quadrant's toe. It stands at a boat's +X end, the boat toward -X: the game mirrors it for the
other, and draws the falls and the span from head to head as lines (quadrant_davits.rs).

fall_block: the purchase's lower block over the boat's ring, its hook in it. Its pivot is the middle of the
ring, a hook's length under it; the falls leave its top, FALL_BLOCK over the pivot.

house_window: a promenade house's window from outside: a teak casing about a light WIDE by HIGH, its sash
hinged in it, and over the light a flap hung by its head and propped ajar for air. Its pivot is the light's
middle on the wall; it stands out toward -Y. The glass lies where ports.py's does, for its broken one.

house_sash: the same light from inside: casing, sash and a sill board, no flap.

house_arch, house_tall: a public room's window from outside, HALL wide and high in its teak casing: arched
over nine panes, as her gymnasium's, her reading room's and her staircases', or square over two leaves and a
transom, as her lounge's and her smoking room's. Their pivot is on the wall at the middle of the glass's foot;
they stand out toward -Y. What breaks of one is under SPRING, its head whole.

storm_rail: a bay RAIL long of the rail along a house's wall, on a bracket at its middle. Its pivot is on the
wall behind its middle, as high as it; it stands out toward -Y.
storm_rail_end: what closes a run of them at +X: the rail turned in to a flange on the wall. Mirrored for -X.

bridge_board: the dark board under a window of her bridge's front, a white disc on it, in its white frame,
BOARD wide with half a post either side. Its pivot is on the deck at the wall under its middle; it stands out
toward -Y.

binnacle: a compass on its teak stand: a brass hood with a window in it, a lamp at its side, an iron ball
either side. Its pivot is on the deck under its middle; its window looks to -Y, to the helmsman.

compass_platform: her standard compass's own platform, over her lounge between her second and third funnels:
a floor FLOOR_UP high screened round, its compass in the middle of it, on four splayed legs braced across, a
ladder up to it from -Y. Its pivot is on the deck under its middle, its feet FEET across and along from it.

fan_hood: the hood over a fan's trunk before or abaft a funnel: quarter round, HOOD wide, long and high, its
dark mouth looking to -Y. Its pivot is on the roof under its middle.

collapsible_boat: Engelhardt's collapsible lifeboat, its canvas sides folded down, covered and lashed on its
chocks: FLOAT long and across. Its pivot is on the roof under its middle; it lies along X.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    boards,
    clear,
    cylinder,
    faced,
    fielded,
    handwheel,
    join,
    knob,
    lathe,
    loft,
    mesh,
    moulded,
    move,
    nut_on,
    part,
    prism,
    save,
    side_prism,
    slab,
    spline,
    stage,
    strand,
    triangles,
    tube,
)

# In from the deck's edge: the head, over a stowed boat's keel, and the quadrant's toe.
HEAD = 1.8
TOE = 3.12
TALL = 3.95
FALL_BLOCK = 0.36

# The quadrant: its centre and its radius to the teeth, rolling on a rack RACK over the deck.
HUB = (2.40, 1.30)
RADIUS = 1.17
RACK = 0.13

# The head's block (across, up), and the post that leads the fall (across, in), of a sheave so high.
BLOCK = (-0.20, 3.50)
POST = (-0.50, 2.94)
SHEAVE = 1.06

# A house's window: its light as ports.py's window_frame has it, the timber round it, the flap over it.
WIDE, HIGH = 0.55, 0.60
TIMBER = 0.105
FLAP = 0.17

# A public room's: its glass, where its arch springs or its transom lies, the timber round it.
HALL = (0.78, 1.19)
SPRING = 0.80
JAMB = 0.08
# How far a bar's ends are let into the sash.
HOUSED = 0.012

# A bay of the rail along a house, how far off the wall and how thick.
RAIL = 1.2
RAIL_OFF = 0.085
RAIL_ROUND = 0.021

# A board under a window of her bridge: from middle to middle, and how high.
BOARD = 0.92
BOARD_TALL = 1.12

# The compass's platform: its feet from its middle, its floor's half sizes and height, its screen.
FEET = (2.0, 1.75)
FLOOR = (0.93, 1.02)
FLOOR_UP = 2.80
SCREEN = 1.08
# Where its ladder's foot stands: out from its middle, on the lower roof abaft it.
LADDER = (-2.75, 0.80)

HOOD = (1.75, 1.90, 2.10)
SQUARE = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
FLOAT = (8.36, 2.44)


def at(x, inboard, z):
    return Vector((x, -inboard, z))


def rim_at(angle, radius=RADIUS):
    """A point of the quadrant, its angle from straight down toward inboard."""
    return HUB[0] + radius * math.sin(angle), HUB[1] - radius * math.cos(angle)


def filleted(corners, radii, steps=5):
    """A closed outline with its corners rounded; a radius of 0 leaves one sharp."""
    line, count = [], len(corners)
    for index, (corner, radius) in enumerate(zip(corners, radii)):
        here = Vector(corner)
        if radius <= 0.0:
            line.append(here)
            continue
        before = (Vector(corners[index - 1]) - here).normalized()
        after = (Vector(corners[(index + 1) % count]) - here).normalized()
        half = before.angle(after) / 2
        cut = min(radius / math.tan(half), 0.45 * (Vector(corners[index - 1]) - here).length)
        start, end = here + before * cut, here + after * cut
        for step in range(steps + 1):
            share = step / steps
            line.append(start.lerp(here, share).lerp(here.lerp(end, share), share))
    return line


def wide_at(z):
    """How broad the casting's flanges are, along her: broad at its foot, fine at its head."""
    return 0.235 - 0.080 * min(max((z - 1.0) / 2.9, 0.0), 1.0)


def flanged(line, thick, into):
    """A flange along a closed outline, so thick toward the side given, as broad as wide_at says."""
    rows, count = [], len(line)
    for index in [*range(count), 0]:
        along = (line[(index + 1) % count] - line[index - 1]).normalized()
        inner = line[index] + Vector((-along.y, along.x)) * thick * into
        half = wide_at(line[index].y) / 2
        rows.append(
            [
                at(-half, *line[index]),
                at(half, *line[index]),
                at(half - 0.004, *inner),
                at(-half + 0.004, *inner),
            ]
        )
    return loft(rows, first=False, last=False)


def webbed(outer, hole, thick):
    """The plate between the flanges, its window left open: a skin to either side."""
    bm = bmesh.new()
    for x in (-thick / 2, thick / 2):
        edges = []
        for line in (outer, hole):
            verts = [bm.verts.new(at(x, *point)) for point in line]
            edges += [bm.edges.new((verts[k - 1], verts[k])) for k in range(len(verts))]
        made = bmesh.ops.triangle_fill(bm, use_beauty=True, edges=edges)["geom"]
        for face in (item for item in made if isinstance(item, bmesh.types.BMFace)):
            if face.normal.x * x < 0.0:
                face.normal_flip()
    return faced(
        bm, lambda face: Vector((math.copysign(1.0, face.calc_center_median().x), 0.0, 0.0))
    )


def arm():
    """The one casting: a tapered arm on a quadrant with a window through it, flanged all round."""
    toe = math.asin((TOE - 0.02 - HUB[0]) / RADIUS)
    arc = [-0.075 + (toe + 0.075) * k / 14 for k in range(15)]
    outboard = [(1.715, 3.86), (1.80, 3.50), (1.925, 3.02), (2.08, 2.36), (2.205, 1.70)]
    outboard += [(2.275, 1.12), (2.30, 0.60), rim_at(arc[0])]
    inboard = [(2.665, 1.09), (2.61, 1.50), (2.505, 1.98), (2.35, 2.56), (2.175, 3.10)]
    inboard += [(2.015, 3.55), (1.895, 3.86)]
    bend = filleted(
        [(3.085, 0.40), (3.085, 0.56), (2.665, 1.04), (2.615, 1.48)], [0, 0.04, 0.10, 0]
    )
    head = [math.pi * k / 10 for k in range(1, 10)]
    outer = [Vector(p[:2]) for p in spline([(*p, 0.0) for p in outboard], 3)]
    outer += [Vector(rim_at(a)) for a in arc[1:]]
    outer += bend[1:-1]
    outer += [Vector(p[:2]) for p in spline([(*p, 0.0) for p in inboard[1:]], 3)]
    outer += [Vector((1.805 + 0.09 * math.cos(a), 3.86 + 0.09 * math.sin(a))) for a in head]
    foot = [rim_at(a, RADIUS - 0.125) for a in (0.115, 0.22, 0.33, 0.44, 0.52)]
    corners = [(2.515, 0.90), *foot, (2.88, 0.52)]
    hole = filleted(corners, [0.05, 0.05, 0, 0, 0, 0.03, 0.04])
    body = join(flanged(outer, 0.034, 1), flanged(hole, 0.026, -1), webbed(outer, hole, 0.044))
    boss = move(cylinder(0.075, 0.20, 20, "X", 0.008), at(0.0, 1.805, 3.86))
    return join(body, boss), arc


def teeth(arc):
    """The quadrant's teeth, and the rack's they roll into."""
    made = []
    for k in range(26):
        angle = arc[0] + (arc[-1] - arc[0]) * (k + 0.5) / 26
        inboard, z = rim_at(angle, RADIUS - 0.004)
        tooth = slab(-0.055, 0.055, -0.0105, 0.0105, -0.016, 0.012, 0.003)
        tooth = move(tooth, matrix=Matrix.Rotation(-angle, 4, "X"))
        made.append(move(tooth, at(0.0, inboard, z)))
    for k in range(27):
        inboard = 1.82 + k * 0.048
        crest = [(-0.017, 0.0), (0.017, 0.0), (0.008, 0.028), (-0.008, 0.028)]
        tooth = prism([(a, b) for a, b in crest], 0.11, "X", 0.0)
        made.append(move(tooth, at(0.0, inboard, RACK - 0.045)))
    return join(*made)


def bed():
    """The rack's bed on the deck: a plate, a rail either side of the teeth, its ends stopped, bolted down."""
    made = [slab(-0.26, 0.26, -3.14, -1.70, 0.0, 0.018, 0.004)]
    for side in (-1, 1):
        x = side * 0.15
        made.append(slab(x - 0.026, x + 0.026, -3.13, -1.72, 0.018, RACK + 0.02, 0.006))
        for inboard in (1.80, 2.12, 2.44, 2.76, 3.06):
            made.append(
                move(nut_on((0.0, 0.0, 0.0), 0.034, 0.016), at(side * 0.215, inboard, 0.018))
            )
            web = [(0.0, 0.0), (0.075, 0.0), (0.0, -0.09)]
            gusset = prism([(a * side, b) for a, b in web], 0.014, "Y", 0.0)
            made.append(move(gusset, at(x + side * 0.024, inboard + 0.08, 0.018)))
    made.append(slab(-0.124, 0.124, -3.14, -3.10, 0.018, RACK + 0.05, 0.006))
    made.append(slab(-0.124, 0.124, -1.74, -1.70, 0.018, RACK + 0.05, 0.006))
    made.append(slab(-0.12, 0.12, -3.10, -1.74, 0.018, RACK - 0.045, 0.002))
    return join(*made)


def drive():
    """The screw through its trunnion on the arm, its bevel box on the bed, and the crank a seaman turns."""
    foot, nut = at(0.0, 2.98, 0.30), at(0.0, 2.52, 0.77)
    way = (nut - foot).normalized()
    made = [
        move(slab(-0.095, 0.095, -0.075, 0.075, 0.0, 0.25, 0.012), at(0.0, 2.96, RACK + 0.02)),
        tube([foot, nut + way * 0.10], 0.021, 10),
        move(cylinder(0.052, 0.26, 16, "X", 0.006), nut),
    ]
    for k in range(18):
        turn = foot + way * (0.12 + k * 0.034)
        made.append(tube([turn - way * 0.005, turn + way * 0.005], 0.027, 10))
    made.append(tube([at(-0.09, 2.96, 0.32), at(-0.245, 2.96, 0.32)], 0.014, 8))
    rim, arms, hub = handwheel(0.155, 5, 0.011)
    side = Matrix.Translation(at(-0.245, 2.96, 0.32)) @ Matrix.Rotation(-math.pi / 2, 4, "Y")
    wheel = move(join(rim, *arms, hub), matrix=side)
    return join(*made), wheel


def sheave(radius, wide):
    """A grooved wheel on its pin, its axis along X."""
    half = wide / 2
    outline = [
        (0.0, -half * 1.25),
        (0.026, -half * 1.25),
        (0.028, -half * 0.75),
        (radius * 0.78, -half * 0.6),
        (radius * 0.86, -half),
        (radius, -half),
        (radius * 0.90, 0.0),
        (radius, half),
        (radius * 0.86, half),
        (radius * 0.78, half * 0.6),
        (0.028, half * 0.75),
        (0.026, half * 1.25),
        (0.0, half * 1.25),
    ]
    return lathe(outline, 26, "X")


def post():
    """The lead post: a flared cast column, the sheave between its cheeks, two pins to belay on."""
    x, inboard = POST
    column = [
        (0.0, 0.0),
        (0.135, 0.0),
        (0.135, 0.018),
        (0.092, 0.045),
        (0.060, 0.16),
        (0.047, 0.40),
        (0.043, 0.80),
        (0.055, 0.835),
        (0.055, 0.86),
        (0.0, 0.862),
    ]
    white = [move(lathe(column, 20), at(x, inboard, 0.0))]
    for side in (-1, 1):
        cheek = slab(-0.007, 0.007, -0.042, 0.042, 0.83, 1.12, 0.005)
        white.append(move(cheek, at(x + side * 0.047, inboard, 0.0)))
    white.append(move(sheave(0.165, 0.052), at(x, inboard, SHEAVE)))
    iron = [tube([at(x - 0.17, inboard, 0.50), at(x + 0.17, inboard, 0.50)], 0.013, 8)]
    iron.append(tube([at(x - 0.075, inboard, SHEAVE), at(x + 0.075, inboard, SHEAVE)], 0.013, 10))
    return join(*white), join(*iron)


def block(centre, tall, wide):
    """A wooden block of three sheaves, its shell painted, an iron strop round it with an eye over it."""
    deep, rows = wide * 0.78, []
    for z, share in (
        (-0.5, 0.55),
        (-0.42, 0.86),
        (-0.2, 1.0),
        (0.2, 1.0),
        (0.42, 0.86),
        (0.5, 0.55),
    ):
        a, b = wide / 2, deep / 2 * share
        soft = 0.012
        ring = [(-a, -b + soft), (-a + soft, -b), (a - soft, -b), (a, -b + soft)]
        ring += [(x * -1, y * -1) for x, y in ring]
        rows.append([Vector((x, y, z * tall)) + centre for x, y in ring])
    shell = loft(rows)
    strop = []
    for side in (-1, 1):
        x = side * (wide / 2 + 0.005)
        bar = slab(x - 0.005, x + 0.005, -0.017, 0.017, -tall * 0.44, tall * 0.60, 0.002)
        strop.append(move(bar, centre))
    top = slab(-wide / 2 - 0.01, wide / 2 + 0.01, -0.017, 0.017, tall * 0.57, tall * 0.62, 0.002)
    strop.append(move(top, centre))
    return shell, join(*strop)


def hooked(crown, reach):
    """A hook under a block, its bill turned up."""
    line = [(0.0, 0.0), (0.0, -0.45), (0.28, -0.80), (0.0, -1.0), (-0.24, -0.80), (-0.26, -0.62)]
    return tube(spline([crown + Vector((x, 0.0, z)) * reach for x, z in line], 3), 0.011, 8)


def head_block():
    """The upper block, shackled to the eye through the arm's head."""
    x, up = BLOCK
    middle = at(x, HEAD, up)
    shell, strop = block(middle, 0.30, 0.165)
    crown, eye = middle + Vector((0.0, 0.0, 0.18)), at(-0.10, HEAD, TALL - 0.09)
    shackle = tube([crown, (crown + eye) / 2 + Vector((-0.02, 0.0, 0.03)), eye], 0.013, 8)
    return shell, join(strop, shackle)


def belayed():
    """The fall's end: down off the sheave, turned about the pins in figures of eight, hung in a coil."""
    x, inboard = POST
    down = [at(x, inboard + 0.165, SHEAVE), at(x + 0.02, inboard + 0.10, 0.52)]
    ropes, turns = [strand(down, 0.0115)], []
    for k in range(49):
        a = k / 48 * 2 * math.pi * 4
        z = 0.50 + 0.035 * math.sin(2 * a + 0.6) + 0.012 * (k / 48)
        turns.append(at(x + 0.125 * math.sin(a), inboard + 0.052 * math.sin(2 * a) + 0.02, z))
    ropes.append(strand(turns, 0.0115))
    for loop in range(4):
        wide, long = 0.085 + 0.008 * loop, 0.17 + 0.012 * (loop % 3)
        ring = []
        for k in range(17):
            a = 2 * math.pi * k / 16
            z = 0.45 - long + long * math.cos(a)
            ring.append(at(x + wide * math.sin(a), inboard + 0.06 + 0.014 * loop, z))
        ropes.append(strand(ring, 0.0115))
    return join(*ropes)


def welin_davit(where):
    owner = part("welin_davit", where)
    casting, arc = arm()
    gear, wheel = drive()
    column, pins = post()
    shell, strop = head_block()
    mesh(owner, "White", join(casting, column, shell), 32.0)
    mesh(owner, "Iron", join(teeth(arc), bed(), gear, wheel, pins, strop), 35.0)
    mesh(owner, "Hemp", belayed(), 60.0)
    return owner


def fall_block(where):
    owner = part("fall_block", where)
    shell, strop = block(Vector((0.0, 0.0, FALL_BLOCK - 0.125)), 0.25, 0.165)
    hook = hooked(Vector((0.0, 0.0, FALL_BLOCK - 0.24)), 0.125)
    ring = [
        (
            0.034 * math.cos(2 * math.pi * k / 14),
            0.0,
            -0.004 + 0.034 * math.sin(2 * math.pi * k / 14),
        )
        for k in range(14)
    ]
    mesh(owner, "White", shell, 32.0)
    mesh(owner, "Iron", join(strop, hook, tube(ring, 0.0095, 6, closed=True)), 35.0)
    return owner


def light():
    """The glass of a house's window, as far off the wall as ports.py's."""
    x, z = WIDE / 2 + 0.004, HIGH / 2 + 0.004
    return move(prism([(-x, -z), (x, -z), (x, z), (-x, z)], 0.002, "-Y"), (0.0, -0.005, 0.0))


def jamb(casing, border):
    """The timber beside a light, as (in, out): its casing's face, a shadow's gap, the sash and its bead."""
    sash = border - 0.047
    return [
        (0.0, 0.0),
        (0.0, casing - 0.004),
        (0.004, casing),
        (sash - 0.006, casing),
        (sash - 0.003, casing - 0.013),
        (sash, casing - 0.013),
        (sash + 0.002, casing + 0.010),
        (sash + 0.006, casing + 0.014),
        (border - 0.012, casing + 0.014),
        (border - 0.005, casing + 0.004),
        (border, 0.012),
        (border, 0.003),
    ]


def casement(casing, border):
    x, z = WIDE / 2 + border, HIGH / 2 + border
    return moulded(-x, x, -z, z, jamb(casing, border))


def fastener(z, face):
    """A casement's brass fastener: its plate and its handle turned down."""
    x = WIDE / 2 + 0.021
    plate = slab(x - 0.009, x + 0.009, -face - 0.003, -face, z - 0.035, z + 0.035, 0.001)
    line = [
        (x, -face, z),
        (x, -face - 0.018, z),
        (x, -face - 0.022, z - 0.012),
        (x, -face - 0.022, z - 0.065),
    ]
    return join(plate, tube(line, 0.0045, 6))


def house_window(where):
    owner = part("house_window", where)
    x, foot, head = WIDE / 2 + TIMBER, -HIGH / 2 - TIMBER, HIGH / 2 + TIMBER
    top = head + FLAP
    wood = [casement(0.026, TIMBER)]
    for side in (-1, 1):
        wood.append(slab(side * x, side * (x - 0.05), -0.026, 0.0, head - 0.002, top, 0.003))
    wood.append(slab(-x - 0.012, x + 0.012, -0.05, 0.0, top - 0.002, top + 0.03, 0.006))
    wood.append(slab(-x - 0.015, x + 0.015, -0.055, 0.0, foot - 0.032, foot + 0.002, 0.008))
    # The flap, swung out from its head on two butts, and what is dark behind it.
    flap = slab(-x + 0.054, x - 0.054, -0.016, 0.0, -FLAP + 0.012, 0.0, 0.003)
    ribs = [
        slab(-x + 0.09, x - 0.09, -0.021, -0.014, z, z + 0.022, 0.003)
        for z in (-0.128, -0.085, -0.042)
    ]
    swung = Matrix.Translation((0.0, -0.010, top - 0.006)) @ Matrix.Rotation(
        math.radians(-17), 4, "X"
    )
    wood.append(move(join(flap, *ribs), matrix=swung))
    mesh(owner, "Wood", join(*wood), 40.0)
    gap = [(-x + 0.05, head), (x - 0.05, head), (x - 0.05, top), (-x + 0.05, top)]
    mesh(owner, "Bore", move(prism(gap, 0.002, "-Y"), (0.0, -0.003, 0.0)))
    mesh(owner, "Dark", light())
    brass = [fastener(-0.02, 0.040)]
    for side in (-1, 1):
        brass.append(
            slab(
                side * 0.18 - 0.022,
                side * 0.18 + 0.022,
                -0.030,
                -0.006,
                top - 0.022,
                top - 0.004,
                0.002,
            )
        )
        stay = [
            (side * (x - 0.047), -0.024, head + 0.05),
            (side * (x - 0.052), -0.055, head + 0.03),
        ]
        brass.append(tube(stay, 0.004, 6))
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def house_sash(where):
    owner = part("house_sash", where)
    border = 0.09
    x, foot = WIDE / 2 + border, -HIGH / 2 - border
    sill = slab(-x - 0.02, x + 0.02, -0.065, 0.0, foot - 0.024, foot + 0.002, 0.007)
    mesh(owner, "Wood", join(casement(0.016, border), sill), 40.0)
    mesh(owner, "Dark", light())
    mesh(owner, "Brass", fastener(-0.02, 0.030), 40.0)
    return owner


def arched(out):
    """The edge of an arched light so far out of its glass, as (x, z), from its left foot over its crown."""
    half = HALL[0] / 2 + out
    turns = [math.pi * step / 32 for step in range(1, 32)]
    head = [(-half * math.cos(turn), SPRING + half * math.sin(turn)) for turn in turns]
    return [(-half, -out), (-half, SPRING), *head, (half, SPRING), (half, -out)]


def square(out):
    half, head = HALL[0] / 2 + out, HALL[1] + out
    return [(-half, -out), (-half, head), (half, head), (half, -out)]


def hall_window(name, where, edge, bars):
    """A public room's window: a casing, a sash and a sill round a light, and bars across it, each a
    hair prouder than the one before, as (x0, x1, z0, z1)."""
    owner = part(name, where)
    loops = [[(x, -out, z) for x, z in edge(JAMB - inward)] for inward, out in jamb(0.030, JAMB)]
    wood = [faced(loft(loops, first=False, last=False), lambda face: (0.0, -1.0, 0.0))]
    x = HALL[0] / 2 + JAMB + 0.015
    wood.append(slab(-x, x, -0.060, 0.0, -JAMB - 0.032, -JAMB + 0.002, 0.008))
    for index, (x0, x1, z0, z1) in enumerate(bars):
        wood.append(slab(x0, x1, -0.030 - 0.0015 * index, -0.004, z0, z1, 0.004))
    mesh(owner, "Wood", join(*wood), 40.0)
    pane = prism(edge(0.004), 0.002, "-Y")
    mesh(owner, "Dark", move(pane, (0.0, -0.005, 0.0)))
    return owner


def house_arch(where):
    half, thin, third = HALL[0] / 2 + HOUSED, 0.011, SPRING / 3
    bars = [(x - thin, x + thin, -HOUSED, SPRING) for x in (-HALL[0] / 6, HALL[0] / 6)]
    bars += [(-half, half, z - thin, z + thin) for z in (third, 2 * third)]
    bars.append((-half, half, SPRING - 0.018, SPRING + 0.018))
    return hall_window("house_arch", where, arched, bars)


def house_tall(where):
    half, head = HALL[0] / 2 + HOUSED, HALL[1] + HOUSED
    bars = [(-0.030, 0.030, -HOUSED, SPRING), (-0.014, 0.014, SPRING, head)]
    bars.append((-half, half, SPRING - 0.026, SPRING + 0.026))
    return hall_window("house_tall", where, square, bars)


def bracket(x):
    """A rail's bracket: a flange screwed to the wall, an arm out and up under the rail."""
    flange = move(cylinder(0.034, 0.008, 18, "-Y", 0.002), (x, 0.0, -0.045))
    line = [(x, 0.0, -0.045), (x, -0.045, -0.050), (x, -0.075, -0.040), (x, -RAIL_OFF, -0.012)]
    arm = tube(spline(line, 3), 0.0095, 8)
    saddle = slab(x - 0.024, x + 0.024, -RAIL_OFF - 0.013, -RAIL_OFF + 0.013, -0.027, -0.018, 0.002)
    screws = [
        move(
            cylinder(0.0045, 0.003, 8, "-Y"),
            (x + 0.022 * math.cos(a), -0.008, -0.045 + 0.022 * math.sin(a)),
        )
        for a in (math.pi / 2, math.pi * 7 / 6, math.pi * 11 / 6)
    ]
    return join(flange, arm, saddle, *screws)


def storm_rail(where):
    owner = part("storm_rail", where)
    rail = tube([(-RAIL / 2, -RAIL_OFF, 0.0), (RAIL / 2, -RAIL_OFF, 0.0)], RAIL_ROUND, 14)
    mesh(owner, "Wood", rail, 50.0)
    mesh(owner, "Iron", bracket(0.0), 40.0)
    return owner


def storm_rail_end(where):
    owner = part("storm_rail_end", where)
    turn = [(0.0, -RAIL_OFF, 0.0), (0.05, -RAIL_OFF, 0.0)]
    turn += [
        (0.05 + 0.05 * math.sin(a), -RAIL_OFF + 0.05 * (1 - math.cos(a)), 0.0)
        for a in (0.4, 0.8, 1.2, 1.57)
    ]
    turn.append((0.10, -0.006, 0.0))
    mesh(owner, "Wood", tube(turn, RAIL_ROUND, 14), 50.0)
    mesh(owner, "Iron", move(cylinder(0.042, 0.009, 20, "-Y", 0.002), (0.10, 0.0, 0.0)), 40.0)
    return owner


def bridge_board(where):
    owner = part("bridge_board", where)
    half, post = BOARD / 2, 0.055
    white = [
        slab(-half, -half + post, -0.045, 0.0, 0.0, BOARD_TALL + 0.02, 0.004),
        slab(half - post, half, -0.045, 0.0, 0.0, BOARD_TALL + 0.02, 0.004),
        slab(-half + post, half - post, -0.036, 0.0, BOARD_TALL - 0.05, BOARD_TALL + 0.02, 0.004),
        slab(-half + post, half - post, -0.036, 0.0, 0.0, 0.16, 0.004),
        move(cylinder(0.082, 0.010, 28, "-Y", 0.003), (0.0, -0.020, 0.62)),
    ]
    mesh(owner, "White", join(*white), 40.0)
    x, low, high = half - post, 0.16, BOARD_TALL - 0.05
    profile = [(0.0, 0.0), (0.0, 0.026), (0.022, 0.026), (0.030, 0.016), (0.032, 0.016)]
    board = moulded(-x, x, low, high, profile, filled=True)
    mesh(owner, "Iron", board, 40.0)
    return owner


def octagon(radius, z):
    turned = [math.pi / 8 + math.pi / 4 * k for k in range(8)]
    reach = radius / math.cos(math.pi / 8)
    return [(reach * math.cos(a), reach * math.sin(a), z) for a in turned]


def binnacle(where):
    owner = part("binnacle", where)
    rings = [
        (0.215, 0.0),
        (0.215, 0.05),
        (0.195, 0.07),
        (0.175, 0.09),
        (0.150, 0.72),
        (0.172, 0.76),
        (0.172, 0.80),
    ]
    stand = loft([octagon(r, z) for r, z in rings])
    door = move(fielded(-0.052, 0.052, 0.20, 0.64), (0.0, -0.166, 0.0))
    lean = Matrix.Rotation(math.atan2(0.025, 0.63), 4, "X")
    mesh(owner, "Wood", join(stand, move(door, matrix=lean)), 35.0)
    hood = [
        (0.182, 0.80),
        (0.186, 0.81),
        (0.186, 0.86),
        (0.176, 0.875),
        (0.168, 0.96),
        (0.158, 1.02),
        (0.135, 1.09),
        (0.100, 1.145),
        (0.055, 1.175),
        (0.030, 1.182),
        (0.030, 1.20),
        (0.020, 1.215),
        (0.0, 1.222),
    ]
    brass = [lathe(hood, 32)]
    # The window's frame, the lamp's box and its lid, the arms that carry the balls.
    brass.append(slab(-0.062, 0.062, -0.178, -0.10, 0.905, 1.025, 0.010, 2))
    brass.append(slab(0.150, 0.215, -0.045, 0.045, 0.885, 1.00, 0.008, 2))
    brass.append(move(cylinder(0.022, 0.035, 14, "Z", 0.004), (0.185, 0.0, 1.00)))
    for side in (-1, 1):
        arm = [(side * 0.15, 0.03, 0.835), (side * 0.27, 0.03, 0.835), (side * 0.30, 0.03, 0.85)]
        brass.append(tube(arm, 0.014, 10))
        brass.append(move(cylinder(0.034, 0.014, 16, "Z", 0.003), (side * 0.30, 0.03, 0.848)))
    brass.append(move(knob(0.011), (0.035, -0.170, 0.44)))
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Opal", slab(-0.046, 0.046, -0.181, -0.17, 0.92, 1.01, 0.004))
    balls = [move(ball(0.082), (side * 0.30, 0.03, 0.935)) for side in (-1, 1)]
    mesh(owner, "Iron", join(*balls), 60.0)
    return owner


def standard_compass(z):
    """The compass her course is set by, on its pillar: the pillar of wood, the hood of brass."""
    pillar = [(0.19, 0.0), (0.19, 0.05), (0.15, 0.09), (0.13, 0.98), (0.16, 1.02), (0.16, 1.06)]
    wood = loft([octagon(radius, z + up) for radius, up in pillar])
    hood = [
        (0.172, 1.06),
        (0.176, 1.07),
        (0.176, 1.13),
        (0.164, 1.15),
        (0.158, 1.28),
        (0.136, 1.40),
        (0.095, 1.48),
        (0.045, 1.52),
        (0.022, 1.53),
        (0.020, 1.56),
        (0.0, 1.565),
    ]
    brass = [move(lathe(hood, 28), (0.0, 0.0, z))]
    brass.append(slab(-0.058, 0.058, -0.172, -0.10, z + 1.18, z + 1.31, 0.010, 2))
    return wood, join(*brass)


def between(x, side, foot):
    """On a leg of the platform's, so far down it: 0 at the floor, 1 at its foot."""
    head = (FLOOR[0] - 0.10, FLOOR[1] - 0.10, FLOOR_UP)
    ends = [(x * head[0], side * head[1], head[2]), (x * FEET[0], side * FEET[1], 0.0)]
    return Vector(ends[0]).lerp(Vector(ends[1]), foot)


def compass_platform(where):
    owner = part("compass_platform", where)
    (wide, long), white, wood = FLOOR, [], []
    corners = [(x, side) for x in (-1, 1) for side in (-1, 1)]
    for x, side in corners:
        rows = []
        for foot in (0.0, 1.0):
            middle = between(x, side, foot)
            rows.append([middle + Vector((a * 0.085, b * 0.085, 0.0)) for a, b in SQUARE])
        white.append(loft(rows))
        foot = between(x, side, 1.0)
        white.append(
            slab(foot.x - 0.17, foot.x + 0.17, foot.y - 0.17, foot.y + 0.17, 0.0, 0.03, 0.005)
        )
    # Braced across on every side, from by each foot to under the floor at the next leg's head.
    for x, side in corners:
        for other in ((-x, side), (x, -side)):
            ends = [between(x, side, 0.90), between(*other, 0.10)]
            white.append(tube(ends, 0.016, 8))
    white.append(slab(-wide, wide, -long, long, FLOOR_UP - 0.02, FLOOR_UP + 0.12, 0.008))
    top = FLOOR_UP + 0.12
    wood.append(boards(-wide + 0.02, wide - 0.02, -long + 0.02, long - 0.02, top, top + 0.03, 13))
    # Its screen of white boards, open where the ladder comes up, under a teak rail: the runs across
    # butt against those along it.
    door, thick, rise = 0.30, 0.03, top + SCREEN
    for x in (-wide, wide - thick):
        white.append(slab(x, x + thick, -long, long, top, rise, 0.004))
        cap = (x - 0.02, x + thick + 0.02, -long - 0.02, long + 0.02)
        wood.append(slab(*cap, rise, rise + 0.045, 0.010, 2))
    inner = wide - thick
    for x0, x1, y in ((-inner, inner, long - thick), (-inner, -door, -long), (door, inner, -long)):
        white.append(slab(x0, x1, y, y + thick, top, rise, 0.004))
        cap = (max(x0, 0.02 - inner), min(x1, inner - 0.02), y - 0.02, y + thick + 0.02)
        wood.append(slab(*cap, rise, rise + 0.045, 0.010, 2))
    # Its ladder, a rail either side turned down to the roof at its foot.
    (out, low), rungs = LADDER, 8
    foot, head = Vector((0.0, out, low)), Vector((0.0, -long, top))
    for x in (-0.29, 0.29):
        lift = Vector((x, 0.0, 0.0))
        board = [
            [end + lift + Vector((a * 0.018, 0.0, b * 0.085)) for a, b in SQUARE]
            for end in (foot + Vector((0.0, 0.0, 0.05)), head - Vector((0.0, 0.0, 0.08)))
        ]
        white.append(loft(board))
        rail = [
            foot + lift + Vector((0.0, -0.06, 0.02)),
            foot + lift + Vector((0.0, -0.16, 0.50)),
            foot + lift + Vector((0.0, 0.02, 0.98)),
            foot.lerp(head, 0.5) + lift + Vector((0.0, 0.0, 0.98)),
            head + lift + Vector((0.0, 0.0, 0.98)),
        ]
        white.append(tube(spline(rail, 5), 0.017, 10))
    for rung in range(1, rungs + 1):
        at_ = foot.lerp(head, rung / (rungs + 1))
        wood.append(slab(-0.28, 0.28, at_.y - 0.10, at_.y + 0.10, at_.z, at_.z + 0.03, 0.005))
    pillar, hood = standard_compass(top + 0.03)
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Wood", join(*wood, pillar), 35.0)
    mesh(owner, "Brass", hood, 40.0)
    return owner


def fan_hood(where):
    owner = part("fan_hood", where)
    (wide, long, high), low = HOOD, 0.40
    x, front, sill, thick = wide / 2, -long / 2, 0.50, 0.03
    curve = []
    for k in range(17):
        a = math.pi / 2 * k / 16
        curve.append((front + long * math.sin(a), low + (high - low) * math.cos(a)))
    outline = [*curve, (long / 2, 0.0), (front + 0.30, 0.0), (front + 0.30, high * 0.93)]
    # The trunk and the quarter round over it, solid behind its mouth; its cheeks run on to the front.
    white = [side_prism(outline, wide - 2 * thick, 0.0, 0.0)]
    cheek = [*curve, (long / 2, 0.0), (front, 0.0)]
    for side in (-1, 1):
        white.append(side_prism(cheek, thick, side * (x - thick / 2), 0.006))
    roof = [(y, z) for y, z in curve if y < front + 0.32]
    roof += [(y, z - 0.03) for y, z in reversed(roof)]
    white.append(side_prism(roof, wide - 2 * thick + 0.004, 0.0, 0.0))
    white.append(slab(-x + thick, x - thick, front, front + thick, 0.0, sill, 0.004))
    # The angle bars about its mouth and its foot, and two up the mouth itself.
    white.append(
        slab(-x - 0.012, x + 0.012, front - 0.016, front + 0.03, high - 0.075, high + 0.012)
    )
    white.append(
        slab(-x - 0.012, x + 0.012, front - 0.016, front + 0.03, sill - 0.045, sill + 0.012)
    )
    for bar in (-x + 0.02, -wide / 6, wide / 6, x - 0.02):
        white.append(slab(bar - 0.026, bar + 0.026, front - 0.012, front + 0.02, sill, high - 0.05))
    skirt = 0.035
    for x0, x1, y0, y1 in (
        (-x - skirt, x + skirt, front - skirt, front),
        (-x - skirt, x + skirt, long / 2, long / 2 + skirt),
        (-x - skirt, -x, front, long / 2),
        (x, x + skirt, front, long / 2),
    ):
        white.append(slab(x0, x1, y0, y1, 0.0, 0.07, 0.006))
    dark = [
        (-x + thick, sill),
        (x - thick, sill),
        (x - thick, high - 0.04),
        (-x + thick, high - 0.04),
    ]
    hole = move(prism(dark, 0.004, "-Y"), (0.0, front + 0.296, 0.0))
    mesh(owner, "White", join(*white), 35.0)
    mesh(owner, "Bore", hole, 35.0)
    return owner


def float_at(u):
    """The collapsible's half beam, its keel and its gunwale at a share of its half length."""
    half = FLOAT[1] / 2 * max(1.0 - abs(u) ** 3.0, 0.0) ** 0.60
    return max(half, 0.035), 0.16 + 0.15 * abs(u) ** 3.0, 0.60 + 0.11 * u * u


def collapsible_boat(where):
    owner = part("collapsible_boat", where)
    stations = [math.sin(math.pi / 2 * k / 24) for k in range(-24, 25)]
    hull, cover, strake = [], [], [[], []]
    for u in stations:
        x, (half, keel, side) = u * FLOAT[0] / 2, float_at(u)
        bilge = [(0.0, 0.0), (0.50, 0.0), (0.80, 0.045), (0.95, 0.16), (1.0, 0.34)]
        line = [(half * a, min(keel + up, side)) for a, up in bilge] + [(half, side)]
        hull.append([(x, y, z) for y, z in line[:0:-1]] + [(x, -y, z) for y, z in line])
        crown = 0.17 * min(half / 0.7, 1.0)
        over = [(-1.02, -0.07), (-1.02, 0.03), (-0.72, 0.45), (-0.34, 0.86), (0.0, 1.0)]
        over += [(-a, up) for a, up in over[-2::-1]]
        cover.append([(x * 1.002, half * a, side + 0.03 + crown * up) for a, up in over])
        if abs(u) < 0.999:
            for way, line in zip((-1, 1), strake):
                line.append((x, way * (half + 0.012), side - 0.05))
    white = [loft(hull)]
    canvas = [loft(cover)]
    end = FLOAT[0] / 2 + 0.02
    bow, stern = [(way * end, 0.0, float_at(1.0)[2] - 0.05) for way in (1, -1)]
    wood = [tube([stern, *strake[0], bow, *strake[1][::-1]], 0.034, 8, closed=True)]
    # Lashed down over its cover to the roof's eyes, six times along it.
    for x in (-3.1, -1.9, -0.65, 0.65, 1.9, 3.1):
        half, _, side = float_at(x / (FLOAT[0] / 2))
        lash = [
            (x, -half - 0.05, 0.02),
            (x, -half - 0.05, side - 0.03),
            (x, -half * 0.72, side + 0.145),
        ]
        lash += [(x, -half * 0.34, side + 0.205), (x, 0.0, side + 0.222)]
        lash += [(a, -b, c) for a, b, c in lash[-2::-1]]
        canvas.append(strand(lash, 0.011))
    for x in (-2.5, 0.0, 2.5):
        half = float_at(x / (FLOAT[0] / 2))[0]
        wood.append(slab(x - 0.09, x + 0.09, -half * 0.92, half * 0.92, 0.0, 0.19, 0.012))
    mesh(owner, "White", join(*white), 45.0)
    mesh(owner, "Canvas", join(*canvas), 50.0)
    mesh(owner, "Wood", join(*wood), 45.0)
    return owner


def ball(radius):
    turned = [
        (radius * math.sin(math.pi * k / 12), -radius * math.cos(math.pi * k / 12))
        for k in range(13)
    ]
    return lathe(turned, 24)


PARTS = (
    (welin_davit, (0.0, 0.0, 0.0)),
    (fall_block, (1.5, 0.0, 0.0)),
    (house_window, (3.0, 0.0, 1.5)),
    (house_sash, (4.2, 0.0, 1.5)),
    (house_arch, (3.0, 0.0, 3.0)),
    (house_tall, (4.4, 0.0, 3.0)),
    (storm_rail, (3.4, 0.0, 0.8)),
    (storm_rail_end, (4.6, 0.0, 0.8)),
    (bridge_board, (6.0, 0.0, 0.0)),
    (binnacle, (7.4, 0.0, 0.0)),
    (compass_platform, (12.0, 0.0, 0.0)),
    (fan_hood, (16.5, 0.0, 0.0)),
    (collapsible_boat, (4.0, 5.0, 0.0)),
)

clear()
stage()
for make, place in PARTS:
    make(place)
print(triangles())
if bpy.app.background:
    save("boatdeck")
