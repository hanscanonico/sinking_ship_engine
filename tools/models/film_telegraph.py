"""The film's engine telegraph (film.py): its enamelled dials to be read close to, and its lever by itself."""

import math
import os

import bmesh
import bpy
from kit import faced, join, lathe, mesh, move, part, side_prism, tube
from mathutils import Matrix, Vector
from mathutils.geometry import delaunay_2d_cdt, interpolate_bezier

FONT = os.path.join(
    os.path.dirname(__file__), "..", "..", "assets", "fonts", "playfair_display.ttf"
)
# Metres: its axle over the deck, its drum's radius and half its length, and its dials' radius.
AXLE, DRUM, HALF, DIAL = 1.0, 0.170, 0.085, 0.150
# The orders to one side of STOP, and the degrees from the top each ends at.
ORDERS = ((("DEAD", "SLOW"), 31.0), (("SLOW",), 50.0), (("HALF",), 69.0), (("FULL",), 88.0))
STOPS = 12.0
# Metres from its middle: the rings its orders and its two ways stand between, and where the lines go.
RIM, NAMES, WAYS, HUB = 0.146, 0.123, 0.077, 0.034
INNER, WITHIN = 0.099, 0.056
# How far in front of its dial's enamel its paint stands.
PAINT = 0.0006
# Half how many degrees the frame about an order spans.
FRAMES = 11.4
# A capital's height in its letters' own size, and how much stouter than the font's they are drawn.
CAPITAL, STOUT = 0.708, 0.011


def outlines(letter):
    """A letter's closed lines, in shares of its size, each a hair further out: its thin strokes were lost."""
    curve = bpy.data.curves.new("glyph", "FONT")
    curve.body, curve.font, curve.size = letter, bpy.data.fonts.load(FONT, check_existing=True), 1.0
    held = bpy.data.objects.new("glyph", curve)
    bpy.context.scene.collection.objects.link(held)
    drawn = held.to_curve(bpy.context.evaluated_depsgraph_get())
    lines = []
    for spline in drawn.splines:
        knots, line = spline.bezier_points, []
        for one, then in zip(knots, [*knots[1:], knots[0]]):
            line += interpolate_bezier(one.co, one.handle_right, then.handle_left, then.co, 6)[:-1]
        line = [here for here, last in zip(line, [line[-1], *line]) if (here - last).length > 1e-4]
        out = []
        for last, here, then in zip([line[-1], *line], line, [*line[1:], line[0]]):
            way = ((here - last).normalized() + (then - here).normalized()).normalized()
            out.append(Vector((here.x - way.y * STOUT, here.y + way.x * STOUT)))
        lines.append(out)
    held.to_curve_clear()
    bpy.data.objects.remove(held)
    bpy.data.curves.remove(curve)
    return lines


def wound(at, lines):
    """How many times more they go round a point one way than the other: a letter is where any do."""
    turns = 0
    for line in lines:
        for one, then in zip(line, [*line[1:], line[0]]):
            if (one.y <= at.y) != (then.y <= at.y):
                crossed = one.x + (at.y - one.y) / (then.y - one.y) * (then.x - one.x)
                turns += (crossed > at.x) * (1 if then.y > one.y else -1)
    return turns


def glyph(letter, tall):
    """A letter as a sheet of paint so tall, its left edge at 0, and how wide it is."""
    lines = outlines(letter)
    points = [point for line in lines for point in line]
    edges, first = [], 0
    for line in lines:
        edges += [(first + at, first + (at + 1) % len(line)) for at in range(len(line))]
        first += len(line)
    verts, _, faces, _, _, _ = delaunay_2d_cdt(points, edges, [], 0, 1e-6)
    low, scale = min(point.x for point in points), tall / CAPITAL
    sheet = bmesh.new()
    made = [sheet.verts.new(((at.x - low) * scale, at.y * scale, 0.0)) for at in verts]
    for face in faces:
        if wound(sum((verts[at] for at in face), Vector((0.0, 0.0))) / len(face), lines):
            sheet.faces.new([made[at] for at in face])
    return sheet, (max(point.x for point in points) - low) * scale


def round_a_dial(text, radius, middle, tall, gap, under=False):
    """Words along a ring about a dial, `middle` degrees clockwise of its top; `under`, read from below it."""
    glyphs = [None if letter == " " else glyph(letter, tall) for letter in text]
    wides = [0.42 * tall if one is None else one[1] for one in glyphs]
    along = -(sum(wides) + gap * (len(text) - 1)) / 2.0
    made = []
    for one, wide in zip(glyphs, wides):
        turned = (along + wide / 2.0) / radius
        along += wide + gap
        if one is None:
            continue
        angle = math.radians(middle) + (-turned if under else turned)
        foot = -radius - tall / 2.0 if under else radius - tall / 2.0
        place = Matrix.Rotation(-angle + (math.pi if under else 0.0), 4, "Z")
        made.append(move(one[0], matrix=place @ Matrix.Translation((-wide / 2.0, foot, 0.0))))
    return made


