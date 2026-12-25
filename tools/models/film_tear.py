"""The film's torn ends of her hull: what hangs ragged out of either side of the break, or flies off.

Metres from the break on her middle line at her main deck: X to her bow, -Y to starboard, Z up. The
game's hull and decks end there in straight cuts, which these leaves, beams and planks cover.
"""

import math
import random

from kit import join, loft, mesh, part, spline, tube
from mathutils import Vector

# Her decks' heights there, and how far out each goes.
DECKS = (8.375, 5.5, 2.75, 0.0, -3.1875, -5.9375, -8.5625)
WIDE = 13.85
# Her sides stand straight up between these, white over WHITE; the house over them stands in.
SIDE, FOOT, TOP, WHITE = 14.03, -14.4, 5.5, 2.75
HOUSE, ROOF = 9.86, 8.375
OPEN = (8.375, 5.5)
# How far behind the cut a leaf begins.
BEHIND = 0.45


def bent(long, curls, share):
    """How far along and aside one is that has gone a share of a line curling evenly."""
    if long * share <= 0.0 or abs(curls) < 1e-3:
        return long * share, 0.0
    return long * math.sin(curls * share) / curls, long * (1.0 - math.cos(curls * share)) / curls


def leaf(draw, foot, out, up, away, wide, long, curls, thick=0.03, painted=1.0):
    """Plate torn off at foot: out of the cut, wide along up, curling to away; its bright lip; and what of
    its thickness is bare steel, if only a share of it is painted."""
    across, steps = 4, 7
    tip, leans = draw.uniform(0.05, 0.45), draw.uniform(0.1, 0.9)
    torn = [draw.uniform(0.72, 1.12) for _ in range(across + 1)]
    rows = []
    for step in range(-1, steps + 1):
        share = max(step / steps, 0.0)
        half = 0.5 * wide * (1.0 - (1.0 - tip) * share**1.3)
        middle = wide * (0.5 + (leans - 0.5) * share * (1.0 - tip))
        row = []
        for k in range(across + 1):
            run, aside = bent(long * (1.0 + (torn[k] - 1.0) * share), curls, share)
            jag = draw.uniform(-0.05, 0.05) * wide * share
            at = middle + half * (2.0 * k / across - 1.0) + jag
            run = -BEHIND if step < 0 else run
            row.append(foot + out * run + up * at + away * (0.012 + aside))
        rows.append(row)

    def skins(near, far):
        fronts = [[point - away * near for point in row] for row in rows]
        backs = [[point - away * far for point in reversed(row)] for row in rows]
        return [front + back for front, back in zip(fronts, backs)]

    bare = [loft(skins(thick * painted, thick)[:-1])] if painted < 1.0 else []
    return loft(skins(0.0, thick * painted)[:-1]), loft(skins(0.0, thick)[-2:]), *bare


def beam(draw, foot, out, down, long, curls, wide=0.13, deep=0.27):
    """A deck beam's stub: a web with a flange along its foot, bent, wrung and torn off."""
    aside = out.cross(down)
    wrings, thin = draw.uniform(-1.1, 1.1), 0.014
    section = ((-thin, 0.0), (thin, 0.0), (thin, 1.0), (wide, 1.0), (wide, 1.08), (-thin, 1.08))
    loops = []
    for step in range(-1, 8):
        share = max(step / 7.0, 0.0)
        run, falls = bent(long, curls, share)
        middle = foot + out * (run if step >= 0 else -0.6) + down * falls
        turn, wrung = curls * share, wrings * share * share
        web = down * math.cos(turn) - out * math.sin(turn)
        across = aside * math.cos(wrung) + web * math.sin(wrung)
        web = web * math.cos(wrung) - aside * math.sin(wrung)
        left = deep * (1.0 - draw.uniform(0.25, 0.6) * max(share - 0.7, 0.0) / 0.3)
        loops.append([middle + across * x + web * (left * y) for x, y in section])
    return loft(loops)


def bites(draw):
    """How far out her deck is left at each place across it: broken away a bite at a time."""
    marks, at = [], -WIDE - 1.0
    while at < WIDE + 1.0:
        marks.append((at, draw.random() ** 1.7))
        at += draw.uniform(0.35, 2.3)

    def left(y):
        return next(share for start, share in reversed(marks) if start <= y)

    return left


