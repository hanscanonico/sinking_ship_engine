"""Her two grand staircases, built in Blender: exec this file in the live Blender (it reads kit.py beside it), or
run it headless, and it writes art/models/staircase/staircase.blend, which tools/export_assets.py exports as
assets/models/staircase.glb (ADR 0404). Their plan is the 1912 deck plans', their carving the Olympic's photographs'.

    blender -b --factory-startup -P tools/models/staircase.py

A storey's pivot is the middle of its first step on the lower deck, her bow at +X, her port side at +Y. It climbs
forward in a fan to a half landing, then to port and starboard along the wall behind it. Its sizes are her data's
(game/drawing/src/grand_stair.rs holds them to it).

  grand_stair_main     a storey of 2.75 m: steps, balustrades, soffits, the panelled wall behind.
  grand_stair_top      A deck to the boat deck, 2.875 m.
  grand_stair_dining   D deck to C, 3.1875 m.
  grand_stair_narrow   E deck to D: straight and narrower, the flight down to F beside it.
  grand_stair_aft      a storey of the after staircase.
  grand_skirt_narrow   what shuts the space under a lowest storey down to the deck.
  grand_skirt_aft
A deck's opening has the same pivot, on the upper deck:
  grand_well_main      what stands round it for good: the cased beam at its edge, a pedestal at each corner.
  grand_well_narrow    D deck's.
  grand_well_boat      the boat deck's, bowed aft.
  grand_well_aft       the after staircase's on B deck.
  grand_well_aft_top   and on A deck, bowed.
A railing breaks, so each stretch of balustrade between two pedestals is a part of its own:
  grand_bay_side       along a square opening's side, the way it runs at +X. Pivot: its middle, on the deck.
  grand_bay_short      from the corner in to the fan's newel, on main.
  grand_bay_boat_side, grand_bay_aft_side   along the bowed openings' sides.
  grand_bay_boat_bow, grand_bay_aft_bow     a fifth of the bow, at -X. Pivot: the middle of its circle.
  grand_column         a gallery's column, a metre from its base to its capital's head: scaled to its deck.
  grand_cherub         the bronze boy with his torch, on A deck's middle pier. Pivot: the pier's top.
  grand_flame          what burns of it, lit as its lamp is. The same pivot.
  grand_candelabrum    D deck's.
  grand_candles        and its bulbs.
  grand_urn            the others'.
  grand_clock          the clock in its carved arch, over the boat deck's landing. Pivot: the wall's face, the landing.
  grand_dome           the dome from within: its moulded ring under the roof, the drum, the leaded glass.
  grand_dome_roof      and from her roof. Pivots: the oval's middle, on the ceiling and on the roof.
  grand_dome_aft, grand_dome_aft_roof   the after staircase's, smaller.
"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
import carving  # noqa: E402
from kit import (  # noqa: E402
    LAID,
    clear,
    faced,
    join,
    lathe,
    leaf,
    loft,
    mesh,
    move,
    part,
    save,
    slab,
    spline,
    stage,
    swept,
    timber,
    triangles,
    tube,
)

# Her data's, metres: a central flight's run, the landing's depth, the foot newels from the first step.
RUN, DEEP, FOOT = 2.8125, 1.8125, 0.6875
# The fan's half width at its foot newels, and the bow of every step's front.
FAN, BOW = 2.75, 8.0
TYPES = {
    "main": dict(rise=2.75, side=1.375, inner=1.375, outer=3.1875, fan=True),
    "top": dict(rise=2.875, side=1.4375, inner=1.375, outer=3.1875, fan=True, head=5.3),
    "dining": dict(rise=3.1875, side=1.4375, inner=1.375, outer=3.1875, fan=True),
    "narrow": dict(rise=2.75, side=1.375, inner=1.0, outer=2.875, fan=False, beside=(2.985, 3.11)),
    "aft": dict(rise=2.75, side=1.375, inner=1.25, outer=3.0, fan=True),
}
# E deck's flight down to F goes in at the port side of the flight up, and under it.
WAY_DOWN = (1.625, 3.5)
# About a step's rise.
RISER = 0.175
# A string's inner face from its line, how high it stands over the slope, how deep under it.
WEB, CURB, UNDER = 0.065, 0.19, 0.25
# The handrail's top over the slope, its depth, and the grille's lines from the curb.
RAIL, HAND = 1.02, 0.145
UP = Vector((0.0, 0.0, 1.0))
# Edges as sharp as these are drawn round: a bar of five sides is a round bar.
ROUND = {"Iron": 100.0, "Brass": 80.0, "Bronze": 80.0, "Opal": 60.0}


class Bits:
    """What a part is made of, by its finish."""

    def __init__(self):
        self.of = {}

    def add(self, finish, *made):
        self.of.setdefault(finish, []).extend(made)

    def into(self, name, at, round_=ROUND):
        owner = part(name, at)
        for finish, made in self.of.items():
            mesh(owner, finish, join(*made), round_.get(finish, ROUND.get(finish, 40.0)))
        return owner


class Run:
    """A line a balustrade stands along: its plan, and how high its foot is at each point of it."""

    def __init__(self, plan, foot, out=1.0):
        self.plan = [Vector((x, y, 0.0)) for x, y in plan]
        self.foot = list(foot)
        self.out = out
        self.reach = [0.0]
        for one, other in zip(self.plan, self.plan[1:]):
            self.reach.append(self.reach[-1] + (other - one).length)
        self.long = self.reach[-1]
        self.straight = len(plan) == 2
        self.ahead = []
        for index in range(len(plan)):
            before = self.plan[max(index - 1, 0)]
            after = self.plan[min(index + 1, len(plan) - 1)]
            self.ahead.append((after - before).normalized())

    def place(self, s):
        """The point at a length, the way on, the way out, its foot's height."""
        index = 0
        while index < len(self.reach) - 2 and self.reach[index + 1] < s:
            index += 1
        t = (s - self.reach[index]) / (self.reach[index + 1] - self.reach[index])
        at = self.plan[index].lerp(self.plan[index + 1], t)
        ahead = self.ahead[index].lerp(self.ahead[index + 1], min(max(t, 0.0), 1.0)).normalized()
        out = Vector((ahead.y, -ahead.x, 0.0)) * self.out
        return at, ahead, out, self.foot[index] + (self.foot[index + 1] - self.foot[index]) * t

    def at(self, s, v=0.0, off=0.0):
        point, _, out, foot = self.place(s)
        return point + out * off + UP * (foot + v)

    def stations(self, s0, s1, apart=0.13):
        if self.straight:
            return [s0, s1]
        count = max(1, math.ceil((s1 - s0) / apart))
        return [s0 + (s1 - s0) * step / count for step in range(count + 1)]

    def bar(self, s0, s1, section, apart=0.13):
        """A section of (out, up) points carried along it, plumb."""
        return loft(
            [[self.at(s, v, off) for off, v in section] for s in self.stations(s0, s1, apart)]
        )

    def curve(self, points, off=0.0):
        """Points of (along, up) laid on its upright face."""
        return [self.at(s, v, off) for s, v in points]

    def frame(self, s, v, off=0.0):
        """A place on its face: X along it, Y up, Z out of it."""
        _, ahead, out, _ = self.place(s)
        turned_to = Matrix((ahead, UP, out)).transposed().to_4x4()
        return Matrix.Translation(self.at(s, v, off)) @ turned_to


def box_section(half, low, high):
    return [(-half, low), (half, low), (half, high), (-half, high)]


# The oak handrail: a broad rounded cap, a neck, a lower moulding; its top at 0.
HANDRAIL = [
    (-0.052, -HAND),
    (0.052, -HAND),
    (0.056, -HAND + 0.012),
    (0.048, -HAND + 0.024),
    (0.042, -HAND + 0.03),
    (0.042, -0.058),
    (0.056, -0.05),
    (0.074, -0.036),
    (0.078, -0.022),
    (0.066, -0.008),
    (0.036, 0.0),
    (-0.036, 0.0),
    (-0.066, -0.008),
    (-0.078, -0.022),
    (-0.074, -0.036),
    (-0.056, -0.05),
    (-0.042, -0.058),
    (-0.042, -HAND + 0.03),
    (-0.048, -HAND + 0.024),
    (-0.056, -HAND + 0.012),
]


def handrail(bits, run, s0, s1, high=RAIL):
    bits.add("Oak", run.bar(s0, s1, [(off, v + high) for off, v in HANDRAIL]))
    # Carved leaves along its neck, either face.
    count = max(1, round((s1 - s0) / 0.075))
    middle = high - (HAND - 0.03 + 0.058) / 2
    for index in range(count):
        s = s0 + (s1 - s0) * (index + 0.5) / count
        for side in (-1.0, 1.0):
            bits.add(
                "Oak",
                husk(run.frame(s, middle, 0.042 * side), 0.027, 0.021, 0.01 * side, PLAIN, SHORT),
            )


# A carved leaf: at shares of its half breadth how far out of the wood it stands, its midrib sunk or
# not; then from its root to its point its breadth and how much of that it stands out.
RIBBED = ((-1.0, 0.0), (-0.52, 0.93), (0.0, 0.8), (0.52, 0.93), (1.0, 0.0))
PLAIN = ((-1.0, 0.0), (-0.45, 0.9), (0.45, 0.9), (1.0, 0.0))
KEELED = ((-1.0, 0.0), (0.0, 0.95), (1.0, 0.0))
PETAL = ((1.0, 0.22, 0.5), (0.35, 0.74, 0.95), (-0.45, 1.0, 0.95), (-1.0, 0.12, 0.45))
SHORT = ((1.0, 0.35, 0.4), (0.0, 1.0, 1.0), (-1.0, 0.3, 0.4))


def husk(place, wide, tall, proud, across=PLAIN, falls=PETAL):
    """A carved leaf standing out of a face, its point down."""
    bm = bmesh.new()
    rows = [
        [
            bm.verts.new(place @ Vector((x * wide * broad, y * tall, z * proud * out)))
            for x, z in across
        ]
        for y, broad, out in falls
    ]
    for upper, lower in zip(rows, rows[1:]):
        for at in range(len(across) - 1):
            bm.faces.new((upper[at], lower[at], lower[at + 1], upper[at + 1]))
    out = place.to_3x3() @ Vector((0.0, 0.0, math.copysign(1.0, proud)))
    return faced(bm, lambda face: out)


def spiral(cx, cy, r0, r1, a0, a1, steps):
    """A scroll about a middle, wound in from one radius to another; angles in degrees."""
    points, wound = [], r1 / r0
    for step in range(steps + 1):
        # Its steps are finer where it is wide: each bends as far off the round as the next.
        t = 2.0 * math.log(1.0 + (math.sqrt(wound) - 1.0) * step / steps) / math.log(wound)
        angle = math.radians(a0 + (a1 - a0) * t)
        radius = r0 * wound**t
        points.append((cx + radius * math.cos(angle), cy + radius * math.sin(angle)))
    return points