def ruled(foot, head, wide):
    """A painted line on a dial from a point to another."""
    way = Vector((head[0] - foot[0], head[1] - foot[1]))
    side = Vector((-way.y, way.x)).normalized() * wide / 2.0
    line = bmesh.new()
    ends = [
        (foot[0] - side.x, foot[1] - side.y),
        (head[0] - side.x, head[1] - side.y),
        (head[0] + side.x, head[1] + side.y),
        (foot[0] + side.x, foot[1] + side.y),
    ]
    line.faces.new([line.verts.new((x, y, 0.0)) for x, y in ends])
    return line


def ring(radius, wide):
    made, steps = bmesh.new(), 96
    rows = [
        [
            made.verts.new((r * math.sin(turn), r * math.cos(turn), 0.0))
            for turn in (2.0 * math.pi * step / steps for step in range(steps))
        ]
        for r in (radius - wide / 2.0, radius + wide / 2.0)
    ]
    for step in range(steps):
        then = (step + 1) % steps
        made.faces.new([rows[0][step], rows[1][step], rows[1][then], rows[0][then]])
    return made


def at_turn(degrees, radius):
    turn = math.radians(degrees)
    return radius * math.sin(turn), radius * math.cos(turn)


def dial_paint(ahead):
    """Its orders as one reads them, AHEAD to the left (-1) or to the right (1) of STOP."""
    lines = [ring(RIM, 0.0016), ring(INNER, 0.0013), ring(WITHIN, 0.0013)]
    words = round_a_dial("STOP", NAMES, 0.0, 0.0135, 0.0020)
    for side, way in ((ahead, "AHEAD"), (-ahead, "ASTERN")):
        since = STOPS
        lines.append(ruled(at_turn(side * STOPS, WITHIN), at_turn(side * STOPS, RIM), 0.0014))
        for names, until in ORDERS:
            middle = side * (since + until) / 2.0
            lines.append(ruled(at_turn(side * until, INNER), at_turn(side * until, RIM), 0.0014))
            if len(names) > 1:
                words += round_a_dial(names[0], NAMES + 0.0092, middle, 0.0088, 0.0014)
                words += round_a_dial(names[1], NAMES - 0.0092, middle, 0.0088, 0.0014)
            else:
                words += round_a_dial(names[0], NAMES, middle, 0.0102, 0.0014)
            since = until
        lines.append(ruled(at_turn(side * since, WITHIN), at_turn(side * since, INNER), 0.0014))
        # Short of FULL: the lever lies over what stands there.
        words += round_a_dial(way, WAYS, side * 42.0, 0.0165, 0.0034)
    words += round_a_dial("STAND BY", NAMES, -ahead * 121.0, 0.0098, 0.0016, under=True)
    words += round_a_dial("FINISHED WITH ENGINES", NAMES, ahead * 143.0, 0.0084, 0.0013, under=True)
    for turn in (ahead * 103.0, -ahead * 103.0, ahead * 187.0, -ahead * 139.0):
        lines.append(ruled(at_turn(turn, INNER), at_turn(turn, RIM), 0.0014))
    return words, lines


def pedestal():
    brass, white = [], []
    foot = [
        (0.0, 0.0),
        (0.15, 0.0),
        (0.152, 0.014),
        (0.146, 0.03),
        (0.11, 0.045),
        (0.1, 0.06),
        (0.0, 0.062),
    ]
    brass.append(lathe(foot, 40))
    column = [
        (0.092, 0.05),
        (0.075, 0.09),
        (0.062, 0.16),
        (0.056, 0.4),
        (0.052, 0.7),
        (0.056, 0.76),
    ]
    white.append(lathe(column, 32))
    for z, wide in ((0.2, 0.07), (0.73, 0.066)):
        collar = [(0.05, -0.016), (wide, -0.012), (wide + 0.004, 0.0), (wide, 0.012), (0.05, 0.016)]
        brass.append(move(lathe(collar, 32), (0.0, 0.0, z)))
    neck = [(0.05, 0.745), (0.075, 0.76), (0.09, 0.79), (0.095, 0.84), (0.05, 0.86)]
    brass.append(lathe(neck, 32))
    return brass, white