def plank(draw, foot, out, across, up, wide, long, thick=0.05, rises=None):
    """A board broken off long: its end runs to a splinter."""
    first, last = long * draw.uniform(0.3, 1.0), long * draw.uniform(0.3, 1.0)
    outline = (
        (-0.5, 0.0),
        (first, 0.0),
        (long, wide * draw.uniform(0.15, 0.85)),
        (last, wide),
        (-0.5, wide),
    )
    rises = draw.uniform(-0.10, 0.16) if rises is None else rises
    loops = [
        [foot + out * x + across * y + up * (z + max(x, 0.0) * rises) for x, y in outline]
        for z in (0.0, thick)
    ]
    return loft(loops)


def splinters(draw, foot, out, across, up, wide, long, rises):
    """What a board's break leaves bare: thin tongues of clean wood, past its end."""
    made = []
    for _ in range(draw.randint(1, 3)):
        start, end = long * draw.uniform(0.25, 0.7), long + draw.uniform(0.04, 0.3)
        y, half = wide * draw.uniform(0.15, 0.85), draw.uniform(0.006, 0.02)
        high = draw.uniform(0.012, 0.045)
        bends = draw.uniform(-0.05, 0.05)
        loops = [
            [
                foot + out * x + across * (y + side * thin + aside) + up * (z + x * rises)
                for side, z in ((-1, high - thin), (1, high - thin), (0, high))
            ]
            for x, thin, aside in ((start, half, 0.0), (end, 0.001, bends))
        ]
        made.append(loft(loops))
    return made


def torn_end(name, at, toward, seed):
    """All that hangs out of her at the break; toward her bow (1) or her stern (-1)."""
    owner = part(name, at)
    draw = random.Random(seed)
    out, up, down = Vector((toward, 0.0, 0.0)), Vector((0.0, 0.0, 1.0)), Vector((0.0, 0.0, -1.0))
    made = {"Iron": [], "White": [], "Plate": [], "Tread": [], "Wood": [], "Bright": []}
    made["Canvas"] = []

    def sheet(finish, *told):
        plate, lip, *bare = leaf(draw, *told, painted=0.3 if finish == "White" else 1.0)
        made[finish].append(plate)
        made["Bright"].append(lip)
        made["Plate"] += bare

    for way in (-1.0, 1.0):
        away = Vector((0.0, way, 0.0))
        for off, low, high in ((SIDE, FOOT, TOP), (HOUSE, TOP, ROOF)):
            z = low
            while z < high - 0.1:
                wide = min(draw.uniform(0.35, 1.35), high - z)
                long = 0.22 + 2.0 * draw.random() ** 2.2
                curls = draw.uniform(-0.35, 1.5) * min(long, 1.4)
                black = z + wide * 0.5 < WHITE
                if black and z + wide > WHITE:
                    wide = WHITE - z
                foot = Vector((0.0, way * off, z - 0.05))
                # The house's wall lies in the wound her people run by: bare, or it is torn paper.
                paint = "Plate" if off == HOUSE else "Iron" if black else "White"
                sheet(paint, foot, out, up, away, wide + 0.1, long, curls)
                z += wide
        # Frames of her side pulled out of it, one end still fast.
        for _ in range(7):
            foot = draw.uniform(FOOT + 2.0, TOP - 1.0)
            tall, pulled = draw.uniform(1.2, 3.0), draw.uniform(0.5, 2.1)
            inward = way * (SIDE - 0.2)
            points = [
                (-0.3 * toward, inward, foot - 0.6),
                (0.0, inward, foot),
                (0.35 * pulled * toward, inward + way * 0.12, foot + tall * 0.45),
                (pulled * toward, inward + way * draw.uniform(-0.3, 0.6), foot + tall),
            ]
            made["Iron"].append(tube(spline(points, 5), 0.055, 5))
    for deck in DECKS:
        y = -WIDE
        while y < WIDE - 0.3:
            wide = draw.uniform(0.6, 1.7)
            long, curls = 0.15 + 1.1 * draw.random() ** 1.8, draw.uniform(0.1, 1.2)
            sheet(
                "Plate",
                Vector((0.0, y, deck - 0.09)),
                out,
                Vector((0, 1, 0)),
                down,
                wide,
                long,
                curls,
            )
            y += wide * draw.uniform(0.85, 1.25)
        y = -WIDE + 0.4
        while y < WIDE:
            long, curls = 0.1 + 2.1 * draw.random() ** 1.9, draw.uniform(-0.5, 1.3)
            # Bare where they are torn: painted, in a strong light, they are strips of paper.
            made["Iron"].append(beam(draw, Vector((0.0, y, deck - 0.14)), out, down, long, curls))
            y += draw.uniform(0.85, 1.9)
        y, left = -WIDE, bites(draw)
        while y < WIDE - 0.2:
            wide = 0.15
            if draw.random() < 0.86:
                long = 0.06 + 1.5 * left(y) * draw.uniform(0.55, 1.15)
                rises = draw.uniform(-0.10, 0.16)
                if draw.random() < 0.09:
                    # Still fast by its last nails.
                    long, rises = draw.uniform(0.9, 2.3), draw.uniform(-0.75, 0.55)
                told = (Vector((0.0, y, deck - 0.05)), out, Vector((0, 1, 0)), up, wide - 0.01)
                board = plank(draw, *told, long, rises=rises)
                made["Tread" if deck in OPEN else "Wood"].append(board)
                # Of the lower decks nothing is seen from near.
                if deck > 0.0 or draw.random() < 0.2:
                    made["Canvas"] += splinters(draw, *told, long, rises)
            y += wide
        # Pipes and wires let go at one end.
        for _ in range(9):
            y, falls = draw.uniform(-WIDE, WIDE), draw.uniform(0.5, 2.3)
            swings = draw.uniform(0.05, 0.6) * toward
            points = [
                (-0.5 * toward, y, deck - 0.3),
                (0.1 * toward, y, deck - 0.32),
                (swings, y + draw.uniform(-0.2, 0.2), deck - 0.32 - falls * 0.4),
                (
                    swings + draw.uniform(-0.2, 0.2),
                    y + draw.uniform(-0.3, 0.3),
                    deck - 0.32 - falls,
                ),
            ]
            made["Iron"].append(tube(spline(points, 4), draw.choice((0.015, 0.02, 0.035)), 5))
    for finish, pieces in made.items():
        mesh(owner, finish, join(*pieces), 38.0)
    return owner