def medallion(place, wide, tall):
    """An oval boss in a beaded rim, alike on both faces."""
    skin = [
        (0.0, -0.016),
        (0.45, -0.0145),
        (0.78, -0.008),
        (0.86, -0.004),
        (0.96, -0.011),
        (1.0, 0.0),
    ]
    skin += [(0.96, 0.011), (0.86, 0.004), (0.78, 0.008), (0.45, 0.0145), (0.0, 0.016)]
    made = lathe([(radius * wide, height) for radius, height in skin], 14)
    return move(made, matrix=place @ Matrix.Diagonal((1.0, tall / wide, 1.0, 1.0)))


def grille(bits, run, s0, s1, low, high):
    """A wrought-iron panel between two posts: scrolls about an oval boss hung with garlands."""
    middle, half = (s0 + s1) / 2, (s1 - s0) / 2
    waist, tall = (low + high) / 2, (high - low) / 2
    iron = 0.0068
    for v in (low + 0.008, high - 0.008):
        bits.add("Iron", run.bar(s0, s1, box_section(0.008, v - 0.007, v + 0.007)))
    if half < 0.09:
        return

    def drawn(points, radius=iron, sides=5):
        return tube(run.curve([(middle + u, waist + w) for u, w in points]), radius, sides)

    for v in (low + 0.052, high - 0.052):
        bits.add("Iron", run.bar(s0, s1, box_section(0.005, v - 0.0045, v + 0.0045)))
    oval = (min(0.062, half * 0.36), min(0.092, tall * 0.36))
    bits.add("Brass", medallion(run.frame(middle, waist), *oval))
    ring = [
        (oval[0] * 1.32 * math.cos(math.radians(a)), oval[1] * 1.24 * math.sin(math.radians(a)))
        for a in range(0, 361, 15)
    ]
    bits.add("Iron", drawn(ring, 0.005))
    for sign in (-1.0, 1.0):
        bits.add("Iron", drawn([(0.0, sign * oval[1] * 1.24), (0.0, sign * (tall - 0.05))], 0.0055))
    if half < 0.3:
        # Too narrow for scrolls: an oval round the boss, a rosette at each corner.
        wide = half - 0.012
        big = [
            (wide * math.cos(math.radians(a)), (tall - 0.056) * math.sin(math.radians(a)))
            for a in range(0, 361, 12)
        ]
        bits.add("Iron", drawn(big))
        return

    for side in (-1.0, 1.0):

        def mine(points, side=side):
            return [(side * u, w) for u, w in points]

        # The great scroll, from under the boss out and up and round.
        far = half * 0.60
        great = min(tall * 0.74, half * 0.36)
        tail = [Vector((0.015, -tall + 0.07, 0.0)), Vector((far * 0.42, -tall * 0.80, 0.0))]
        wound = [
            Vector((u, w, 0.0))
            for u, w in spiral(far, -tall * 0.10, great, great * 0.16, -98, 470, 36)
        ]
        line = [(p.x, p.y) for p in spline([*tail, wound[0]], 3)[:-1]] + [(p.x, p.y) for p in wound]
        bits.add("Iron", drawn(mine(line)))
        # A lesser one the other way over it, by the boss.
        small = min(tall * 0.34, half * 0.2)
        over = [
            (0.02, tall - 0.07),
            *spiral(half * 0.26, tall * 0.44, small, small * 0.2, 118, -330, 24),
        ]
        bits.add("Iron", drawn(mine(over), 0.006))
        # And in the corners.
        corner = min(tall * 0.30, half * 0.15)
        for sign in (-1.0, 1.0):
            curl = spiral(
                half - corner - 0.012,
                sign * (tall - corner - 0.058),
                corner,
                corner * 0.2,
                0,
                sign * -400,
                20,
            )
            bits.add("Iron", drawn(mine(curl), 0.0055))
        # A gilt garland hung from over the boss to the scroll's heart, its tail let fall.
        heart = far - great * 0.35
        swag = [
            (0.0, oval[1] * 1.55),
            (heart * 0.45, oval[1] * 1.12),
            (heart * 0.82, oval[1] * 0.35),
            (heart * 0.95, -oval[1] * 0.55),
            (heart * 0.90, -oval[1] * 1.35),
        ]
        girths = [0.006, 0.012, 0.017, 0.013, 0.003]
        line = spline([Vector((u, w, 0.0)) for u, w in swag], 3)
        thick = [
            girths[min(i // 3, 3)]
            + (girths[min(i // 3 + 1, 4)] - girths[min(i // 3, 3)]) * (i % 3) / 3
            for i in range(len(line))
        ]
        points = run.curve([(middle + side * p.x, waist + p.y) for p in line])
        bits.add("Brass", swept(points, thick, 6))
        # Leaves where the scrolls spring.
        for (u, w), (du, dw), size in (
            ((far * 0.42, -tall * 0.80), (0.10, 0.045), 0.024),
            ((far + great * 0.94, -tall * 0.12), (0.02, 0.11), 0.022),
        ):
            spine = [
                run.at(
                    middle + side * (u + du * t), waist + w + dw * t + 0.02 * math.sin(math.pi * t)
                )
                for t in (0.0, 0.35, 0.7, 1.0)
            ]
            face = run.place(middle)[2]
            bits.add("Brass", leaf(spine, [0.004, size, size * 0.7, 0.002], face, 0.006, 0.2))
    bow = [
        (0.0, 1.0),
        (0.05, 1.18),
        (0.075, 1.0),
        (0.04, 0.9),
        (0.0, 1.0),
        (-0.04, 0.9),
        (-0.075, 1.0),
        (-0.05, 1.18),
        (0.0, 1.0),
    ]
    bits.add("Brass", drawn([(u, oval[1] * 1.6 * w) for u, w in bow], 0.0055, 4))


def drop(bits, place, long, wide, proud=0.012):
    """A carved drop of bellflowers down a face: each three petals out of a bud, less to its foot."""
    count = max(3, round(long / 0.075))
    apart = long / count
    for index in range(count):
        t = (index + 0.5) / count
        size = wide * (1.0 - 0.6 * t)
        out = proud * (0.4 + 0.6 * size / wide)
        at = place @ Matrix.Translation((0.0, long * (0.5 - t), 0.0))
        # Its two outer petals flare from the bud, their points as far out as it is broad.
        tall = apart * 0.44
        flares = math.asin(min(size * 1.15 / (2.0 * tall), 0.9))
        for side in (-1.0, 1.0):
            petal = (
                at
                @ Matrix.Translation((0.0, apart * 0.46, 0.0))
                @ Matrix.Rotation(side * flares, 4, "Z")
                @ Matrix.Translation((0.0, -tall, 0.0))
            )
            bits.add("Oak", husk(petal, size * 0.42, tall, out * 0.8))
        middle = at @ Matrix.Translation((0.0, -apart * 0.06, 0.0))
        bits.add("Oak", husk(middle, size * 0.5, apart * 0.53, out, RIBBED))
        bud = at @ Matrix.Translation((0.0, apart * 0.44, 0.0))
        bits.add("Oak", husk(bud, size * 0.3, apart * 0.1, out * 1.1, KEELED, SHORT))


def post(bits, run, s, low, high, half=0.058):
    """An oak pilaster between two panels, carved on both faces."""
    bits.add("Oak", run.bar(s - half, s + half, box_section(0.048, low, high), 1.0))
    for side in (-1.0, 1.0):
        bits.add(
            "Oak",
            run.bar(
                s - half + 0.012,
                s + half - 0.012,
                [
                    (0.048 * side, low + 0.05),
                    (0.056 * side, low + 0.056),
                    (0.056 * side, high - 0.056),
                    (0.048 * side, high - 0.05),
                ],
                1.0,
            ),
        )
        drop(
            bits,
            run.frame(s, (low + high) / 2, 0.056 * side),
            (high - low) * 0.74,
            0.024,
            0.01 * side,
        )


def balustrade(bits, run, s0, s1, bays, high=RAIL, low=CURB):
    """Handrail, posts and grilles over a run's curb."""
    handrail(bits, run, s0, s1, high)
    top = high - HAND
    wide = (s1 - s0) / bays
    for bay in range(bays):
        a, b = s0 + wide * bay, s0 + wide * (bay + 1)
        if bay:
            post(bits, run, a, low, top)
            a += 0.058
        grille(bits, run, a, b - (0.058 if bay + 1 < bays else 0.0), low, top)


def square(x, y, rows):
    """A square post turned out of rows of (half its side, height)."""
    return loft(
        [
            [(x + a * half, y + b * half, z) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            for half, z in rows
        ]
    )


def newel(bits, x, y, z0, z1, half, finial=True, foot=0.13):
    """A square newel: plinth, carved panels, a deep cap; its head at z1."""
    rows = [
        (half + 0.026, z0),
        (half + 0.026, z0 + foot - 0.03),
        (half + 0.018, z0 + foot - 0.012),
        (half + 0.004, z0 + foot),
        (half, z0 + foot),
        (half, z1 - 0.12),
        (half + 0.006, z1 - 0.115),
        (half + 0.01, z1 - 0.1),
        (half + 0.006, z1 - 0.09),
        (half + 0.012, z1 - 0.075),
        (half + 0.03, z1 - 0.05),
        (half + 0.036, z1 - 0.045),
        (half + 0.036, z1 - 0.018),
        (half + 0.026, z1 - 0.004),
        (half + 0.01, z1),
    ]
    bits.add("Oak", square(x, y, rows))
    low, high = z0 + foot + 0.05, z1 - 0.17
    inner = half * 0.68
    if high - low < 0.2:
        return
    for turn_ in range(4):
        face = Matrix.Translation((x, y, (low + high) / 2)) @ Matrix.Rotation(
            turn_ * math.pi / 2, 4, "Z"
        )
        # X along the face, Y up, Z out of it.
        face = (
            face
            @ Matrix.Translation((0.0, -half, 0.0))
            @ Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
        )
        tall = (high - low) / 2
        rim = [(0.0, 0.0), (0.004, 0.006), (0.012, 0.006), (0.018, 0.0), (0.018, -0.002)]
        loops = [
            [
                face @ Vector((a * (inner - d), b * (tall - d), out))
                for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))
            ]
            for d, out in rim
        ]
        bits.add("Oak", loft(loops, False, False))
        drop(bits, face, tall * 1.72, inner * 0.42, 0.016)
    if finial:
        urn(bits, x, y, z1)


def urn(bits, x, y, z, size=1.0):
    """A carved basket of fruit on its foot."""
    profile = [
        (0.062, 0.0),
        (0.062, 0.018),
        (0.034, 0.03),
        (0.022, 0.05),
        (0.034, 0.066),
        (0.03, 0.072),
    ]
    bits.add(
        "Oak",
        move(
            lathe(
                [(0.0, 0.0), *[(r * size, h * size) for r, h in profile], (0.0, 0.074 * size)], 12
            ),
            (x, y, z),
        ),
    )

    def lobed(rows, count, twist):
        made = []
        for round_, height, deep in rows:
            made.append(
                [
                    (
                        x
                        + size
                        * round_
                        * (1.0 + deep * (-1) ** k)
                        * math.cos(math.pi * k / count + twist * height),
                        y
                        + size
                        * round_
                        * (1.0 + deep * (-1) ** k)
                        * math.sin(math.pi * k / count + twist * height),
                        z + size * height,
                    )
                    for k in range(2 * count)
                ]
            )
        return loft(made)

    bowl = [
        (0.03, 0.07, 0.0),
        (0.058, 0.086, 0.10),
        (0.080, 0.115, 0.10),
        (0.088, 0.15, 0.07),
        (0.096, 0.158, 0.0),
        (0.096, 0.17, 0.0),
        (0.08, 0.174, 0.0),
    ]
    bits.add("Oak", lobed(bowl, 9, 0.0))
    heap = []
    for row in range(8):
        t = row / 7
        heap.append(
            (
                0.004 + 0.080 * (1.0 - t**2.1) ** 0.62,
                0.168 + 0.175 * t,
                0.17 * (-1) ** row * (1.0 - 0.6 * t),
            )
        )
    bits.add("Oak", lobed(heap, 7, 3.0))


# --- steps ---------------------------------------------------------------------------------------------------------
def step(bits, front, back, out, top, under, ends=True):
    """One step: a riser under an oak nosing bound in brass, linoleum behind it to the next. `front` and `back` are
    plan lines of as many points; `out` the way each front point looks."""
    rows = [Vector((x, y, 0.0)) for x, y in front]
    outs = [Vector((x, y, 0.0)).normalized() for x, y in out]

    def along(section):
        return loft([[p + o * reach + UP * z for reach, z in section] for p, o in zip(rows, outs)])

    bits.add(
        "Oak",
        along(
            [
                (-0.062, top - 0.004),
                (-0.062, top),
                (0.017, top),
                (0.026, top - 0.006),
                (0.029, top - 0.017),
                (0.026, top - 0.029),
                (0.016, top - 0.036),
                (-0.02, top - 0.036),
            ]
        ),
    )
    if top - 0.036 - under > 0.005:
        bits.add(
            "Oak", along([(0.0, under), (0.0, top - 0.034), (-0.016, top - 0.034), (-0.016, under)])
        )
    bits.add(
        "Brass",
        along(
            [
                (-0.036, top + 0.0002),
                (-0.034, top + 0.002),
                (-0.012, top + 0.002),
                (-0.010, top + 0.0002),
            ]
        ),
    )
    floor = []
    for (p, o), (x, y) in zip(zip(rows, outs), back):
        a, b = p - o * 0.058, Vector((x, y, 0.0))
        floor.append(
            [
                a + UP * (top - 0.001),
                b + UP * (top - 0.001),
                b + UP * (top - 0.02),
                a + UP * (top - 0.02),
            ]
        )
    bits.add("Lino", loft(floor))


def half_width(x, inner):
    t = min(max((x - FOOT) / (RUN - FOOT), 0.0), 1.0)
    return inner + (FAN - inner) * (1.0 - t) ** 1.8


def central(bits, kind):
    """The flight up the middle, its steps' fronts bowed and as wide as the fan is there."""
    rise, inner = kind["rise"] - kind["side"], kind["inner"]
    count = round(rise / RISER)
    going, high = RUN / count, rise / count

    def line(k, wide):
        """The k-th front's x at its middle, its bow kept level with a straight step's over its width."""
        bow = BOW if kind["fan"] else 40.0
        return (k + 0.5) * going - wide * wide / (6.0 * bow), bow

    fronts = []
    for k in range(count):
        wide = FAN if k == 0 and kind["fan"] else inner
        for _ in range(12):
            middle, bow = line(k, wide)
            if kind["fan"] and k > 0:
                wide = half_width(middle + wide * wide / (2.0 * bow), inner) - WEB
            elif not kind["fan"]:
                wide = inner - 0.004
        middle, bow = line(k, wide)
        pieces = max(4, 2 * round(wide / 0.17)) if kind["fan"] else 6
        ys = [-wide + 2.0 * wide * i / pieces for i in range(pieces + 1)]
        fronts.append(
            ([(middle + y * y / (2.0 * bow), y) for y in ys], [(-1.0, y / bow) for y in ys], wide)
        )
    for k, (front, out, wide) in enumerate(fronts):
        top = (k + 1) * high
        if k + 1 < count:
            narrow = fronts[k + 1][2]
            middle, bow = line(k + 1, narrow)
            back = [
                (middle + (y * narrow / wide) ** 2 / (2.0 * bow) + 0.012, y * narrow / wide)
                for _, y in front
            ]
        else:
            back = [(RUN + DEEP - 0.02, y) for _, y in front]
        if k == 0 and kind["fan"]:
            # The lowest comes round the newels' feet.
            for sign, at in ((-1.0, 0), (1.0, len(front))):
                x, y = front[0 if at == 0 else -1]
                curl = []
                for turn_ in range(1, 7):
                    angle = math.radians(20.0 + 80.0 * turn_ / 6)
                    curl.append(
                        (
                            (
                                x + 0.27 * (1.0 - math.cos(angle)) - 0.016,
                                y + sign * 0.27 * (math.sin(angle) - 0.342),
                            ),
                            (-math.cos(angle), sign * math.sin(angle)),
                        )
                    )
                closing = [(FOOT, y + sign * 0.02)] * len(curl)
                if at == 0:
                    front = [p for p, _ in reversed(curl)] + front
                    out = [o for _, o in reversed(curl)] + out
                    back = closing + back
                else:
                    front, out, back = (
                        front + [p for p, _ in curl],
                        out + [o for _, o in curl],
                        back + closing,
                    )
        step(bits, front, back, out, top, k * high)
    return rise, high


def curb(low):
    """A string's section by where its slope is: (out, up from the slope); `low` where its foot is, from it."""
    return [
        (-WEB, low),
        (-WEB, CURB - 0.05),
        (-WEB - 0.012, CURB - 0.042),
        (-WEB - 0.012, CURB - 0.012),
        (-WEB, CURB),
        (0.078, CURB),
        (0.09, CURB - 0.012),
        (0.09, CURB - 0.042),
        (0.076, CURB - 0.052),
        (0.076, CURB - 0.115),
        (0.066, CURB - 0.125),
        (0.066, min(low + 0.085, CURB - 0.14)),
        (0.08, min(low + 0.07, CURB - 0.145)),
        (0.08, low),
    ]


def string(bits, run, s0, s1, floor=None):
    """An oak string along a run, never under a floor."""
    rows = []
    for s in run.stations(s0, s1):
        foot = run.place(s)[3]
        low = -UNDER if floor is None else max(-UNDER, floor - foot)
        rows.append([run.at(s, v, off) for off, v in curb(low)])
    bits.add("Oak", loft(rows))


def sloped(corners, thick):
    """A flat board of any four corners, so thick down from them."""
    top = [Vector(c) for c in corners]
    return loft([top, [c - UP * thick for c in top]])


def framed(corners, inset, thick=0.012, out=None):
    """A raised moulding round four corners of a plane, set in from them."""
    c = [Vector(p) for p in corners]
    normal = (c[1] - c[0]).cross(c[2] - c[0]).normalized()
    if out is not None and normal.dot(Vector(out)) < 0.0:
        normal = -normal
    middle = sum(c, Vector()) / 4

    def ring(reach, proud):
        made = []
        for index in range(4):
            before = (c[index - 1] - c[index]).normalized()
            after = (c[(index + 1) % 4] - c[index]).normalized()
            made.append(
                c[index]
                + (before + after) * reach / max(before.cross(after).length, 0.2)
                + normal * proud
            )
        return made

    del middle
    profile = [
        (inset, 0.0),
        (inset + 0.006, thick * 0.8),
        (inset + 0.02, thick),
        (inset + 0.034, thick * 0.35),
        (inset + 0.046, thick * 0.3),
        (inset + 0.05, 0.0),
    ]
    return loft([ring(reach, proud) for reach, proud in profile], False, False)


def soffits(bits, kind, rise):
    """What closes a storey from beneath: oak boards with raised frames."""
    inner, outer, side = kind["inner"], kind["outer"], kind["side"]
    slope = rise / RUN
    first = FOOT + 0.045
    stations = [first, 1.0, 1.4, 1.9, 2.4, RUN + 0.02]
    if not kind["fan"]:
        stations = [0.0, 0.35, FOOT, *stations[1:]]
    rows = []
    for x in stations:
        wide = (half_width(x, inner) if kind["fan"] else inner) - 0.02
        z = max(slope * x - UNDER, -0.1)
        rows.append([(x, -wide, z), (x, wide, z), (x, wide, z + 0.02), (x, -wide, z + 0.02)])
    bits.add("Oak", loft(rows))
    if kind["fan"]:
        bits.add(
            "Oak",
            slab(first - 0.02, first, -FAN, FAN, -0.03, slope * first - UNDER + 0.02, 0.0),
        )
    for sign in (-1.0, 1.0):
        a, b = 1.35, RUN - 0.12
        near = [
            (a, sign * 0.1),
            (b, sign * 0.1),
            (b, sign * (inner - 0.14)),
            (a, sign * (inner - 0.14)),
        ]
        bits.add(
            "Oak", framed([(x, y, slope * x - UNDER) for x, y in near], 0.0, 0.014, (0, 0, -1))
        )
    # The landing's.
    low = rise - UNDER
    bits.add(
        "Oak", slab(RUN - 0.06, RUN + DEEP - 0.01, -inner - 0.1, inner + 0.1, low, low + 0.03, 0.0)
    )
    for y0, y1 in ((-inner + 0.06, -0.06), (0.06, inner - 0.06)):
        bits.add(
            "Oak",
            framed(
                [
                    (RUN + 0.14, y0, low),
                    (RUN + DEEP - 0.16, y0, low),
                    (RUN + DEEP - 0.16, y1, low),
                    (RUN + 0.14, y1, low),
                ],
                0.0,
                0.014,
                (0, 0, -1),
            ),
        )
    # The side flights'.
    for sign in (-1.0, 1.0):
        lean = side / (outer - inner)

        def at(x, reach, sign=sign, lean=lean):
            return (x, sign * (inner + reach), rise + lean * reach - UNDER)

        long = outer - inner
        board = [
            at(RUN - 0.05, 0.05),
            at(RUN + DEEP - 0.01, 0.05),
            at(RUN + DEEP - 0.01, long),
            at(RUN - 0.05, long),
        ]
        bits.add("Oak", sloped([(x, y, z + 0.02) for x, y, z in board], 0.02))
        bits.add(
            "Oak",
            framed(
                [
                    at(RUN + 0.14, 0.18),
                    at(RUN + DEEP - 0.16, 0.18),
                    at(RUN + DEEP - 0.16, long - 0.14),
                    at(RUN + 0.14, long - 0.14),
                ],
                0.0,
                0.014,
                (0, 0, -1),
            ),
        )
        head = kind["rise"]
        bits.add(
            "Oak",
            slab(
                RUN - 0.06,
                RUN + DEEP - 0.01,
                sign * (outer - 0.012),
                sign * (outer + 0.035),
                head - UNDER - 0.012,
                head - 0.024,
                0.0,
            ),
        )


def flanks(bits, kind, rise):
    """The two flights from the landing to port and starboard, their balustrades over the well."""
    inner, outer, side = kind["inner"], kind["outer"], kind["side"]
    count = round(side / RISER)
    going, high = (outer - inner) / count, side / count
    x0, x1 = RUN + WEB, RUN + DEEP - 0.012
    for sign in (-1.0, 1.0):
        for k in range(count):
            y = sign * (inner + (k + 0.5) * going)
            behind = sign * (inner + (k + 1.5) * going) if k + 1 < count else sign * outer
            step(
                bits,
                [(x0, y), (x1, y)],
                [(x0, behind + sign * 0.012), (x1, behind + sign * 0.012)],
                [(0.0, -sign)] * 2,
                rise + (k + 1) * high,
                rise + k * high,
            )
        run = Run([(RUN, sign * inner), (RUN, sign * outer)], [rise, rise + side], sign)
        # Its outer face looks aft, over the well.
        run.out = 1.0 if run.place(0.0)[2].x < 0.0 else -1.0
        run.out *= sign
        if run.place(0.1)[2].x > 0.0:
            run.out = -run.out
        string(bits, run, 0.05, run.long)
        balustrade(bits, run, 0.13, run.long - 0.13, 1)
        # A skirting up the wall beside it.
        wall = Run(
            [(RUN + DEEP - 0.012, sign * inner), (RUN + DEEP - 0.012, sign * outer)],
            [rise, rise + side],
        )
        bits.add(
            "Oak",
            wall.bar(
                0.0,
                wall.long,
                [(-0.022, -0.05), (0.004, -0.05), (0.004, 0.33), (-0.01, 0.345), (-0.022, 0.33)],
            ),
        )
    # The landing beyond the fan's top step, under the first of each.
    for sign in (-1.0, 1.0):
        y0, y1 = sign * (inner - WEB - 0.01), sign * (inner + 0.5 * going + 0.004)
        bits.add(
            "Lino", slab(RUN - 0.02, RUN + DEEP - 0.012, y0, y1, rise - 0.02, rise - 0.001, 0.0)
        )


def wall(bits, kind, rise):
    """The panelled wall behind: flat oak panels over the flights, their feet raked with them, a cornice over all."""
    inner, outer, side = kind["inner"], kind["outer"], kind["side"]
    head = kind.get("head", kind["rise"])
    face = RUN + DEEP - 0.012

    def on(y, z, proud=0.0):
        return Vector((face - proud, y, z))

    reach = outer - 0.004
    low = -0.04 if kind["fan"] else rise - 0.4
    bits.add("Oak", timber(slab(face, face + 0.01, -reach, reach, low, head - 0.04, 0.0), "Oak", 2))
    top = head - 0.30

    def foot(y):
        return (
            rise
            + 0.30
            + side * max(0.0, abs(y) - inner) / (outer - inner)
            + (0.14 if abs(y) > inner else 0.0)
        )

    def stile(y, half, z0, z1, proud=0.022):
        rows = [
            (-half, 0.0),
            (-half, proud * 0.7),
            (-half + 0.01, proud),
            (half - 0.01, proud),
            (half, proud * 0.7),
            (half, 0.0),
        ]
        bits.add("Oak", loft([[on(y + a, z, p) for a, p in rows] for z in (z0, z1)]))

    # The middle bay is the clock's, or a picture's.
    edges = [
        0.90 if "head" in kind else 0.80,
        1.36 if inner > 1.1 else 1.10,
        (inner + outer) / 2 + 0.22,
        outer - 0.07,
    ]
    for sign in (-1.0, 1.0):
        for y in edges[:1] + edges[2:]:
            stile(sign * y, 0.062, foot(y) - 0.16, head - 0.2)
        spans = ((edges[0] + 0.08, edges[2] - 0.08), (edges[2] + 0.08, edges[3] - 0.08))
        for y0, y1 in spans:
            corners = [
                on(sign * y0, foot(y0) + 0.04),
                on(sign * y1, foot(y1) + 0.04),
                on(sign * y1, top - 0.02),
                on(sign * y0, top - 0.02),
            ]
            bits.add("Oak", framed(corners, 0.0, 0.016, (-1, 0, 0)))
    if "head" not in kind:
        bits.add(
            "Oak",
            framed(
                [
                    on(-0.70, rise + 0.36),
                    on(0.70, rise + 0.36),
                    on(0.70, top - 0.02),
                    on(-0.70, top - 0.02),
                ],
                0.0,
                0.016,
                (-1, 0, 0),
            ),
        )
    # A dado under it on the landing.
    bits.add(
        "Oak",
        loft(
            [
                [
                    on(y, z, p)
                    for p, z in (
                        (0.0, rise + 0.20),
                        (0.02, rise + 0.21),
                        (0.026, rise + 0.225),
                        (0.02, rise + 0.24),
                        (0.0, rise + 0.25),
                    )
                ]
                for y in (-inner, inner)
            ]
        ),
    )
    bits.add(
        "Oak",
        loft(
            [
                [
                    on(y, z, p)
                    for p, z in (
                        (0.0, rise - 0.02),
                        (0.018, rise - 0.02),
                        (0.018, rise + 0.11),
                        (0.006, rise + 0.13),
                        (0.0, rise + 0.13),
                    )
                ]
                for y in (-inner, inner)
            ]
        ),
    )
    # The cornice: a frieze, dentils, a deep crown.
    crown = [
        (0.0, head - 0.24),
        (0.024, head - 0.235),
        (0.028, head - 0.21),
        (0.016, head - 0.2),
        (0.016, head - 0.145),
        (0.05, head - 0.12),
        (0.075, head - 0.09),
        (0.08, head - 0.06),
        (0.0, head - 0.05),
    ]
    bits.add("Oak", loft([[on(y, z, p) for p, z in crown] for y in (-reach, reach)]))
    teeth = round(2 * reach / 0.085)
    for index in range(teeth):
        y = -reach + 2 * reach * (index + 0.5) / teeth
        bits.add(
            "Oak",
            slab(face - 0.036, face - 0.014, y - 0.022, y + 0.022, head - 0.19, head - 0.15, 0.0),
        )
    if kind["fan"]:
        # Under the landing, seen from the storey below.
        for y0, y1 in ((-outer + 0.12, -1.15), (-1.0, 1.0), (1.15, outer - 0.12)):
            bits.add(
                "Oak",
                framed(
                    [on(y0, 0.16), on(y1, 0.16), on(y1, rise - 0.46), on(y0, rise - 0.46)],
                    0.0,
                    0.016,
                    (-1, 0, 0),
                ),
            )


def storey(name, at, kind):
    bits = Bits()
    inner = kind["inner"]
    rise, high = central(bits, kind)
    slope = rise / RUN
    if kind["fan"]:
        for sign in (-1.0, 1.0):
            xs = [FOOT + (RUN - FOOT) * i / 14 for i in range(15)]
            run = Run([(x, sign * half_width(x, inner)) for x in xs], [slope * x for x in xs])
            if run.place(0.3)[2].y * sign < 0.0:
                run.out = -run.out
            string(bits, run, 0.0, run.long, -0.05)
            balustrade(bits, run, 0.14, run.long - 0.12, 2)
            newel(bits, FOOT, sign * FAN, 0.0, 1.30, 0.125)
        middle = Run([(0.36, 0.0), (RUN - 0.11, 0.0)], [slope * 0.36, slope * (RUN - 0.11)])
        web = [
            (-0.075, -0.06),
            (0.075, -0.06),
            (0.075, CURB - 0.05),
            (0.09, CURB - 0.042),
            (0.09, CURB - 0.012),
            (0.078, CURB),
        ]
        web += [(-0.078, CURB), (-0.09, CURB - 0.012), (-0.09, CURB - 0.042), (-0.075, CURB - 0.05)]
        bits.add("Oak", middle.bar(0.0, middle.long, web))
        balustrade(bits, middle, 0.03, middle.long - 0.10, 2)
        # The pier at its foot carries the lamp; a newel ends it on the landing.
        newel(bits, 0.22, 0.0, 0.0, 1.36, 0.165, False, high + 0.12)
        newel(bits, RUN - 0.11, 0.0, rise - 0.16, rise + 1.03, 0.105, False, 0.30)
    else:
        for sign in (-1.0, 1.0):
            run = Run(
                [(0.31, sign * (inner + 0.0625)), (RUN, sign * (inner + 0.0625))],
                [slope * 0.31, rise],
            )
            if run.place(0.3)[2].y * sign < 0.0:
                run.out = -run.out
            string(bits, run, 0.0, run.long, -0.05)
            balustrade(bits, run, 0.12, run.long - 0.12, 2)
            newel(bits, 0.31, sign * (inner + 0.0625), 0.0, 1.24, 0.1)
    for sign in (-1.0, 1.0):
        newel(
            bits,
            RUN,
            sign * (inner + (0.0 if kind["fan"] else 0.0625)),
            rise - 0.36,
            rise + 1.26,
            0.115,
            True,
            0.40,
        )
    flanks(bits, kind, rise)
    soffits(bits, kind, rise)
    wall(bits, kind, rise)
    if "beside" in kind:
        # Oak from its side flights out to the hall's walls: to port over the way down only.
        for sign, foot in ((-1.0, 0.0), (1.0, kind["rise"] - UNDER - 0.12)):
            y0, y1 = sign * (kind["outer"] - 0.02), sign * kind["beside"][sign > 0.0]
            board = slab(RUN - 0.01, RUN + 0.02, y0, y1, foot, kind["rise"] - 0.1, 0.0)
            bits.add("Oak", timber(board, "Oak", 2))
    return bits.into(name, at)


def skirt(name, at, kind, way=None):
    """Panelling from a lowest storey's strings down to the deck; `way`: from there to there under its port side is open."""
    bits = Bits()
    inner, outer, side = kind["inner"], kind["outer"], kind["side"]
    rise = kind["rise"] - side
    slope = rise / RUN
    for sign in (-1.0, 1.0):
        shut, under = way if way and sign > 0.0 else (RUN, RUN)
        if kind["fan"]:
            xs = [FOOT + (RUN - FOOT) * i / 14 for i in range(15)]
            line = [(x, sign * (half_width(x, inner) + 0.02)) for x in xs]
        else:
            xs = [0.31, shut]
            line = [(x, sign * (inner + 0.07)) for x in xs]
        rows = [[(x, y, -0.02), (x, y, max(slope * x - UNDER + 0.04, 0.0))] for x, y in line]
        rows = [
            [
                *row,
                (row[1][0], row[1][1] - sign * 0.02, row[1][2]),
                (row[0][0], row[0][1] - sign * 0.02, row[0][2]),
            ]
            for row in rows
        ]
        bits.add("Oak", loft(rows))
        run = Run(line, [0.0] * len(line))
        if run.place(0.3)[2].y * sign < 0.0:
            run.out = -run.out
        bits.add(
            "Oak",
            run.bar(
                0.0,
                run.long,
                [(-0.01, 0.0), (0.024, 0.0), (0.024, 0.13), (0.01, 0.15), (-0.01, 0.15)],
            ),
        )
        # Under the flight to that side: its foot raked, a panel in it.
        lean = side / (outer - inner)
        far = outer - 0.004
        x = under - 0.02
        face = [
            (x, sign * (inner + 0.06), 0.0),
            (x, sign * far, 0.0),
            (x, sign * far, kind["rise"] - UNDER + 0.03),
            (x, sign * (inner + 0.06), rise - UNDER + 0.07),
        ]
        bits.add("Oak", loft([face, [(p[0] + 0.02, p[1], p[2]) for p in face]]))
        a, b = inner + 0.24, far - 0.14
        panel = [
            (x, sign * a, 0.26),
            (x, sign * b, 0.26),
            (x, sign * b, rise + lean * (b - inner) - UNDER - 0.16),
            (x, sign * a, rise + lean * (a - inner) - UNDER - 0.16),
        ]
        bits.add("Oak", framed(panel, 0.0, 0.016, (-1, 0, 0)))
        bits.add(
            "Oak", slab(x - 0.024, x + 0.004, sign * (inner + 0.06), sign * far, 0.0, 0.14, 0.004)
        )
    return bits.into(name, at)


# --- the galleries round the wells ----------------------------------------------------------------------------------
# The cased beam under a deck's edge: (into the well, up from the deck), moulded to the hall as to the well.
CASED = [
    (-0.13, -0.36),
    (0.02, -0.36),
    (0.03, -0.345),
    (0.03, -0.325),
    (0.018, -0.312),
    (0.018, -0.19),
    (0.03, -0.18),
    (0.045, -0.15),
    (0.065, -0.12),
    (0.07, -0.085),
    (0.07, -0.03),
    (0.06, -0.013),
    (-0.13, -0.013),
    (-0.13, -0.095),
    (-0.19, -0.095),
    (-0.19, -0.115),
    (-0.175, -0.14),
    (-0.155, -0.165),
    (-0.142, -0.19),
    (-0.13, -0.2),
    (-0.13, -0.312),
    (-0.142, -0.325),
    (-0.142, -0.345),
]
# And the curb over it, which the balustrade stands on.
KERB = [
    (-0.13, -0.014),
    (0.06, -0.014),
    (0.07, 0.0),
    (0.07, 0.03),
    (0.055, 0.045),
    (-0.10, 0.045),
    (-0.115, 0.03),
    (-0.115, 0.004),
    (-0.13, 0.0),
]


def cased(bits, legs, section):
    """An opening's edge in legs, each on from the last with the well to its starboard hand: a section of
    (into the well, up) carried along them, mitred where two meet."""
    lines = [[Vector((x, y, 0.0)) for x, y in leg] for leg in legs]
    ahead = [[(b - a).normalized() for a, b in zip(line, line[1:])] for line in lines]
    for index, (line, ways) in enumerate(zip(lines, ahead)):
        rows = []
        for spot, at in enumerate(line):
            one = ways[spot - 1] if spot else (ahead[index - 1][-1] if index else ways[0])
            other = (
                ways[spot]
                if spot < len(ways)
                else (ahead[index + 1][0] if index + 1 < len(ahead) else ways[-1])
            )
            ins = [Vector((way.y, -way.x, 0.0)) for way in (one, other)]
            mitre = (ins[0] + ins[1]).normalized()
            mitre /= max(mitre.dot(ins[0]), 0.2)
            rows.append([at + mitre * off + UP * v for off, v in section])
        bits.add("Oak", loft(rows))


def leaves(bits, run):
    """Carved leaves along both faces of a straight or a bowed stretch of it."""
    count = max(1, round(run.long / 0.105))
    for index in range(count):
        s = run.long * (index + 0.5) / count
        bits.add("Oak", husk(run.frame(s, -0.25, 0.018), 0.036, 0.04, 0.013))
        back = run.frame(s, -0.256, -0.13) @ Matrix.Rotation(math.pi, 4, "Y")
        bits.add("Oak", husk(back, 0.032, 0.036, 0.012))


def inward(run, point):
    """A run turned to look toward a point over the well."""
    at, _, out, _ = run.place(run.long / 2)
    if out.dot(Vector((point[0], point[1], 0.0)) - at) < 0.0:
        run.out = -run.out
    return run


def console(bits, x, y, out):
    """A carved bracket under a pedestal, on the beam's face."""
    way = Vector((out[0], out[1], 0.0)).normalized()
    across = Vector((-way.y, way.x, 0.0))
    outline = [
        (0.0, -0.02),
        (0.13, -0.02),
        (0.135, -0.06),
        (0.105, -0.10),
        (0.09, -0.16),
        (0.10, -0.21),
        (0.07, -0.255),
        (0.03, -0.27),
        (0.0, -0.28),
    ]
    middle = Vector((x, y, 0.0)) + way * 0.06
    bits.add(
        "Oak",
        loft([[middle + way * a + across * b + UP * z for a, z in outline] for b in (-0.06, 0.06)]),
    )


# A gallery's pedestals: the columns stand on them.
PEDESTAL = 1.06
# A pedestal's clear half, and the fifths a bow is parted in.
CLEAR, FIFTHS = 0.125, 5


def circle(outer, back, shoulder):
    """A bow's radius and half its angle, from how far aft of the first step its middle and its shoulders are."""
    sag, reach = back - shoulder, outer + 0.02
    radius = (reach * reach + sag * sag) / (2.0 * sag)
    return radius, math.asin(reach / radius)


def well(name, at, kind, bow=None):
    bits = Bits()
    edge = kind["outer"] + 0.02
    over = (1.6, 0.0)
    aft = FOOT if bow is None else -bow[1]
    port, starboard = [(aft, edge), (RUN, edge)], [(RUN, -edge), (aft, -edge)]
    # A pedestal at each corner, but where the fan's own newel stands in its place.
    alone = bow is not None or edge - FAN > 0.2
    for sign in (-1.0, 1.0):
        for x in (aft, RUN) if alone else (RUN,):
            newel(bits, x, sign * edge, 0.0, PEDESTAL, 0.115, False)
            console(bits, x, sign * edge, (0.0, -sign))
    if bow is None:
        across = [(aft, -edge), (aft, edge)]
        cased(bits, [starboard, across, port], CASED)
        # The curb goes in from the corners to the newels of the flight that stands on it.
        near = FAN + 0.12
        if alone:
            cased(bits, [starboard, [(aft, -edge), (aft, -near)]], KERB)
            cased(bits, [[(aft, near), (aft, edge)], port], KERB)
        else:
            cased(bits, [starboard], KERB)
            cased(bits, [port], KERB)
        lines = [starboard, across, port]
    else:
        radius, spread = circle(kind["outer"], *bow)
        turns = [spread * (i / 12 - 1.0) for i in range(25)]
        line = [(radius * (1.0 - math.cos(a)) - bow[0], radius * math.sin(a)) for a in turns]
        lines = [starboard, line, port]
        cased(bits, lines, CASED)
        cased(bits, lines, KERB)
        run = inward(Run(line, [0.0] * len(line)), over)
        # An oak border on the deck behind it, over the floor's square edge, as wide as its pedestals.
        most = edge + 0.13
        for finish, section in (
            ("Oak", ((-0.34, -0.012), (-0.10, -0.012), (-0.10, 0.008), (-0.335, 0.008))),
            ("White", ((-0.36, -0.112), (-0.10, -0.112), (-0.10, -0.09), (-0.36, -0.09))),
        ):
            rows = [
                [run.at(s, v, off) for off, v in section] for s in run.stations(0.0, run.long, 0.2)
            ]
            for corner in (corner for row in rows for corner in row):
                corner.y = min(max(corner.y, -most), most)
            bits.add(finish, loft(rows))
    for line in lines:
        leaves(bits, inward(Run(line, [0.0] * len(line)), over))
    return bits.into(name, at)


def bay(name, at, long, grilles):
    """A straight stretch between two pedestals `long` apart."""
    bits = Bits()
    run = Run([(-long / 2, 0.0), (long / 2, 0.0)], [0.0, 0.0])
    balustrade(bits, run, CLEAR - 0.01, long - CLEAR + 0.01, grilles, 1.0, 0.04)
    return bits.into(name, at)


def bow_bay(name, at, outer, back, shoulder):
    bits = Bits()
    radius, spread = circle(outer, back, shoulder)
    half = (radius * spread - CLEAR) / FIFTHS / radius
    turns = [half * (i / 6 - 1.0) for i in range(13)]
    run = Run([(-radius * math.cos(a), radius * math.sin(a)) for a in turns], [0.0] * 13)
    low, top = 0.04, 1.0 - HAND
    handrail(bits, run, 0.0, run.long, 1.0)
    for s in (0.029, run.long - 0.029):
        post(bits, run, s, low, top, 0.029)
    grille(bits, run, 0.058, run.long - 0.058, low, top)
    return bits.into(name, at)


def column(at):
    """An oak column: a moulded base, a shaft swelling a little, a leafy capital."""
    bits = Bits()
    bits.add("Oak", square(0.0, 0.0, [(0.105, 0.0), (0.105, 0.04), (0.098, 0.046)]))
    shaft = [
        (0.0, 0.044),
        (0.098, 0.046),
        (0.102, 0.058),
        (0.094, 0.07),
        (0.08, 0.076),
        (0.08, 0.084),
        (0.088, 0.092),
        (0.082, 0.102),
        (0.072, 0.106),
    ]
    shaft += [
        (0.0725, 0.3),
        (0.071, 0.5),
        (0.066, 0.7),
        (0.061, 0.846),
        (0.068, 0.85),
        (0.068, 0.86),
        (0.06, 0.864),
        (0.062, 0.90),
        (0.075, 0.94),
        (0.088, 0.958),
        (0.0, 0.958),
    ]
    bits.add("Oak", lathe(shaft, 16))
    bits.add(
        "Oak", square(0.0, 0.0, [(0.088, 0.956), (0.104, 0.968), (0.108, 0.975), (0.108, 1.0)])
    )
    for row, (z, tall, count, turn_) in enumerate(
        ((0.866, 0.05, 8, 0.0), (0.895, 0.058, 8, math.pi / 8))
    ):
        for k in range(count):
            angle = 2 * math.pi * k / count + turn_
            way = Vector((math.cos(angle), math.sin(angle), 0.0))
            round_ = 0.062 + 0.006 * row
            spine = [
                way * (round_ + o) + UP * (z + h)
                for o, h in (
                    (0.002, 0.0),
                    (0.006, tall * 0.5),
                    (0.018, tall * 0.9),
                    (0.034, tall * 0.86),
                )
            ]
            bits.add("Oak", leaf(spine, [0.02, 0.022, 0.016, 0.004], way, 0.004, 0.0))
    return bits.into("grand_column", at)


# --- what stands on the middle piers --------------------------------------------------------------------------------
class Clay:
    """A figure modelled in soft balls, then cut to its faces."""

    def __init__(self, resolution, threshold=0.6):
        self.data = bpy.data.metaballs.new("clay")
        self.data.resolution = resolution
        self.data.threshold = threshold

    def ball(self, x, y, z, radius, squash=(1.0, 1.0, 1.0)):
        made = self.data.elements.new(type="ELLIPSOID")
        made.co, made.radius = (x, y, z), radius * 1.9
        made.size_x, made.size_y, made.size_z = squash

    def limb(self, points, radii, steps=4, squash=(1.0, 1.0, 1.0)):
        for (a, b), (r0, r1) in zip(zip(points, points[1:]), zip(radii, radii[1:])):
            for i in range(steps + 1):
                p = Vector(a).lerp(Vector(b), i / steps)
                self.ball(p.x, p.y, p.z, r0 + (r1 - r0) * i / steps, squash)

    def cut(self, faces):
        shape = bpy.data.objects.new("clay", self.data)
        bpy.context.scene.collection.objects.link(shape)
        bpy.context.view_layer.update()
        seen = shape.evaluated_get(bpy.context.evaluated_depsgraph_get())
        held = bpy.data.objects.new("skin", bpy.data.meshes.new_from_object(seen))
        bpy.data.objects.remove(shape, do_unlink=True)
        bpy.context.scene.collection.objects.link(held)
        fewer = held.modifiers.new("fewer", "DECIMATE")
        fewer.ratio = min(1.0, faces / max(1, len(held.data.polygons) * 2))
        bpy.context.view_layer.update()
        seen = held.evaluated_get(bpy.context.evaluated_depsgraph_get())
        body = bmesh.new()
        body.from_mesh(bpy.data.meshes.new_from_object(seen))
        bpy.data.objects.remove(held, do_unlink=True)
        return body


def boy(at):
    """A winged boy in bronze, one arm up with a torch."""
    clay = Clay(0.0095)
    # He looks aft, his weight on one leg, the other knee bent before it.
    clay.limb(
        [(0.012, 0.034, 0.035), (0.0, 0.040, 0.14), (0.004, 0.036, 0.25)], [0.017, 0.025, 0.037]
    )
    clay.limb(
        [(-0.012, -0.055, 0.045), (-0.045, -0.048, 0.15), (-0.004, -0.036, 0.25)],
        [0.016, 0.024, 0.036],
    )
    for y, x in ((0.034, 0.0), (-0.055, -0.026)):
        clay.ball(x, y, 0.018, 0.016, (1.0, 0.7, 0.55))
        clay.ball(x - 0.024, y, 0.014, 0.014, (1.0, 0.8, 0.5))
        clay.ball(x + 0.02, y, 0.02, 0.013, (0.8, 0.7, 0.7))
    clay.ball(0.014, 0.03, 0.272, 0.036)
    clay.ball(0.014, -0.03, 0.272, 0.036)
    clay.limb(
        [(-0.004, 0.0, 0.295), (-0.016, 0.0, 0.345), (-0.004, 0.0, 0.42)], [0.045, 0.047, 0.043], 3
    )
    clay.ball(-0.004, 0.024, 0.452, 0.034)
    clay.ball(-0.004, -0.024, 0.452, 0.034)
    clay.limb(
        [(0.0, 0.054, 0.462), (-0.012, 0.092, 0.52), (-0.040, 0.075, 0.60)], [0.023, 0.019, 0.015]
    )
    clay.ball(-0.045, 0.07, 0.622, 0.015)
    clay.limb(
        [(0.0, -0.054, 0.462), (0.012, -0.092, 0.395), (-0.02, -0.062, 0.335)],
        [0.023, 0.019, 0.015],
    )
    clay.ball(-0.028, -0.05, 0.325, 0.014)
    clay.ball(-0.004, 0.0, 0.498, 0.022)
    clay.ball(-0.008, -0.004, 0.565, 0.045, (0.95, 0.88, 1.06))
    clay.ball(-0.028, 0.012, 0.545, 0.018)
    clay.ball(-0.028, -0.020, 0.545, 0.018)
    clay.ball(-0.050, -0.004, 0.556, 0.009)
    for k in range(22):
        height = 0.545 + 0.078 * (k / 21) ** 0.8
        angle, reach = 2.4 * k, 0.047 * math.sqrt(max(0.05, 1.0 - ((height - 0.565) / 0.062) ** 2))
        x, y = 0.004 + reach * math.cos(angle), -0.004 + reach * math.sin(angle)
        if x > -0.022 or height > 0.598:
            clay.ball(x, y, height, 0.0145)
    # A drape across his hips, let fall behind.
    clay.limb(
        [
            (-0.03, 0.045, 0.285),
            (-0.052, 0.0, 0.262),
            (-0.024, -0.052, 0.285),
            (0.045, -0.035, 0.28),
            (0.062, 0.018, 0.20),
            (0.05, 0.03, 0.06),
        ],
        [0.013, 0.016, 0.014, 0.017, 0.019, 0.016],
        10,
    )
    bits = Bits()
    bits.add("Bronze", clay.cut(3800))
    base = [(0.0, 0.0), (0.125, 0.0), (0.125, 0.012), (0.112, 0.022), (0.105, 0.03), (0.0, 0.034)]
    bits.add("Bronze", move(lathe(base, 18), (0.0, 0.0, 0.0)))
    for side in (-1.0, 1.0):
        for k in range(5):
            spread = 0.35 + 0.28 * k
            spine = [
                Vector(
                    (
                        0.034 + 0.03 * t,
                        side * (0.012 + 0.15 * t * math.cos(spread - 0.5)),
                        0.43 + 0.15 * t * math.sin(spread - 0.35),
                    )
                )
                for t in (0.0, 0.35, 0.7, 1.0)
            ]
            bits.add("Bronze", leaf(spine, [0.012, 0.022, 0.02, 0.005], (1, 0, 0.2), 0.004, 0.0))
    torch = [
        (0.0, 0.0),
        (0.009, 0.0),
        (0.014, 0.08),
        (0.017, 0.17),
        (0.026, 0.2),
        (0.046, 0.225),
        (0.05, 0.24),
        (0.042, 0.248),
        (0.0, 0.248),
    ]
    lean = Matrix.Translation((-0.052, 0.074, 0.535)) @ Matrix.Rotation(0.10, 4, "X")
    bits.add("Bronze", move(lathe(torch, 12), matrix=lean))
    rows = []
    for row in range(9):
        t = row / 8
        round_ = (
            0.046 * (math.sin(math.pi * min(1.0, 0.24 + t * 0.76)) ** 0.8) * (1.0 - 0.25 * t)
            + 0.002
        )
        rows.append(
            [
                lean
                @ Vector(
                    (
                        round_ * (1.0 + 0.2 * (-1) ** k) * math.cos(math.pi * k / 7 + 0.7 * t),
                        round_ * (1.0 + 0.2 * (-1) ** k) * math.sin(math.pi * k / 7 + 0.7 * t),
                        0.245 + 0.17 * t,
                    )
                )
                for k in range(14)
            ]
        )
    bits.into("grand_cherub", at)
    flame = Bits()
    flame.add("Opal", loft(rows))
    return flame.into("grand_flame", at)


def candelabrum(at):
    """D deck's gilt stand of lights: two tiers of branches about a baluster."""
    bits = Bits()
    stem = [
        (0.0, 0.0),
        (0.13, 0.0),
        (0.13, 0.02),
        (0.09, 0.04),
        (0.05, 0.07),
        (0.035, 0.12),
        (0.055, 0.2),
        (0.06, 0.25),
        (0.03, 0.33),
        (0.024, 0.4),
        (0.04, 0.43),
        (0.022, 0.48),
        (0.016, 0.62),
        (0.03, 0.65),
        (0.014, 0.69),
        (0.012, 0.8),
        (0.026, 0.82),
        (0.026, 0.835),
        (0.0, 0.84),
    ]
    bits.add("Brass", lathe(stem, 16))
    lights = [(0.0, 0.0, 0.835)]
    for height, reach, count, turn_ in ((0.42, 0.25, 8, 0.0), (0.64, 0.15, 6, 0.4)):
        for k in range(count):
            angle = 2 * math.pi * k / count + turn_
            way = Vector((math.cos(angle), math.sin(angle), 0.0))
            line = spline(
                [
                    way * r + UP * (height + h)
                    for r, h in (
                        (0.02, 0.0),
                        (reach * 0.45, -0.045),
                        (reach * 0.85, -0.01),
                        (reach, 0.045),
                    )
                ],
                4,
            )
            bits.add("Brass", tube(line, 0.0065, 6))
            tip = way * reach + UP * (height + 0.045)
            bits.add(
                "Brass",
                move(
                    lathe(
                        [
                            (0.0, 0.0),
                            (0.024, 0.004),
                            (0.026, 0.01),
                            (0.012, 0.014),
                            (0.012, 0.02),
                            (0.0, 0.02),
                        ],
                        10,
                    ),
                    tip,
                ),
            )
            lights.append((tip.x, tip.y, tip.z + 0.018))
    bits.into("grand_candelabrum", at)
    candles = Bits()
    for x, y, z in lights:
        candles.add(
            "Opal",
            move(
                lathe(
                    [
                        (0.0, 0.0),
                        (0.012, 0.0),
                        (0.019, 0.02),
                        (0.019, 0.04),
                        (0.01, 0.07),
                        (0.0, 0.088),
                    ],
                    8,
                ),
                (x, y, z),
            ),
        )
    return candles.into("grand_candles", at)


def pier_urn(at):
    bits = Bits()
    urn(bits, 0.0, 0.0, 0.0, 1.25)
    return bits.into("grand_urn", at)


def carved(field, mask, place, most, out, squat=1.0):
    """A carving (carving.py) laid on a face in about so many triangles: `place` takes metres to the right of its left
    edge, up from its foot and out of the face to a point; what is left out of it is let into the wall."""
    x, up = field.X / 1000.0, (field.y[-1] - field.Y) * squat / 1000.0
    high = np.where(mask, field.h, -0.004)
    rows, columns = field.h.shape
    at = np.arange(rows * columns).reshape(rows, columns)
    near = mask[:-1, :-1] | mask[1:, :-1] | mask[:-1, 1:] | mask[1:, 1:]
    quads = np.stack([at[:-1, :-1], at[1:, :-1], at[1:, 1:], at[:-1, 1:]], axis=2)[near]
    data = bpy.data.meshes.new("carving")
    data.from_pydata(np.stack([x, up, high], axis=2).reshape(-1, 3).tolist(), [], quads.tolist())
    whole = bpy.data.objects.new("carving", data)
    bpy.context.scene.collection.objects.link(whole)
    thin = whole.modifiers.new("thinned", "DECIMATE")
    thin.ratio = min(1.0, most / (2.0 * len(quads)))
    thinned = whole.evaluated_get(bpy.context.evaluated_depsgraph_get())
    bm = bmesh.new()
    bm.from_mesh(thinned.to_mesh())
    thinned.to_mesh_clear()
    bpy.data.objects.remove(whole)
    bpy.data.meshes.remove(data)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    # Its grain stands, across it and up it a metre to a unit.
    layer = bm.loops.layers.uv.verify()
    laid = bm.faces.layers.int.new(LAID)
    for face in bm.faces:
        face[laid] = 1
        for corner in face.loops:
            corner[layer].uv = corner.vert.co.xy
    for vert in bm.verts:
        vert.co = place(*vert.co)
    return faced(bm, lambda face: out)


# Each numeral's strokes, (across at its foot, across at its head) in its own height.
STROKES = {
    "I": [(0.0, 0.0)],
    "V": [(0.0, -0.22), (0.0, 0.22)],
    "X": [(-0.22, 0.22), (0.22, -0.22)],
}
WIDTHS = {"I": 0.26, "V": 0.56, "X": 0.56}
HOURS = ("XII", "I", "II", "III", "IIII", "V", "VI", "VII", "VIII", "IX", "X", "XI")


def dial(bits, middle, radius):
    """A clock's white face from its middle: Roman hours, a brass rim and hands."""
    bits.add(
        "White",
        move(lathe([(0.0, 0.0), (radius, 0.0), (radius, 0.007), (0.0, 0.007)], 40), matrix=middle),
    )
    rim = [(-0.003, 0.0), (0.012, 0.0), (0.012, 0.012), (0.005, 0.018), (-0.003, 0.010)]
    bits.add("Brass", move(lathe([(radius + r, h) for r, h in rim], 40), matrix=middle))
    tall, foot = radius * 0.24, radius * 0.66
    for hour, name in enumerate(HOURS):
        spot = middle @ Matrix.Rotation(-math.tau * hour / 12, 4, "Z")
        x = -sum(WIDTHS[c] for c in name) / 2
        for letter in name:
            x += WIDTHS[letter] / 2
            for low, high in STROKES[letter]:
                half = 0.055 * tall
                corners = [
                    ((x + low) * tall - half, 0.0),
                    ((x + low) * tall + half, 0.0),
                    ((x + high) * tall + half, tall),
                    ((x + high) * tall - half, tall),
                ]
                stroke = loft(
                    [[Vector((a, foot + b, h)) for a, b in corners] for h in (0.006, 0.0085)]
                )
                bits.add("Iron", move(stroke, matrix=spot))
            x += WIDTHS[letter] / 2
    for turn_, long, half in ((-52.0, 0.50, 0.050), (118.0, 0.74, 0.034)):
        hand = middle @ Matrix.Rotation(math.radians(turn_), 4, "Z")
        shape = [
            (-0.35 * half, -0.12),
            (0.35 * half, -0.12),
            (0.5 * half, long * 0.6),
            (0.0, long),
            (-0.5 * half, long * 0.6),
        ]
        bits.add(
            "Iron",
            move(
                loft(
                    [
                        [Vector((a * radius, b * radius, h)) for a, b in shape]
                        for h in (0.011, 0.014)
                    ]
                ),
                matrix=hand,
            ),
        )
    bits.add(
        "Brass",
        move(
            lathe([(0.0, 0.007), (0.007, 0.007), (0.006, 0.017), (0.0, 0.019)], 10), matrix=middle
        ),
    )


def clock(at):
    """Honour and Glory crowning Time, in its carved frame under an arch as high as the wall."""
    bits = Bits()
    aft = Vector((-1.0, 0.0, 0.0))

    def on(y, z, proud=0.0):
        """Y to a viewer's right."""
        return Vector((-proud, -y, z))

    def carve(made, most, left, foot, proud, squat=1.0, over=False):
        """Its left edge and its foot; turned over, its right edge."""
        way = -1.0 if over else 1.0
        bits.add(
            "Oak",
            carved(
                *made, lambda x, up, h: on(left + way * x, foot + up, proud + h), most, aft, squat
            ),
        )

    def across(section, half):
        bits.add("Oak", loft([[on(y, z, p) for p, z in section] for y in (-half, half)]))

    def frame(y0, y1, z0, z1, section):
        """A moulding of (in from the edge, proud) round a rectangle, mitred."""
        loops = [
            [
                on(y0 + r, z0 + r, p),
                on(y1 - r, z0 + r, p),
                on(y1 - r, z1 - r, p),
                on(y0 + r, z1 - r, p),
            ]
            for r, p in section
        ]
        bits.add("Oak", faced(loft(loops, first=False, last=False), lambda face: aft))

    spring, reach, inner = 2.77, 0.76, 0.56
    turns = [math.pi * i / 36 for i in range(37)]
    band_ = [
        (0.0, 0.0),
        (0.0, 0.058),
        (-0.010, 0.066),
        (-0.024, 0.062),
        (-0.032, 0.050),
        (-0.150, 0.046),
        (-0.158, 0.054),
        (-0.186, 0.056),
        (-0.196, 0.044),
        (-0.200, 0.0),
    ]
    bits.add(
        "Oak",
        faced(
            loft(
                [
                    [
                        on((reach + r) * math.cos(a), spring + (reach + r) * math.sin(a), p)
                        for r, p in band_
                    ]
                    for a in turns
                ],
                closed=False,
            ),
            lambda face: aft,
        ),
    )
    carve(carving.tympanum(1000.0 * inner), 10000, -inner, spring, 0.016)
    for over in (False, True):
        way = -1.0 if over else 1.0
        carve(carving.spandrel(1000.0 * reach), 4000, 0.0, spring, 0.010, over=over)
        carve(carving.capital(236.0, 190.0), 2600, way * 0.542, spring - 0.19, 0.030, over=over)
        carve(
            carving.garland(80.0, 1160.0, 52 if over else 51),
            3600,
            way * 0.478,
            1.376,
            0.010,
            over=over,
        )
        # A pilaster, sunk between its edges, on a foot.
        y0, y1 = sorted((way * 0.565, way * 0.755))
        frame(
            y0,
            y1,
            1.10,
            spring - 0.18,
            [
                (0.0, 0.0),
                (0.0, 0.044),
                (0.006, 0.050),
                (0.030, 0.050),
                (0.036, 0.040),
                (0.095, 0.040),
            ],
        )
        for grown, low, high in ((0.012, 1.04, 1.075), (0.006, 1.075, 1.10)):
            bits.add(
                "Oak",
                slab(-0.050 - grown, 0.0, *sorted((-y0 + grown, -y1 - grown)), low, high, 0.004),
            )
        # The corner's plain edge.
        bits.add(
            "Oak",
            slab(
                -0.030,
                0.0,
                *sorted((-way * reach, -way * 0.80)),
                spring,
                spring + reach + 0.03,
                0.004,
            ),
        )
    bits.add("Oak", slab(-0.030, 0.0, -reach, reach, spring + reach, spring + reach + 0.03, 0.004))
    carve(carving.keystone(190.0, 300.0), 2200, -0.095, spring + 0.53, 0.010)
    # Over the picture: a shelf on eggs and leaves.
    cornice = [
        (0.0, spring - 0.235),
        (0.030, spring - 0.235),
        (0.036, spring - 0.155),
        (0.052, spring - 0.150),
        (0.056, spring - 0.090),
        (0.074, spring - 0.082),
        (0.078, spring - 0.070),
        (0.084, spring - 0.018),
        (0.096, spring - 0.012),
        (0.096, spring + 0.0),
        (0.0, spring + 0.004),
    ]
    across(cornice, 0.535)
    carve(carving.course(1000.0, 58.0, "eggs", 48.0), 3000, -0.5, spring - 0.074, 0.074)
    carve(carving.course(960.0, 76.0, "leaves", 40.0), 3000, -0.48, spring - 0.234, 0.030)
    # The picture in its frame, its clock in the middle of it.
    top, squat = spring - 0.31, carving.SQUAT
    tall = carving.TALL * squat / 1000.0
    moulding = [
        (0.0, 0.0),
        (0.0, 0.056),
        (0.008, 0.064),
        (0.040, 0.064),
        (0.050, 0.054),
        (0.068, 0.050),
        (0.080, 0.036),
        (0.086, 0.012),
    ]
    frame(-0.47, 0.47, top - tall - 0.076, spring - 0.236, moulding)
    picture = carving.honour_and_glory()
    carve(
        (picture, np.ones(picture.h.shape, bool)),
        14000,
        -carving.CLOCK[0] / 1000.0,
        top - tall,
        0.010,
        squat,
    )
    dial(
        bits,
        Matrix.Translation(on(0.0, top - carving.CLOCK[1] * squat / 1000.0, 0.038))
        @ Matrix(((0, 0, -1, 0), (-1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1))),
        0.110,
    )
    # The sill, the oval under it, the rail of the dado.
    foot = top - tall - 0.076
    across(
        [
            (0.0, foot - 0.05),
            (0.030, foot - 0.048),
            (0.046, foot - 0.030),
            (0.074, foot - 0.020),
            (0.078, foot - 0.004),
            (0.070, foot + 0.002),
            (0.0, foot + 0.004),
        ],
        0.56,
    )
    carve(carving.cartouche(1100.0, foot * 1000.0 - 1090.0), 5000, -0.55, 1.04, 0.010)
    across(
        [
            (0.0, 0.985),
            (0.030, 0.988),
            (0.050, 1.008),
            (0.066, 1.016),
            (0.066, 1.036),
            (0.0, 1.042),
        ],
        0.80,
    )
    for y0, y1 in ((-0.76, -0.42), (-0.36, 0.36), (0.42, 0.76)):
        frame(
            y0,
            y1,
            0.32,
            0.94,
            [(0.0, 0.0), (0.004, 0.014), (0.014, 0.016), (0.030, 0.006), (0.034, 0.0)],
        )
    return bits.into("grand_clock", at, {"Oak": 95.0})


class Oval:
    """An oval opening: half its length fore and aft, half its breadth, points about it with their way out."""

    def __init__(self, long, wide, count):
        self.long, self.wide, self.count = long, wide, count
        self.turns = [2.0 * math.pi * k / count for k in range(count)]

    def at(self, turn_, out, up):
        x, y = self.long * math.cos(turn_), self.wide * math.sin(turn_)
        way = Vector((math.cos(turn_) / self.long, math.sin(turn_) / self.wide, 0.0)).normalized()
        return Vector((x, y, 0.0)) + way * out + UP * up

    def ring(self, section):
        bm = bmesh.new()
        rows = [[bm.verts.new(self.at(a, out, up)) for out, up in section] for a in self.turns]
        for row, other in zip(rows, [*rows[1:], rows[0]]):
            for k in range(len(section)):
                n = (k + 1) % len(section)
                bm.faces.new((row[k], row[n], other[n], other[k]))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        return bm

    def cap(self, foot, rise, rows, ends):
        """A dome's shell from its foot up, seen from within or from without."""
        bm = bmesh.new()
        lines = []
        for row in range(rows + 1):
            lift = math.pi / 2 * row / rows
            if row == rows:
                lines.append([bm.verts.new((0.0, 0.0, foot + rise))] * self.count)
                break
            lines.append(
                [
                    bm.verts.new(
                        (
                            self.long * math.cos(lift) * math.cos(a),
                            self.wide * math.cos(lift) * math.sin(a),
                            foot + rise * math.sin(lift),
                        )
                    )
                    for a in self.turns
                ]
            )
        for low, high in zip(lines, lines[1:]):
            for k in range(self.count):
                n = (k + 1) % self.count
                corners = (
                    [low[k], low[n], high[n], high[k]]
                    if high[k] is not high[n]
                    else [low[k], low[n], high[k]]
                )
                bm.faces.new(corners)
        return faced(
            bm, lambda f: ends * (f.calc_center_median() - Vector((0.0, 0.0, foot - rise)))
        )

    def on(self, foot, rise, turn_, lift, off=0.0):
        """A place on the shell, `lift` from its foot to its crown in quarters of a circle."""
        a = lift * math.pi / 2
        long, wide = self.long + off, self.wide + off
        return Vector(
            (
                long * math.cos(a) * math.cos(turn_),
                wide * math.cos(a) * math.sin(turn_),
                foot + (rise + off) * math.sin(a),
            )
        )


def dome(name, at, long, wide, flange, drum, rise, ribs):
    """From within: a deep moulded ring under the ceiling, a drum up through it, leaded glass."""
    bits = Bits()
    oval = Oval(long, wide, 72)
    f = flange
    section = [
        (f, 0.012),
        (f, -0.035),
        (f - 0.035, -0.05),
        (f - 0.05, -0.075),
        (f - 0.12, -0.085),
        (f - 0.13, -0.10),
        (0.20, -0.125),
        (0.185, -0.15),
        (0.13, -0.165),
    ]
    section += [
        (0.12, -0.19),
        (0.05, -0.20),
        (0.0, -0.185),
        (-0.012, -0.16),
        (0.004, -0.13),
        (0.03, -0.11),
        (0.03, -0.035),
        (-0.01, -0.025),
        (-0.018, -0.005),
        (-0.01, 0.015),
        (0.03, 0.025),
        (0.035, drum * 0.45),
        (0.01, drum * 0.55),
        (-0.02, drum * 0.7),
        (-0.05, drum * 0.8),
        (-0.06, drum),
        (0.09, drum),
        (0.09, 0.012),
    ]
    bits.add("White", oval.ring(section))
    around = math.pi * (
        3 * (long + wide + f) - math.sqrt((3 * long + wide + 2 * f) * (long + 3 * wide + 2 * f))
    )
    for out, up, count, size in (
        (0.165, -0.142, round(around / 0.12), (0.05, 0.034, 0.026)),
        (f - 0.085, -0.08, round(around / 0.16), None),
    ):
        for k in range(count):
            a = 2 * math.pi * k / count
            spot, further = oval.at(a, out, up), oval.at(a, out + 0.01, up)
            way = (further - spot).normalized()
            place = Matrix((Vector((-way.y, way.x, 0.0)), way, UP)).transposed().to_4x4()
            place = Matrix.Translation(spot) @ place
            if size:
                bits.add(
                    "White",
                    move(
                        slab(
                            -size[0] / 2, size[0] / 2, -size[1], size[1] / 2, -size[2], 0.004, 0.0
                        ),
                        matrix=place,
                    ),
                )
            else:
                down = place @ Matrix.Rotation(math.pi / 2, 4, "X")
                bits.add("White", husk(down, 0.055, 0.03, 0.022))
    glass = Oval(long - 0.03, wide - 0.03, 48)
    foot = drum - 0.02
    bits.add("Glass", glass.cap(foot, rise, 9, -1.0))
    tracery(bits, glass, foot, rise, ribs, -0.012, 0.011)
    boss = [
        (0.0, -0.10),
        (0.03, -0.095),
        (0.05, -0.07),
        (0.10, -0.05),
        (0.15, -0.02),
        (0.16, 0.01),
        (0.0, 0.01),
    ]
    bits.add("Brass", move(lathe(boss, 20), (0.0, 0.0, foot + rise - 0.02)))
    return bits.into(name, at)


def tracery(bits, oval, foot, rise, ribs, off, thick):
    """The leading: ribs to the crown, hoops round it, an oval and a roundel between each two ribs."""

    def line(points, radius, closed=False):
        bits.add(
            "Iron",
            tube([oval.on(foot, rise, a, lift, off) for a, lift in points], radius, 5, closed),
        )

    for k in range(ribs):
        a = 2 * math.pi * k / ribs
        line([(a, 0.96 * i / 12) for i in range(13)], thick)
        middle, half = a + math.pi / ribs, math.pi / ribs
        turns = [2 * math.pi * i / 16 for i in range(16)]
        line(
            [(middle + 0.62 * half * math.cos(q), 0.47 + 0.15 * math.sin(q)) for q in turns],
            thick * 0.62,
            True,
        )
        line(
            [(middle + 0.30 * half * math.cos(q), 0.155 + 0.05 * math.sin(q)) for q in turns[::2]],
            thick * 0.62,
            True,
        )
        for side in (-1.0, 1.0):
            line(
                [
                    (middle + side * half * u, v)
                    for u, v in ((1.0, 0.155), (0.65, 0.155), (0.30, 0.155))
                ],
                thick * 0.62,
            )
            line(
                [
                    (middle + side * half * u, v)
                    for u, v in ((1.0, 0.47), (0.80, 0.47), (0.62, 0.47))
                ],
                thick * 0.62,
            )
        line([(middle, v) for v in (0.205, 0.26, 0.32)], thick * 0.62)
        line([(middle, v) for v in (0.62, 0.68, 0.74)], thick * 0.62)
    for lift, size in ((0.035, 1.2), (0.26, 0.9), (0.70, 0.9), (0.90, 1.0)):
        line([(2 * math.pi * i / 64, lift) for i in range(64)], thick * size, True)


def dome_roof(name, at, long, wide, foot, rise, ribs, apron, planks=0.0):
    """And from without, its pivot on her roof: a white coaming with an apron round it, over the roof's
    planks if it has any, and the glass over them."""
    bits = Bits()
    oval = Oval(long, wide, 64)
    under = 0.02
    skirting = [
        (0.08, -under),
        (0.08, planks + 0.05),
        (apron, planks + 0.035),
        (apron + 0.02, planks + 0.02),
        (apron + 0.02, -under),
    ]
    bits.add("White", oval.ring(skirting))
    section = [
        (0.10, -under),
        (0.10, foot - 0.10),
        (0.13, foot - 0.08),
        (0.15, foot - 0.04),
        (0.15, foot),
        (0.12, foot + 0.025),
        (0.0, foot + 0.03),
        (-0.04, foot + 0.02),
        (-0.04, foot - 0.02),
        (0.094, foot - 0.03),
        (0.094, -under),
    ]
    bits.add("White", oval.ring(section))
    bits.add("Dark", oval.cap(foot, rise, 8, 1.0))

    def line(points, radius, closed=False):
        bits.add(
            "White",
            tube([oval.on(foot, rise, a, lift, 0.01) for a, lift in points], radius, 5, closed),
        )

    for k in range(ribs):
        line([(2 * math.pi * k / ribs, 0.97 * i / 10) for i in range(11)], 0.02)
    for lift in (0.3, 0.62, 0.9):
        line([(2 * math.pi * i / 48, lift) for i in range(48)], 0.016, True)
    bits.add(
        "White",
        move(
            lathe(
                [
                    (0.0, -0.02),
                    (0.20, -0.02),
                    (0.17, 0.03),
                    (0.06, 0.06),
                    (0.05, 0.12),
                    (0.0, 0.15),
                ],
                16,
            ),
            (0.0, 0.0, foot + rise),
        ),
    )
    return bits.into(name, at)


clear()
stage()
storey("grand_stair_main", (0.0, 0.0, 0.0), TYPES["main"])
storey("grand_stair_top", (0.0, 9.0, 0.0), TYPES["top"])
storey("grand_stair_dining", (0.0, 18.0, 0.0), TYPES["dining"])
storey("grand_stair_narrow", (0.0, 27.0, 0.0), TYPES["narrow"])
storey("grand_stair_aft", (0.0, 36.0, 0.0), TYPES["aft"])
skirt("grand_skirt_narrow", (8.0, 27.0, 0.0), TYPES["narrow"], WAY_DOWN)
skirt("grand_skirt_aft", (8.0, 36.0, 0.0), TYPES["aft"])
BOAT_BOW, AFT_BOW = (2.90625, 1.5), (1.3125, 0.65625)
well("grand_well_main", (8.0, 0.0, 0.0), TYPES["main"])
well("grand_well_boat", (8.0, 9.0, 0.0), TYPES["top"], BOAT_BOW)
well("grand_well_narrow", (8.0, 18.0, 0.0), TYPES["narrow"])
well("grand_well_aft", (16.0, 36.0, 0.0), TYPES["aft"])
well("grand_well_aft_top", (24.0, 36.0, 0.0), TYPES["aft"], AFT_BOW)
bay("grand_bay_side", (15.0, 6.0, 0.0), RUN - FOOT, 2)
bay("grand_bay_short", (15.0, 7.0, 0.0), TYPES["main"]["outer"] + 0.02 - FAN, 1)
bay("grand_bay_boat_side", (15.0, 8.0, 0.0), RUN + BOAT_BOW[1], 3)
bay("grand_bay_aft_side", (15.0, 9.0, 0.0), RUN + AFT_BOW[1], 3)
bow_bay("grand_bay_boat_bow", (20.0, 12.0, 0.0), TYPES["top"]["outer"], *BOAT_BOW)
bow_bay("grand_bay_aft_bow", (24.0, 14.0, 0.0), TYPES["aft"]["outer"], *AFT_BOW)
column((14.0, 0.0, 0.0))
boy((15.0, 0.0, 0.0))
candelabrum((16.0, 0.0, 0.0))
pier_urn((17.0, 0.0, 0.0))
clock((18.0, 0.0, 0.0))
# Half its opening's length and breadth, its ring's breadth, how high its drum is and its glass over that.
BOAT_DOME, AFT_DOME = (2.55, 2.3), (1.95, 1.8)
dome("grand_dome", (32.0, 0.0, 0.0), *BOAT_DOME, 0.5, 0.42, 1.05, 16)
dome_roof("grand_dome_roof", (40.0, 0.0, 0.0), *BOAT_DOME, 0.5, 1.12, 16, 0.52)
dome("grand_dome_aft", (32.0, 9.0, 0.0), *AFT_DOME, 0.46, 0.34, 0.86, 14)
dome_roof("grand_dome_aft_roof", (40.0, 9.0, 0.0), *AFT_DOME, 0.30, 0.62, 14, 0.48, 0.05)
print(triangles())
if bpy.app.background:
    save("staircase")