def order_telegraph(at):
    """The whole of it but its lever; one reads AHEAD toward where it is not faced."""
    owner = part("order_telegraph", at)
    brass, white = pedestal()
    drum = [
        (0.0, -HALF + 0.012),
        (DIAL, -HALF + 0.012),
        (DIAL + 0.0015, -HALF + 0.002),
        (DIAL + 0.004, -HALF - 0.003),
        (DIAL + 0.009, -HALF - 0.005),
        (DIAL + 0.016, -HALF - 0.004),
        (DRUM, -HALF + 0.002),
        (DRUM + 0.001, -HALF + 0.010),
        (DRUM - 0.004, -HALF + 0.016),
        (DRUM - 0.005, 0.0),
    ]
    drum += [(radius, -far) for radius, far in reversed(drum[:-1])]
    brass.append(move(lathe(drum, 72, "X"), (0.0, 0.0, AXLE)))
    enamel, black = [], []
    for side in (-1.0, 1.0):
        axis = "X" if side > 0.0 else "-X"
        face = lathe(
            [
                (HUB - 0.004, 0.0),
                (DIAL + 0.001, 0.0),
                (DIAL + 0.001, 0.0022),
                (HUB - 0.004, 0.0022),
            ],
            72,
            axis,
        )
        out = side * (HALF - 0.012)
        enamel.append(move(face, (out, 0.0, AXLE)))
        boss = [
            (0.0, 0.0),
            (HUB, 0.0),
            (HUB, 0.006),
            (HUB - 0.004, 0.010),
            (0.019, 0.012),
            (0.017, 0.0165),
            (0.0, 0.0175),
        ]
        brass.append(move(lathe(boss, 40, axis), (out, 0.0, AXLE)))
        # As read from outside it: to the right of that is its front on the one side, its back on the other.
        shows = Matrix(
            (
                (0.0, 0.0, side, out + side * (0.0022 + PAINT)),
                (side, 0.0, 0.0, 0.0),
                (0.0, 1.0, 0.0, AXLE),
                (0.0, 0.0, 0.0, 1.0),
            )
        )
        words, lines = dial_paint(side)
        for piece in (*words, *lines):
            black.append(faced(move(piece, matrix=shows), lambda _, side=side: (side, 0.0, 0.0)))
        # The screws its rim is held by.
        for step in range(8):
            y, z = at_turn(45.0 * step + 22.5, DIAL + 0.0125)
            screw = lathe([(0.0, 0.0), (0.0036, 0.0), (0.0030, 0.0016), (0.0, 0.0019)], 12, axis)
            brass.append(move(screw, (side * (HALF + 0.0045), y, AXLE + z)))
    mesh(owner, "White", join(*white, *enamel), 40.0)
    mesh(owner, "Brass", join(*brass), 32.0)
    mesh(owner, "Iron", join(*black), 40.0)
    return owner


def order_lever(at):
    """Its lever on the side its AHEAD is read to the left of, stood up; its pivot the axle's middle."""
    owner = part("order_lever", at)
    off = -(HALF + 0.026)
    hub = [
        (0.0, 0.0),
        (0.024, 0.0),
        (0.0255, 0.004),
        (0.0255, 0.015),
        (0.022, 0.019),
        (0.012, 0.020),
        (0.011, 0.026),
        (0.0, 0.028),
    ]
    brass = [move(lathe(hub, 40, "-X"), (off + 0.010, 0.0, 0.0))]
    # A flat arm drawn in to its grip, and in it a frame about the order it stands at.
    bars = [
        [(-0.0125, 0.0), (0.0125, 0.0), (0.0078, 0.099), (-0.0078, 0.099)],
        [(-0.0088, 0.148), (0.0088, 0.148), (0.0072, 0.205), (-0.0072, 0.205)],
    ]
    for near, far in ((0.0972, 0.1016), (0.1456, 0.1508)):
        turns = [FRAMES * (step / 6.0 - 1.0) for step in range(13)]
        bars.append(
            [*(at_turn(turn, near) for turn in turns), *(at_turn(-turn, far) for turn in turns)]
        )
    for side in (-1.0, 1.0):
        within = FRAMES - 2.0
        bars.append(
            [
                at_turn(side * within, 0.0990),
                at_turn(side * FRAMES, 0.0990),
                at_turn(side * (FRAMES - 0.4), 0.1490),
                at_turn(side * (within + 0.2), 0.1490),
            ]
        )
    brass += [side_prism(bar, 0.0075, off - 0.0035, 0.0011) for bar in bars]
    grip = [
        (0.0, 0.200),
        (0.0105, 0.200),
        (0.0125, 0.206),
        (0.0100, 0.211),
        (0.0118, 0.218),
        (0.0152, 0.240),
        (0.0160, 0.262),
        (0.0142, 0.288),
        (0.0108, 0.300),
        (0.0128, 0.307),
        (0.0112, 0.316),
        (0.0, 0.319),
    ]
    brass.append(
        move(tube([(0.0, 0.0, 0.196), (0.0, 0.0, 0.214)], 0.0085, 12), (off - 0.0035, 0.0, 0.0))
    )
    mesh(owner, "Brass", join(*brass), 34.0)
    mesh(owner, "Wood", move(lathe(grip, 28), (off - 0.0035, 0.0, 0.0)), 40.0)
    return owner