def tongue(draw, foot, out, across, down, wide, long, droops, thick=0.14):
    """A deck's broken end: strips of it left at unlike lengths, sagging as they go."""
    steps, cuts = 8, max(3, round(wide / 0.55))
    left = [long * draw.uniform(0.35, 1.0) for _ in range(cuts + 1)]
    rows = []
    for step in range(-1, steps + 1):
        share = max(step / steps, 0.0)
        row = []
        for k in range(cuts + 1):
            run, falls = bent(left[k], droops, share)
            run = -BEHIND if step < 0 else run
            row.append(foot + out * run + across * (wide * k / cuts) + down * falls)
        rows.append(row)
    under = [[point + down * thick for point in row] for row in rows]
    return loft([top + list(reversed(below)) for top, below in zip(rows, under)])


def wreckage(name, at, toward, seed):
    """The same break as it shows from off her: decks and walls metres out of the cut, and hanging."""
    owner = part(name, at)
    draw = random.Random(seed)
    out, up, down = Vector((toward, 0.0, 0.0)), Vector((0.0, 0.0, 1.0)), Vector((0.0, 0.0, -1.0))
    beside = Vector((0.0, 1.0, 0.0))
    made = {"Iron": [], "White": [], "Plate": [], "Tread": []}

    def sheet(finish, *told):
        made[finish] += leaf(draw, *told, thick=0.05)

    for way in (-1.0, 1.0):
        away = Vector((0.0, way, 0.0))
        for off, low, high in ((SIDE, FOOT, TOP), (HOUSE, TOP, ROOF)):
            z = low
            while z < high - 0.3:
                wide = min(draw.uniform(0.9, 3.1), high - z)
                if z < WHITE < z + wide:
                    wide = WHITE - z if WHITE - z > 0.3 else wide
                long = 0.4 + 5.4 * draw.random() ** 1.9
                foot = Vector((0.0, way * off, z - 0.05))
                finish = "Iron" if z + wide * 0.5 < WHITE else "White"
                curls = draw.uniform(-0.15, 0.95)
                sheet(finish, foot, out, up, away, wide + 0.1, long, curls)
                z += wide
    for deck in DECKS:
        reach = HOUSE if deck > TOP else WIDE
        y = -reach
        while y < reach - 0.8:
            wide = min(draw.uniform(1.3, 4.2), reach - y)
            long, droops = 0.5 + 5.6 * draw.random() ** 1.5, draw.uniform(0.10, 1.05)
            told = (Vector((0.0, y, deck - 0.03)), out, beside, down, wide, long, droops)
            made["Tread" if deck in OPEN else "Plate"].append(tongue(draw, *told))
            y += wide * draw.uniform(0.9, 1.2)
        painted = "White" if deck > -1.0 else "Iron"
        for _ in range(7):
            # A cabin's wall or a passage's, that stood under it.
            foot = Vector((0.0, draw.uniform(-reach, reach) * 0.97, deck - 2.62))
            long, curls = 0.5 + 5.0 * draw.random() ** 1.6, draw.uniform(-0.45, 0.45)
            sheet(painted, foot, out, up, beside, draw.uniform(1.6, 2.5), long, curls)
        for _ in range(6):
            foot = Vector((0.0, draw.uniform(-reach, reach) * 0.97, deck - 0.16))
            long, curls = 1.0 + 6.0 * draw.random() ** 1.6, draw.uniform(-0.2, 0.95)
            made[painted].append(beam(draw, foot, out, down, long, curls, wide=0.24, deep=0.42))
        for _ in range(6):
            y, falls = draw.uniform(-reach, reach), draw.uniform(1.5, 8.5)
            swings = draw.uniform(0.2, 2.6) * toward
            points = [
                (-0.5 * toward, y, deck - 0.3),
                (0.4 * toward, y, deck - 0.40),
                (swings, y + draw.uniform(-0.4, 0.4), deck - 0.4 - falls * 0.45),
                (swings * 0.8, y + draw.uniform(-0.6, 0.6), deck - 0.4 - falls),
            ]
            made["Iron"].append(tube(spline(points, 6), draw.choice((0.035, 0.05, 0.075)), 5))
    for finish, pieces in made.items():
        mesh(owner, finish, join(*pieces), 38.0)
    return owner


def broken_board(name, at, long, seed):
    """A deck board broken off at both its ends, on its middle; loose, for the air."""
    owner = part(name, at)
    draw = random.Random(seed)
    across, up, wide = Vector((0.0, 1.0, 0.0)), Vector((0.0, 0.0, 1.0)), 0.14
    halves = [
        plank(
            draw,
            Vector((0.0, -way * wide / 2, 0.0)),
            Vector((way, 0.0, 0.0)),
            across * way,
            up,
            wide,
            long / 2,
        )
        for way in (1.0, -1.0)
    ]
    mesh(owner, "Tread", join(*halves), 38.0)
    return owner


def torn_leaf(name, at, seed):
    """A leaf of her plate torn right off, painted on one of its sides."""
    owner = part(name, at)
    out, up, away = Vector((1.0, 0.0, 0.0)), Vector((0.0, 0.0, 1.0)), Vector((0.0, 1.0, 0.0))
    told = (Vector(), out, up, away, 0.8, 1.3, 1.1)
    plate, lip, bare = leaf(random.Random(seed), *told, painted=0.3)
    mesh(owner, "White", plate, 38.0)
    mesh(owner, "Bright", lip, 38.0)
    mesh(owner, "Plate", bare, 38.0)
    return owner


def deadwood(at):
    """What shuts her middle screw's aperture and the slit before her rudder: against a black hull the
    night sky through them is two holes cut in the picture. On the aperture's middle, X to her bow."""
    owner = part("deadwood", at)

    def slab(low, high, thick):
        ring = ((low[0], low[1]), (high[0], low[1]), (high[0], high[1]), (low[0], high[1]))
        return loft([[(x, y, z) for x, z in ring] for y in (-thick / 2, thick / 2)])

    web, slit = slab((-2.0, -3.4), (2.0, 3.2), 0.16), slab((-2.95, -3.3), (-2.2, 13.4), 0.10)
    mesh(owner, "Iron", join(web, slit), 38.0)
    return owner
