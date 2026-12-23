"""What the Titanic's stores, shops, bars and service rooms are worked with, built in Blender: run it
headless and it writes art/models/workrooms/workrooms.blend, which tools/export_assets.py exports as
assets/models/workrooms.glb.

    blender -b --factory-startup -P tools/models/workrooms.py

A floor piece stands on its pivot, centred over it, its back to its wall along +Y and its front
toward -Y, made to the box its blocker is (the client scales it to the box: furniture_fittings):

store_rack     - 1.0 x 0.45 x 1.9: an open rack of deal, four shelves with a fiddle along each
rack_tins      - a store_rack's goods, on its pivot: canisters, stone jars, boxes and packets
rack_loaves    - the same: loaves in rows
rack_bottles   - the same: wine, spirits and mineral waters, standing in rows
rack_lamps     - the same: hurricane lamps, oil cans and globes
rack_paint     - the same: paint pots, some open, brushes and drums
bar_counter    - 1.0 x 0.6 x 1.1: a bay of a bar, to stand side by side: panelled, a polished top, a
                 brass rail to put a foot on, bottles on the shelf behind it
bar_pumps      - a beer engine of three handles, on a bar_counter's pivot
coat_rack      - 1.2 x 0.5 x 1.85: coats on hangers along a rail, hats on the shelf over them
wardrobe       - 1.0 x 0.55 x 2.0: two doors, one with a glass, a drawer under them, a cornice
work_bench     - 1.8 x 0.7 x 0.95: a joiner's bench, its vice, planes, a mallet, a saw, shavings
scullery_sink  - 1.4 x 0.6 x 1.15: two deep sinks of glazed ware on iron legs, a draining board
printing_press - 0.95 x 1.0 x 1.45: a treadle platen press, its flywheel, ink disc and feed boards
type_cabinet   - 0.9 x 0.55 x 1.15: ten cases of type in their cabinet, one open on its sloped top
dynamo_set     - 2.4 x 1.0 x 1.5: an enclosed steam engine driving a dynamo on one bedplate
drying_horse   - 1.5 x 0.5 x 1.7: sheets and towels over the rails of an iron frame
laundry_hamper - 0.8 x 0.55 x 0.65: a wicker hamper, its lid strapped, a rope handle at each end
ash_hoist      - 1.0 x 0.9 x 1.6: a hopper for ashes, its lid on chains, a bucket before it
knife_cleaner  - 0.7 x 0.55 x 1.3: a rotary knife cleaner on its stand, knives in its rim
iron_safe      - 0.75 x 0.7 x 1.25: a purser's safe, its wheel, its two keyholes, lined in gilt
butcher_block  - 0.9 x 0.65 x 0.95: a block of end grain on four legs, cleavers and a steel
photo_bench    - 1.4 x 0.6 x 1.2: a dark room's bench: three trays, bottles, a ruby lamp
crew_bunk      - 1.9 x 0.7 x 1.6: two iron berths, one over the other, a blanket on each
goods_sack     - 0.44 x 0.74 x 0.22: a sack of flour lying on its side, its sewn mouth toward -Y

A wall piece has the wall's face as Y = 0 and stands out of it toward -Y, its pivot at its foot:

coal_heap      - 2.0 wide, 0.7 high, 1.1 out: coal shot against a bulkhead, lumps down its slope
towel_rail     - 0.62 wide, 0.62 high, 0.1 out: two towels over a nickel rail
tool_board     - 1.0 wide, 0.7 high, 0.08 out: saws, a brace, hammers and chisels on a board
"""

import math
import os
import random
import sys

import bmesh
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    arc,
    boards,
    bolt,
    box,
    clear,
    cushion,
    cylinder,
    drop_handle,
    faced,
    fielded,
    handwheel,
    hexagon,
    join,
    lathe,
    loft,
    loop,
    mesh,
    moulded,
    move,
    on_top,
    part,
    prism,
    rivet,
    rounded,
    save,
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

SPACING = 3.0
SHELVES = (0.1, 0.55, 1.0, 1.45)
SHELF_THICK = 0.026
RACK_HALF, RACK_DEEP, RACK_TOP = 0.5, 0.225, 1.9


def canister(r, h):
    """A japanned tin with its rolled seams and its lid: (iron, brass knob)."""
    tin = [
        (0.0, 0.0),
        (r - 0.003, 0.0),
        (r, 0.003),
        (r - 0.002, 0.008),
        (r - 0.002, h - 0.035),
        (r, h - 0.031),
        (r + 0.001, h - 0.015),
        (r - 0.002, h - 0.009),
        (r * 0.55, h - 0.004),
        (0.0, h - 0.003),
    ]
    knob = move(lathe([(0.0, 0.0), (0.0035, 0.0), (0.0075, 0.009), (0.0, 0.015)], 10), (0, 0, h))
    return lathe(tin, 12), knob


def jar(r, h):
    """A stoneware jar, its neck, its paper cover tied down: (white, linen)."""
    body = [
        (0.0, 0.0),
        (r * 0.9, 0.0),
        (r, 0.012),
        (r, h * 0.62),
        (r * 0.93, h * 0.75),
        (r * 0.7, h * 0.86),
        (r * 0.68, h * 0.93),
        (r * 0.6, h * 0.94),
        (0.0, h * 0.94),
    ]
    cover = [(r * 0.8, h * 0.885), (r * 0.76, h * 0.94), (r * 0.7, h * 0.985), (0.0, h)]
    return lathe(body, 12), lathe([(r * 0.7, h * 0.885), *cover], 10)


def bottle(r, h, neck=0.36):
    """A bottle: (its glass, its foil)."""
    shoulder = h * (1 - neck)
    glass = [
        (0.0, 0.0),
        (r, 0.0),
        (r, shoulder),
        (r * 0.84, shoulder + 0.024),
        (r * 0.44, shoulder + 0.06),
        (r * 0.37, h - 0.046),
    ]
    foil = [(r * 0.41, h - 0.048), (r * 0.42, h), (0.0, h)]
    return lathe(glass, 10), lathe(foil, 8)


def label(r, z0, z1, spread=62.0):
    """A paper round the front of something turned."""
    rows = []
    for z in (z0, z1):
        around = [math.radians(-90.0 - spread + spread * k / 4) for k in range(9)]
        rows.append([((r + 0.0006) * math.cos(a), (r + 0.0006) * math.sin(a), z) for a in around])
    return faced(loft(rows, first=False, last=False, closed=False), lambda face: (0.0, -1.0, 0.0))


def wheel(radius, spokes, thick):
    rim, arms, hub = handwheel(radius, spokes, thick)
    return join(rim, *arms, hub)


def tap_bib(at, out=0.075):
    """A brass bib tap on a wall: its rose, its spout, its lever."""
    x, y, z = at
    spout = spline(
        [(0, 0, 0), (0, -out * 0.55, 0.004), (0, -out, -0.008), (0, -out - 0.004, -0.04)], 4
    )
    bits = [
        move(cylinder(0.021, 0.006, 14, "-Y", 0.002), (x, y, z)),
        move(swept(spout, [0.0098] * len(spout), 9), (x, y, z)),
        move(cylinder(0.011, 0.038, 12, "Z", 0.002), (x, y - out * 0.55, z)),
        slab(
            x - 0.034,
            x + 0.034,
            y - out * 0.55 - 0.006,
            y - out * 0.55 + 0.006,
            z + 0.038,
            z + 0.047,
            0.003,
        ),
    ]
    return join(*bits)


def rack_frame():
    """The rack's four posts, its shelves of boards, its back battens and the fiddle along each."""
    half, deep, top = RACK_HALF, RACK_DEEP, RACK_TOP
    deal = []
    for x in (-half + 0.022, half - 0.022):
        for y in (-deep + 0.022, deep - 0.022):
            back = 0.004 if y < 0 else 0.0
            deal.append(
                slab(x - 0.022, x + 0.022, y - 0.022 + back, y + 0.022, 0.0, top - 0.01, 0.003)
            )
        for z in (0.32, 1.22):
            deal.append(slab(x - 0.012, x + 0.012, -deep + 0.044, deep - 0.044, z, z + 0.05, 0.002))
    for z in SHELVES:
        deal.append(
            boards(
                -half + 0.044,
                half - 0.044,
                -deep + 0.006,
                deep - 0.004,
                z,
                z + SHELF_THICK,
                3,
                0.004,
            )
        )
        deal.append(
            slab(
                -half + 0.002, half - 0.002, -deep - 0.0, -deep + 0.014, z - 0.012, z + 0.062, 0.003
            )
        )
    for z in (0.36, 0.8, 1.25, 1.74):
        deal.append(
            slab(-half + 0.044, half - 0.044, deep - 0.014, deep - 0.002, z, z + 0.09, 0.002)
        )
    deal.append(slab(-half - 0.0, half + 0.0, -deep, deep, top - 0.024, top, 0.004))
    return join(*deal)


def store_rack(at):
    owner = part("store_rack", at)
    mesh(owner, "Tread", rack_frame(), 40.0)
    return owner


def shelf_rows():
    """Where goods stand on each shelf: its top, and the room over it."""
    tops = [z + SHELF_THICK for z in SHELVES]
    ceilings = [*SHELVES[1:], RACK_TOP - 0.024]
    return [(low, high - low) for low, high in zip(tops, ceilings)]


def rack_tins(at):
    """Groceries: tins in ranks, stone jars, boxes with their ends branded, packets in paper."""
    owner = part("rack_tins", at)
    chance = random.Random(11)
    iron, brass, white, linen, deal, green, red = [], [], [], [], [], [], []
    for row, (z, room) in enumerate(shelf_rows()):
        x = -0.44
        kinds = (("box", "jar"), ("tin", "packet"), ("jar", "tin"), ("packet", "box"))[row]
        turn_at = -0.02 + 0.12 * (row % 2)
        while x < 0.42:
            kind = kinds[0] if x < turn_at else kinds[1]
            if kind == "tin":
                r, h = chance.choice(((0.052, 0.16), (0.045, 0.13), (0.06, 0.2)))
                for y in (-0.12, 0.02):
                    can, knob = canister(r, h)
                    place = (x + r, y + 0.01 * chance.random(), z)
                    iron.append(move(can, place))
                    brass.append(move(knob, place))
                linen.append(move(label(r, h * 0.25, h * 0.6), (x + r, -0.12, z)))
                x += 2 * r + 0.014
            elif kind == "jar":
                r, h = chance.choice(((0.055, 0.2), (0.048, 0.17), (0.065, 0.24)))
                for y in (-0.115, 0.03):
                    pot, cover = jar(r, h)
                    place = (x + r, y, z)
                    white.append(move(pot, place))
                    linen.append(move(cover, place))
                x += 2 * r + 0.016
            elif kind == "box":
                wide, high = chance.choice(((0.26, 0.2), (0.22, 0.26), (0.3, 0.17)))
                wide = min(wide, 0.45 - x)
                if wide < 0.12:
                    break
                deal.append(slab(x, x + wide, -0.18, 0.16, z, z + high, 0.003))
                for zz in (z + 0.012, z + high - 0.042):
                    deal.append(
                        slab(x - 0.002, x + wide + 0.002, -0.187, -0.178, zz, zz + 0.03, 0.002)
                    )
                red.append(
                    slab(
                        x + wide * 0.25,
                        x + wide * 0.75,
                        -0.1806,
                        -0.1795,
                        z + high * 0.4,
                        z + high * 0.58,
                        0.0,
                    )
                )
                if high < room - 0.22:
                    deal.append(
                        slab(
                            x + 0.02,
                            x + wide - 0.03,
                            -0.16,
                            0.13,
                            z + high + 0.001,
                            z + high + 0.13,
                            0.003,
                        )
                    )
                x += wide + 0.012
            else:
                stack = green if chance.random() < 0.45 else linen
                for level in range(chance.choice((2, 3))):
                    wob = 0.006 * chance.random()
                    stack.append(
                        slab(
                            x + wob,
                            x + 0.1 + wob,
                            -0.17 + wob,
                            -0.02,
                            z + 0.072 * level,
                            z + 0.07 + 0.072 * level,
                            0.006,
                        )
                    )
                    stack.append(
                        slab(
                            x + wob,
                            x + 0.1 + wob,
                            -0.005,
                            0.14,
                            z + 0.072 * level,
                            z + 0.07 + 0.072 * level,
                            0.006,
                        )
                    )
                x += 0.114
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Linen", join(*linen), 40.0)
    mesh(owner, "Tread", join(*deal), 40.0)
    mesh(owner, "Baize", join(*green), 40.0)
    mesh(owner, "Signal", join(*red), 40.0)
    return owner


def loaf(long, wide, high, chance):
    """A tin loaf: its crust risen over its sides and split along its top."""
    rows = []
    for k in range(9):
        t = k / 8
        y = (t - 0.5) * long
        ends = 1.0 - 0.32 * abs(2 * t - 1) ** 5
        ring = []
        for m in range(14):
            a = 2 * math.pi * m / 14
            c, s = math.cos(a), math.sin(a)
            across = wide * 0.5 * (abs(c) ** 0.55) * (1 if c >= 0 else -1)
            up = high * (0.5 + 0.5 * (abs(s) ** 0.62) * (1 if s >= 0 else -1))
            if s > 0.3:
                across *= 1.0 + 0.09 * s
                if abs(c) < 0.12:
                    up -= 0.008
            ring.append(
                (across * ends, y, up * (1.0 - 0.12 * (1 - ends)) + 0.001 * chance.random())
            )
        rows.append(ring)
    return loft(rows)


def rack_loaves(at):
    owner = part("rack_loaves", at)
    chance = random.Random(3)
    crust, linen = [], []
    for row, (z, _) in enumerate(shelf_rows()):
        if row == 0:
            for x in (-0.27, 0.02, 0.29):
                sack = [
                    (0.0, 0.0),
                    (0.1, 0.0),
                    (0.128, 0.03),
                    (0.13, 0.15),
                    (0.115, 0.25),
                    (0.05, 0.31),
                    (0.028, 0.33),
                    (0.05, 0.365),
                    (0.034, 0.372),
                    (0.0, 0.36),
                ]
                linen.append(move(lathe(sack, 16), (x, -0.02, z)))
            continue
        count = 7 - row % 2
        for level in range(2 if row != 3 else 1):
            for k in range(count - level):
                x = -0.405 + 0.81 * (k + 0.5 * level) / (count - 1)
                made = loaf(0.27, 0.108, 0.115, chance)
                crust.append(move(made, (x, -0.03 + 0.012 * chance.random(), z + 0.108 * level)))
    mesh(owner, "Hemp", join(*crust), 60.0)
    mesh(owner, "Linen", join(*linen), 60.0)
    return owner


def rack_bottles(at):
    """Bottles in ranks: dark wine, green mineral water, stone ginger beer; a rank lying in bins."""
    owner = part("rack_bottles", at)
    chance = random.Random(8)
    dark, green, stone, foil, paper = [], [], [], [], []
    for row, (z, _) in enumerate(shelf_rows()):
        if row == 0:
            for level in range(2):
                for k in range(9 - level % 2):
                    glass, cap = bottle(0.04, 0.3)
                    lie = Matrix.Rotation(math.radians(90.0), 4, "X")
                    place = (-0.4 + 0.1 * k + 0.05 * (level % 2), 0.13, z + 0.041 + 0.0705 * level)
                    dark.append(move(move(glass, matrix=lie), place))
                    foil.append(move(move(cap, matrix=lie), place))
            continue
        x = -0.425
        while x < 0.43:
            tall = (0.31, 0.26, 0.33)[row - 1] - (0.02 if chance.random() < 0.3 else 0.0)
            r = (0.038, 0.034, 0.041)[row - 1]
            for depth, y in enumerate((-0.14, -0.04)):
                glass, cap = bottle(r, tall, 0.4 if row != 2 else 0.3)
                kind = dark if row == 1 else green if row == 2 else (stone if x > 0.12 else dark)
                place = (x, y + 0.004 * chance.random(), z)
                kind.append(move(glass, place))
                foil.append(move(cap, place))
                if depth == 0:
                    paper.append(move(label(r, tall * 0.2, tall * 0.42), place))
            x += 2 * r + 0.012
    mesh(owner, "Dark", join(*dark), 40.0)
    mesh(owner, "Celadon", join(*green), 40.0)
    mesh(owner, "White", join(*stone), 40.0)
    mesh(owner, "Brass", join(*foil), 40.0)
    mesh(owner, "Linen", join(*paper), 40.0)
    return owner


def lantern(h=0.3):
    """A hurricane lamp: (its brass tank, chimney and guard, its globe)."""
    r = 0.06
    tank = [
        (0.0, 0.0),
        (r, 0.0),
        (r + 0.003, 0.012),
        (r, 0.05),
        (0.03, 0.062),
        (0.026, 0.08),
        (0.0, 0.08),
    ]
    cap = [
        (0.0, 0.196),
        (0.036, 0.196),
        (0.04, 0.206),
        (0.026, 0.226),
        (0.028, 0.24),
        (0.018, 0.256),
        (0.0, 0.26),
    ]
    globe = [(0.026, 0.08), (0.044, 0.106), (0.049, 0.14), (0.042, 0.175), (0.03, 0.197)]
    brass = [lathe(tank, 12), lathe(cap, 10)]
    for side in (-1, 1):
        bar = spline(
            [
                (side * 0.05, 0, 0.05),
                (side * 0.069, 0, 0.09),
                (side * 0.069, 0, 0.18),
                (side * 0.03, 0, 0.215),
            ],
            3,
        )
        brass.append(swept(bar, [0.0045] * len(bar), 5))
    brass.append(tube(arc((0.0, 0.0, 0.215), 0.07, 10.0, 170.0, 8), 0.0028, 4))
    return join(*brass), lathe(globe, 12)


def rack_lamps(at):
    owner = part("rack_lamps", at)
    brass, clear_, iron, signal = [], [], [], []
    for row, (z, _) in enumerate(shelf_rows()):
        if row == 0:
            for x in (-0.33, -0.08, 0.2):
                can = [
                    (0.0, 0.0),
                    (0.1, 0.0),
                    (0.103, 0.01),
                    (0.1, 0.24),
                    (0.034, 0.3),
                    (0.026, 0.34),
                    (0.0, 0.34),
                ]
                iron.append(move(lathe(can, 20), (x, -0.02, z)))
                iron.append(
                    move(
                        tube(arc((0.0, 0.0, 0.25), 0.08, 20.0, 160.0, 10), 0.005, 6), (x, -0.02, z)
                    )
                )
                iron.append(
                    tube(
                        spline(
                            [
                                (x + 0.09, -0.02, z + 0.18),
                                (x + 0.15, -0.02, z + 0.25),
                                (x + 0.17, -0.02, z + 0.3),
                            ],
                            3,
                        ),
                        0.008,
                        7,
                    )
                )
            continue
        for k in range(5):
            x = -0.37 + 0.185 * k
            y = -0.09 + 0.12 * (k % 2)
            metal, globe = lantern()
            (signal if (row == 3 and k < 2) else brass).append(move(metal, (x, y, z)))
            clear_.append(move(globe, (x, y, z)))
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Clear", join(*clear_), 60.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Signal", join(*signal), 40.0)
    return owner


def rack_paint(at):
    """Pots and drums of paint, one shelf of them open, each to its colour, brushes across them."""
    owner = part("rack_paint", at)
    chance = random.Random(21)
    iron, deal, plate = [], [], []
    paints = {"White": [], "Signal": [], "Lane": [], "Baize": [], "Canvas": []}
    names = tuple(paints)
    for row, (z, _) in enumerate(shelf_rows()):
        x = -0.36 if row == 0 else -0.4
        r, h = ((0.115, 0.32), (0.07, 0.15), (0.062, 0.13), (0.075, 0.17))[row]
        while x < 0.42 - (0.05 if row == 0 else 0.0):
            for y in (0.0,) if row == 0 else (-0.11, 0.05):
                body = [
                    (0.0, 0.0),
                    (r - 0.002, 0.0),
                    (r, 0.004),
                    (r - 0.002, 0.01),
                    (r - 0.002, h - 0.012),
                    (r + 0.002, h - 0.008),
                    (r + 0.002, h),
                    (r - 0.006, h),
                    (r - 0.006, h - 0.02),
                    (0.0, h - 0.02),
                ]
                (iron if (row + int(y > 0)) % 2 else plate).append(move(lathe(body, 14), (x, y, z)))
                colour = paints[chance.choice(names)]
                if row == 2 and y < 0:
                    colour.append(move(cylinder(r - 0.006, 0.003, 18, "Z"), (x, y, z + h - 0.019)))
                    for _ in range(3):
                        a = math.radians(chance.uniform(-150, -30))
                        long = chance.uniform(0.02, 0.07)
                        colour.append(
                            move(
                                box((0.008, 0.002, long), (0, 0, -long / 2), 0.0009),
                                matrix=Matrix.Translation(
                                    (x + r * math.cos(a), y + r * math.sin(a), z + h)
                                )
                                @ Matrix.Rotation(a + math.pi / 2, 4, "Z"),
                            )
                        )
                else:
                    band = lathe(
                        [
                            (r - 0.001, h * 0.3),
                            (r + 0.0006, h * 0.31),
                            (r + 0.0006, h * 0.66),
                            (r - 0.001, h * 0.67),
                        ],
                        14,
                    )
                    colour.append(move(band, (x, y, z)))
                iron.append(
                    move(tube(arc((0.0, 0.0, h - 0.02), r, 8.0, 172.0, 8), 0.0022, 4), (x, y, z))
                )
            x += 2 * r + 0.02
        if row == 2:
            for x in (-0.28, 0.1):
                deal.append(tube([(x, -0.17, z + 0.137), (x + 0.03, 0.02, z + 0.142)], 0.008, 7))
                plate.append(slab(x - 0.016, x + 0.012, -0.2, -0.165, z + 0.128, z + 0.144, 0.002))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Plate", join(*plate), 40.0)
    mesh(owner, "Tread", join(*deal), 40.0)
    for name, bits in paints.items():
        if bits:
            mesh(owner, name, join(*bits), 40.0)
    return owner


def bar_counter(at):
    """A bay: its top bullnosed over a frieze, two fielded panels between pilasters, the brass rail."""
    owner = part("bar_counter", at)
    wood, brass, dark, foil = [], [], [], []
    front = -0.2
    wood.append(slab(-0.5, 0.5, front, front + 0.022, 0.09, 1.03, 0.0))
    plinth = [
        (front - 0.03, 0.0),
        (front - 0.03, 0.075),
        (front - 0.014, 0.1),
        (front, 0.105),
        (front + 0.02, 0.105),
        (front + 0.02, 0.0),
    ]
    wood.append(side_prism(plinth, 1.0, 0.0, 0.0))
    frieze = [
        (front, 0.93),
        (front - 0.012, 0.94),
        (front - 0.012, 0.985),
        (front - 0.03, 1.0),
        (front - 0.045, 1.03),
        (front + 0.02, 1.03),
        (front + 0.02, 0.93),
    ]
    wood.append(side_prism(frieze, 1.0, 0.0, 0.0))
    for x in (-0.25, 0.25):
        wood.append(
            moulded(
                x - 0.185,
                x + 0.185,
                0.16,
                0.88,
                ((0.0, 0.0), (0.0, 0.012), (0.01, 0.016), (0.02, 0.01), (0.028, 0.0)),
                front,
            )
        )
        wood.append(fielded(x - 0.15, x + 0.15, 0.195, 0.845, front, -1, 1.4, 0.06))
    for x in (-0.485, 0.0, 0.485):
        half = 0.03 if x == 0.0 else 0.015
        wood.append(slab(x - half, x + half, front - 0.014, front + 0.002, 0.105, 0.93, 0.004))
    top = [
        (-0.3, 1.075),
        (-0.297, 1.088),
        (-0.286, 1.098),
        (-0.272, 1.1),
        (0.288, 1.1),
        (0.298, 1.095),
        (0.3, 1.085),
        (0.3, 1.04),
        (0.29, 1.032),
        (-0.27, 1.032),
        (-0.286, 1.038),
        (-0.297, 1.052),
    ]
    wood.append(side_prism(top, 1.0, 0.0, 0.0))
    for z in (0.35, 0.72):
        wood.append(slab(-0.5, 0.5, front + 0.022, 0.24, z, z + 0.022, 0.002))
    wood.append(slab(-0.5, 0.5, front + 0.022, 0.24, 0.05, 0.075, 0.002))
    wood.append(slab(-0.012, 0.012, front + 0.022, 0.24, 0.075, 1.032, 0.002))
    rail = front - 0.085
    brass.append(tube([(-0.5, rail, 0.17), (0.5, rail, 0.17)], 0.019, 14, caps=False))
    for x in (-0.25, 0.25):
        foot = spline([(x, front - 0.0, 0.12), (x, front - 0.05, 0.12), (x, rail, 0.15)], 4)
        brass.append(swept(foot, [0.011] * len(foot), 9))
        brass.append(move(cylinder(0.027, 0.008, 16, "-Y", 0.002), (x, front, 0.12)))
        brass.append(move(cylinder(0.025, 0.05, 16, "X", 0.004), (x - 0.025, rail, 0.17)))
    chance = random.Random(4)
    for z, tall in ((0.075, 0.25), (0.372, 0.29)):
        for k in range(9):
            for y in (0.17, 0.08):
                if abs(-0.43 + 0.1075 * k) < 0.03:
                    continue
                glass, cap = bottle(0.036, tall - 0.012 * chance.random())
                place = (-0.43 + 0.1075 * k, y, z)
                dark.append(move(glass, place))
                foil.append(move(cap, place))
    glasses = []
    for k in range(10):
        for y in (0.17, 0.08):
            x = -0.45 + 0.1 * k
            if abs(x) < 0.045:
                continue
            tumbler = [
                (0.0, 0.0),
                (0.024, 0.0),
                (0.031, 0.1),
                (0.028, 0.1),
                (0.022, 0.008),
                (0.0, 0.008),
            ]
            glasses.append(move(lathe(tumbler, 9), (x, y, 0.742)))
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass, *foil), 40.0)
    mesh(owner, "Dark", join(*dark), 40.0)
    mesh(owner, "Clear", join(*glasses), 40.0)
    return owner


def bar_pumps(at):
    """A beer engine clamped on a bar: a mahogany case, three handles of china and brass."""
    owner = part("bar_pumps", at)
    wood, brass, china = [], [], []
    wood.append(slab(-0.24, 0.24, -0.09, 0.09, 1.1, 1.118, 0.004))
    wood.append(slab(-0.215, 0.215, -0.07, 0.07, 1.118, 1.27, 0.006))
    wood.append(
        on_top(
            -0.235,
            0.235,
            -0.09,
            0.09,
            ((0.02, 0.0), (0.006, 0.006), (0.0, 0.016), (0.004, 0.026), (0.03, 0.034)),
            1.262,
            filled=True,
        )
    )
    wood.append(fielded(-0.19, 0.19, 1.135, 1.25, -0.07, -1, 0.9, 0.03))
    for x in (-0.14, 0.0, 0.14):
        brass.append(slab(x - 0.012, x + 0.012, -0.055, 0.045, 1.294, 1.301, 0.002))
        brass.append(
            swept([(x, 0.0, 1.29), (x, -0.004, 1.37), (x, -0.012, 1.41)], [0.0075, 0.007, 0.009], 9)
        )
        china.append(
            move(
                turned(
                    [
                        (0.009, 0.0),
                        (0.014, 0.012),
                        (0.012, 0.04),
                        (0.017, 0.085),
                        (0.02, 0.12),
                        (0.014, 0.142),
                        (0.004, 0.15),
                    ],
                    14,
                ),
                (x, -0.012, 1.405),
            )
        )
        brass.append(tap_bib((x, -0.07, 1.19), 0.07))
    brass.append(slab(-0.2, 0.2, -0.2, -0.1, 1.1, 1.107, 0.002))
    # Drawn from behind the bar: its taps and its tray are the barman's.
    about = Matrix.Rotation(math.pi, 4, "Z")
    mesh(owner, "Wood", move(join(*wood), matrix=about), 40.0)
    mesh(owner, "Brass", move(join(*brass), matrix=about), 40.0)
    mesh(owner, "White", move(join(*china), matrix=about), 40.0)
    return owner


def hung_coat(x, long, seed, wide=0.42):
    """An overcoat on its hanger seen edge on: its shoulders across Y, its skirt in folds."""
    chance = random.Random(seed)
    phase, rows = chance.uniform(0, 6), []
    top = 1.52
    for k in range(12):
        t = k / 11
        z = top - long * t
        deep = wide * (0.16 + 0.84 * min(1.0, t * 9.0) ** 0.6) * (1.0 + 0.14 * t) * 0.5
        thick = 0.03 + 0.032 * min(1.0, t * 5.0) + 0.012 * t
        ring = []
        for m in range(22):
            a = 2 * math.pi * m / 22
            fold = 1.0 + (0.26 * t) * math.sin(5 * a + phase + 1.3 * t)
            ring.append(
                (
                    x + thick * fold * math.sin(a) + 0.008 * math.sin(3 * t + phase),
                    deep * math.cos(a),
                    z,
                )
            )
        rows.append(ring)
    body = loft(rows)
    sleeve = []
    for side in (-1, 1):
        line = spline(
            [
                (x, side * wide * 0.42, 1.46),
                (x + 0.012, side * wide * 0.52, 1.3),
                (x + 0.02, side * wide * 0.5, 1.05),
                (x + 0.016, side * wide * 0.44, 0.9),
            ],
            4,
        )
        sleeve.append(
            swept(line, [0.052 - 0.012 * i / (len(line) - 1) for i in range(len(line))], 10, 0.8)
        )
    collar = tube(arc((x, 0.0, 1.5), 0.07, 0.0, 180.0, 8, "YZ"), 0.017, 7)
    return join(body, *sleeve, collar)


def coat_rack(at):
    """Two turned ends, a rail between them, six coats on it, hats along the shelf above."""
    owner = part("coat_rack", at)
    wood, brass = [], []
    for side in (-1, 1):
        x = side * 0.575
        wood.append(slab(x - 0.025, x + 0.025, -0.25, 0.25, 0.0, 0.07, 0.01))
        for y in (-0.19, 0.19):
            wood.append(slab(x - 0.02, x + 0.02, y - 0.02, y + 0.02, 0.07, 1.68, 0.005))
        wood.append(slab(x - 0.012, x + 0.012, -0.17, 0.17, 0.25, 0.31, 0.004))
    wood.append(boards(-0.6, 0.6, -0.24, 0.24, 1.68, 1.7, 4, 0.02))
    wood.append(slab(-0.6, 0.6, -0.25, -0.236, 1.672, 1.73, 0.004))
    brass.append(tube([(-0.56, 0.0, 1.6), (0.56, 0.0, 1.6)], 0.012, 12))
    cloths = {"Serge": [], "Leather": [], "Canvas": []}
    kinds = ("Serge", "Canvas", "Serge", "Leather", "Serge", "Canvas", "Serge")
    for k, cloth in enumerate(kinds):
        x = -0.46 + 0.153 * k
        cloths[cloth].append(hung_coat(x, 1.0 + 0.09 * ((k * 5) % 3), 40 + k))
        hook = spline(
            [
                (x, 0.0, 1.52),
                (x, 0.0, 1.575),
                (x, 0.012, 1.612),
                (x, -0.004, 1.618),
                (x, -0.014, 1.604),
            ],
            3,
        )
        brass.append(swept(hook, [0.0028] * len(hook), 6))
    for cloth, bits in cloths.items():
        mesh(owner, cloth, join(*bits), 60.0)
    bowler = [
        (0.0, 0.004),
        (0.13, 0.004),
        (0.142, 0.018),
        (0.136, 0.02),
        (0.098, 0.008),
        (0.094, 0.07),
        (0.07, 0.11),
        (0.03, 0.125),
        (0.0, 0.127),
    ]
    topper = [
        (0.0, 0.004),
        (0.13, 0.004),
        (0.146, 0.022),
        (0.138, 0.02),
        (0.092, 0.008),
        (0.086, 0.09),
        (0.094, 0.15),
        (0.088, 0.153),
        (0.0, 0.151),
    ]
    boater = [
        (0.0, 0.002),
        (0.148, 0.002),
        (0.148, 0.008),
        (0.09, 0.01),
        (0.088, 0.07),
        (0.084, 0.074),
        (0.0, 0.074),
    ]
    band = [(0.0895, 0.012), (0.0915, 0.013), (0.0905, 0.038), (0.089, 0.04)]
    oval = Matrix.Diagonal((0.86, 1.0, 1.0, 1.0))
    mesh(
        owner,
        "Dark",
        join(
            *(
                move(move(lathe(line, 24), matrix=oval), (x, 0.01, 1.7))
                for line, x in ((topper, -0.42), (bowler, -0.1))
            )
        ),
        40.0,
    )
    mesh(owner, "Hemp", move(move(lathe(boater, 24), matrix=oval), (0.24, -0.02, 1.7)), 40.0)
    mesh(owner, "Upholstery", move(move(lathe(band, 24), matrix=oval), (0.24, -0.02, 1.7)), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def wardrobe(at):
    owner = part("wardrobe", at)
    wood, brass, glass = [], [], []
    half, deep = 0.5, 0.275
    wood.append(slab(-half + 0.02, half - 0.02, -deep + 0.03, deep, 0.08, 1.9, 0.004))
    wood.append(slab(-half + 0.005, half - 0.005, -deep + 0.012, deep, 0.0, 0.085, 0.004))
    base = ((0.0, 0.0), (0.0, 0.01), (0.008, 0.022), (0.016, 0.028))
    wood.append(on_top(-half + 0.005, half - 0.005, -deep + 0.012, deep, base, 0.085))
    crown = (
        (0.03, 0.0),
        (0.028, 0.02),
        (0.014, 0.034),
        (0.01, 0.055),
        (0.0, 0.07),
        (0.0, 0.1),
        (0.02, 0.1),
    )
    wood.append(on_top(-half, half, -deep, deep, crown, 1.9, filled=True))
    front = -deep + 0.03
    wood.append(
        moulded(
            -half + 0.05,
            half - 0.05,
            0.13,
            0.36,
            ((0.0, 0.0), (0.0, 0.016), (0.006, 0.02), (0.012, 0.018)),
            front,
            filled=True,
        )
    )
    for x in (-0.22, 0.22):
        brass.append(drop_handle(x, front - 0.018, 0.255, 0.09))
    for side in (-1, 1):
        x0, x1 = sorted((side * 0.008, side * (half - 0.05)))
        wood.append(
            moulded(
                x0,
                x1,
                0.4,
                1.86,
                (
                    (0.0, 0.0),
                    (0.0, 0.018),
                    (0.004, 0.021),
                    (0.055, 0.021),
                    (0.06, 0.016),
                    (0.066, 0.01),
                ),
                front,
                filled=side > 0,
            )
        )
        if side > 0:
            wood.append(fielded(x0 + 0.07, x1 - 0.07, 0.48, 0.98, front - 0.01, -1, 1.2))
            wood.append(fielded(x0 + 0.07, x1 - 0.07, 1.03, 1.78, front - 0.01, -1, 1.2))
        else:
            wood.append(slab(x0 + 0.06, x1 - 0.06, front - 0.004, front + 0.004, 0.46, 1.8, 0.0))
            glass.append(
                moulded(
                    x0 + 0.066,
                    x1 - 0.066,
                    0.466,
                    1.794,
                    ((0.0, 0.006), (0.014, 0.0095), (0.0141, 0.0095)),
                    front,
                    filled=True,
                )
            )
        brass.append(
            move(
                turned(
                    [(0.012, 0.0), (0.008, 0.01), (0.017, 0.022), (0.012, 0.034), (0.0, 0.036)],
                    14,
                    axis="-Y",
                ),
                (side * 0.032, front - 0.021, 1.08),
            )
        )
        brass.append(
            move(
                prism(rounded(-0.007, -0.016, 0.007, 0.016, 0.006), 0.003, "-Y"),
                (side * 0.032, front - 0.022, 1.0),
            )
        )
        for z in (0.55, 1.15, 1.7):
            brass.append(
                move(
                    cylinder(0.006, 0.05, 8, "Z", 0.001), (side * (half - 0.049), front - 0.016, z)
                )
            )
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Mirror", join(*glass), 40.0)
    return owner


def shaving(at, r, turns, seed):
    """A curl of deal off a plane."""
    x, y, z = at
    chance = random.Random(seed)
    lean, rows = chance.uniform(0, math.pi), []
    steps = int(10 * turns)
    for k in range(steps + 1):
        a = 2 * math.pi * k / 10
        rr = r * (1 - 0.35 * k / steps)
        rows.append(
            [
                (rr * math.cos(a), w * 0.03 + 0.004 * k / 10, r + rr * math.sin(a))
                for w in (-0.5, 0.5)
            ]
        )
    made = loft(rows, first=False, last=False, closed=False)
    made = faced(made, lambda face: face.calc_center_median() - Vector((0, 0, r)))
    return move(move(made, matrix=Matrix.Rotation(lean, 4, "Z")), (x, y, z))


def plane_tool(long):
    """A wooden plane: (its stock, its iron)."""
    half = long / 2
    outline = [
        (-half, 0.0),
        (half, 0.0),
        (half, 0.06),
        (half * 0.5, 0.066),
        (-half * 0.2, 0.066),
        (-half * 0.9, 0.06),
    ]
    stock = prism([(a, b) for a, b in outline], 0.058, "-Y", 0.004, 1)
    tote = swept(
        spline(
            [
                (-half * 0.62, 0, 0.058),
                (-half * 0.66, 0, 0.09),
                (-half * 0.5, 0, 0.12),
                (-half * 0.36, 0, 0.115),
            ],
            3,
        ),
        [0.012] * 10,
        8,
    )
    iron = move(
        box((0.004, 0.044, 0.11), (0, 0, 0.04), 0.001),
        matrix=Matrix.Translation((half * 0.12, 0, 0.045))
        @ Matrix.Rotation(math.radians(-40), 4, "Y"),
    )
    wedge = move(
        box((0.014, 0.04, 0.07), (0, 0, 0.04), 0.003),
        matrix=Matrix.Translation((half * 0.2, 0, 0.045))
        @ Matrix.Rotation(math.radians(-40), 4, "Y"),
    )
    return join(stock, tote, wedge), iron


def work_bench(at):
    """A joiner's bench: a thick top, a tool well, two vices, timber on its shelf, tools lying on it."""
    owner = part("work_bench", at)
    deal, iron, bright, wood = [], [], [], []
    top = 0.84
    deal.append(boards(-0.9, 0.9, -0.35, 0.16, top - 0.075, top, 3, 0.003, ease=0.004))
    deal.append(slab(-0.9, 0.9, 0.16, 0.35, top - 0.075, top - 0.055, 0.002))
    deal.append(slab(-0.9, 0.9, 0.328, 0.35, top - 0.055, top + 0.012, 0.004))
    deal.append(slab(-0.9, 0.9, -0.33, -0.305, top - 0.25, top - 0.075, 0.003))
    for x in (-0.72, 0.72):
        for y in (-0.27, 0.27):
            deal.append(slab(x - 0.045, x + 0.045, y - 0.045, y + 0.045, 0.0, top - 0.075, 0.005))
        deal.append(slab(x - 0.03, x + 0.03, -0.23, 0.23, 0.16, 0.24, 0.004))
        for y in (-0.316, 0.316):
            iron.append(bolt((x, y if y < 0 else 0.3, 0.68), 0.022, "-Y", 0.01))
    deal.append(boards(-0.7, 0.7, -0.22, 0.24, 0.24, 0.262, 3, 0.006))
    chance = random.Random(2)
    for k in range(6):
        y = -0.15 + 0.062 * k
        deal.append(
            slab(
                -0.62 + 0.1 * chance.random(),
                0.6 - 0.2 * chance.random(),
                y,
                y + 0.045,
                0.263 + 0.0 * k,
                0.29 + 0.02 * (k % 3),
                0.003,
            )
        )
    # The front vice: a wooden jaw on an iron screw, its bar through its head.
    deal.append(slab(-0.78, -0.5, -0.41, -0.352, top - 0.29, top - 0.002, 0.008))
    iron.append(tube([(-0.64, -0.3, top - 0.15), (-0.64, -0.47, top - 0.15)], 0.016, 12))
    iron.append(
        move(
            turned([(0.016, 0.0), (0.026, 0.01), (0.028, 0.03), (0.018, 0.045)], 14, axis="-Y"),
            (-0.64, -0.43, top - 0.15),
        )
    )
    iron.append(tube([(-0.76, -0.452, top - 0.19), (-0.52, -0.452, top - 0.11)], 0.007, 8))
    # An iron bench vice at the other end.
    base = Matrix.Translation((0.62, -0.2, top))
    vice = [
        cylinder(0.07, 0.018, 24, "Z", 0.003),
        slab(-0.045, 0.045, -0.03, 0.09, 0.018, 0.075, 0.008),
        slab(-0.065, 0.065, -0.026, -0.002, 0.06, 0.13, 0.004),
        slab(-0.065, 0.065, -0.076, -0.052, 0.06, 0.13, 0.004),
        slab(-0.03, 0.03, -0.12, -0.05, 0.02, 0.07, 0.006),
        tube([(0, -0.11, 0.045), (0, -0.19, 0.045)], 0.011, 10),
        tube([(-0.08, -0.18, 0.045), (0.08, -0.18, 0.045)], 0.005, 8),
    ]
    iron.append(move(join(*vice), matrix=base))
    bright.append(
        move(
            join(
                slab(-0.062, 0.062, -0.006, -0.0005, 0.085, 0.132, 0.001),
                slab(-0.062, 0.062, -0.0525, -0.047, 0.085, 0.132, 0.001),
            ),
            matrix=base,
        )
    )
    stock, cutter = plane_tool(0.38)
    lie = Matrix.Translation((-0.2, -0.05, top)) @ Matrix.Rotation(math.radians(14), 4, "Z")
    wood.append(move(stock, matrix=lie))
    bright.append(move(cutter, matrix=lie))
    stock, cutter = plane_tool(0.22)
    lie = Matrix.Translation((0.2, 0.05, top)) @ Matrix.Rotation(math.radians(-30), 4, "Z")
    wood.append(move(stock, matrix=lie))
    bright.append(move(cutter, matrix=lie))
    # A mallet, a try square, a tenon saw and chisels in the well.
    wood.append(move(box((0.13, 0.075, 0.085), (0, 0, 0.0425), 0.006), (0.36, -0.22, top)))
    wood.append(tube([(0.36, -0.22, top + 0.042), (0.12, -0.27, top + 0.03)], 0.012, 9))
    bright.append(slab(-0.1, 0.16, -0.205, -0.17, top, top + 0.002, 0.0))
    wood.append(slab(-0.12, -0.1, -0.29, -0.165, top, top + 0.018, 0.002))
    well = top - 0.055
    for k in range(5):
        x = -0.62 + 0.13 * k
        wood.append(
            move(
                turned(
                    [(0.009, 0.0), (0.013, 0.02), (0.011, 0.06), (0.015, 0.1), (0.01, 0.115)],
                    10,
                    axis="X",
                ),
                (x, 0.22 + 0.02 * (k % 2), well + 0.015),
            )
        )
        bright.append(
            slab(
                x - 0.13,
                x,
                0.214 + 0.02 * (k % 2),
                0.226 + 0.02 * (k % 2),
                well + 0.012,
                well + 0.016,
                0.0005,
            )
        )
    bright.append(slab(0.2, 0.52, 0.2, 0.202, well + 0.003, well + 0.1, 0.0))
    wood.append(prism(rounded(0.52, well, 0.62, well + 0.12, 0.02), 0.022, "-Y", 0.004, 1))
    wood[-1] = move(wood[-1], (0.0, 0.212, 0.0))
    curls = [
        shaving((x, y, z), r, 1.6, s)
        for s, (x, y, z, r) in enumerate(
            (
                (-0.42, -0.12, top, 0.018),
                (-0.36, 0.05, top, 0.014),
                (0.02, 0.1, top, 0.016),
                (-0.3, -0.42, 0.0, 0.02),
                (0.05, -0.36, 0.0, 0.018),
                (0.3, -0.4, 0.0, 0.016),
                (-0.1, -0.3, 0.0, 0.017),
            )
        )
    ]
    deal += curls
    mesh(owner, "Tread", join(*deal), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    return owner


def trough(x0, x1, y0, y1, z0, z1, wall=0.028):
    """A deep glazed sink: its rolled rim, its inside to a drain."""

    def ring(inward, z, radius):
        return [
            (a, b, z)
            for a, b in loop(x0 + inward, x1 - inward, y0 + inward, y1 - inward, radius, 4)
        ]

    rows = [
        ring(0.012, z0, 0.03),
        ring(0.0, z0 + 0.014, 0.04),
        ring(0.0, z1 - 0.03, 0.04),
        ring(-0.006, z1 - 0.012, 0.045),
        ring(0.0, z1, 0.04),
        ring(wall - 0.008, z1, 0.034),
        ring(wall, z1 - 0.008, 0.03),
        ring(wall + 0.004, z0 + 0.06, 0.03),
        ring(wall + 0.03, z0 + 0.036, 0.03),
        ring((min(x1 - x0, y1 - y0)) * 0.45, z0 + 0.03, 0.01),
    ]
    return loft(rows)


def scullery_sink(at):
    owner = part("scullery_sink", at)
    white, iron, deal, brass, bright = [], [], [], [], []
    white.append(trough(-0.69, -0.24, -0.28, 0.24, 0.56, 0.9))
    white.append(trough(-0.22, 0.23, -0.28, 0.24, 0.56, 0.9))
    white.append(slab(-0.7, 0.7, 0.27, 0.3, 0.86, 1.15, 0.004))
    board = [(-0.29, 0.878), (-0.29, 0.9), (0.26, 0.914), (0.26, 0.892)]
    deal.append(side_prism(board, 0.45, 0.47, 0.002))
    for k in range(7):
        deal.append(slab(0.27 + 0.062 * k, 0.282 + 0.062 * k, -0.27, 0.22, 0.9, 0.918, 0.004))
    for x in (-0.66, -0.23, 0.2, 0.66):
        for y in (-0.24, 0.2):
            iron.append(
                slab(
                    x - 0.018,
                    x + 0.018,
                    y - 0.018,
                    y + 0.018,
                    0.0,
                    0.56 if x < 0.3 else 0.88,
                    0.003,
                )
            )
        iron.append(slab(x - 0.012, x + 0.012, -0.22, 0.18, 0.2, 0.225, 0.002))
    for y in (-0.24, 0.2):
        iron.append(slab(-0.64, 0.64, y - 0.012, y + 0.012, 0.53, 0.558, 0.002))
    deal.append(boards(-0.64, 0.64, -0.2, 0.17, 0.225, 0.243, 3, 0.008))
    for x in (-0.55, -0.38, -0.08, 0.09):
        brass.append(tap_bib((x, 0.27, 1.03), 0.1))
    for y, z in ((0.262, 1.075), (0.262, 1.1)):
        brass.append(tube([(-0.62, y, z), (0.16, y, z)], 0.007, 8))
    for x in (-0.465, 0.005):
        iron.append(
            tube(
                spline(
                    [
                        (x, 0.0, 0.565),
                        (x, 0.0, 0.44),
                        (x, 0.06, 0.38),
                        (x, 0.12, 0.43),
                        (x, 0.2, 0.44),
                        (x, 0.28, 0.44),
                    ],
                    4,
                ),
                0.022,
                10,
            )
        )
    # Dishes on the board, a bucket under it.
    for k in range(5):
        dish = lathe(
            [(0.0, 0.0), (0.05, 0.0), (0.1, 0.012), (0.102, 0.016), (0.05, 0.006), (0.0, 0.006)], 22
        )
        white.append(
            move(
                move(dish, matrix=Matrix.Rotation(math.radians(80), 4, "Y")),
                (0.4 + 0.034 * k, 0.04, 1.02),
            )
        )
    pail = [
        (0.0, 0.0),
        (0.09, 0.0),
        (0.094, 0.006),
        (0.12, 0.24),
        (0.124, 0.25),
        (0.116, 0.25),
        (0.088, 0.01),
        (0.0, 0.01),
    ]
    bright.append(move(lathe(pail, 22), (0.45, 0.0, 0.243)))
    bright.append(
        move(tube(arc((0.0, 0.0, 0.24), 0.118, 14.0, 166.0, 12), 0.004, 6), (0.45, 0.0, 0.243))
    )
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Tread", join(*deal), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def spoked(radius, rim, wide, spokes, bow=0.05):
    """A cast flywheel about X: a square rim, bowed spokes, a hub."""
    ring = [
        (radius - rim, -wide / 2),
        (radius, -wide / 2),
        (radius, wide / 2),
        (radius - rim, wide / 2),
    ]
    bits = [
        lathe([*ring, ring[0]], 40),
        lathe([(0.0, -wide * 0.8), (0.04, -wide * 0.8), (0.04, wide * 0.8), (0.0, wide * 0.8)], 18),
    ]
    for k in range(spokes):
        a = 2 * math.pi * k / spokes
        line = []
        for t in (0.0, 0.33, 0.66, 1.0):
            r = 0.03 + (radius - rim * 0.6 - 0.03) * t
            line.append(
                (
                    r * math.cos(a + bow * math.sin(math.pi * t) * 4),
                    r * math.sin(a + bow * math.sin(math.pi * t) * 4),
                    0.0,
                )
            )
        line = spline(line, 3)
        bits.append(
            swept(line, [0.016 - 0.004 * i / (len(line) - 1) for i in range(len(line))], 8, 0.7)
        )
    return move(join(*bits), matrix=Matrix.Rotation(math.radians(90), 4, "Y"))


def printing_press(at):
    """A treadle platen press: two cast side frames, the bed and platen, the ink disc, a big wheel."""
    owner = part("printing_press", at)
    iron, bright, wood, dark, linen = [], [], [], [], []
    frame = [
        (-0.42, 0.0),
        (-0.3, 0.0),
        (-0.24, 0.1),
        (-0.1, 0.24),
        (0.08, 0.24),
        (0.22, 0.1),
        (0.28, 0.0),
        (0.42, 0.0),
        (0.36, 0.16),
        (0.27, 0.36),
        (0.25, 0.6),
        (0.29, 0.82),
        (0.24, 1.02),
        (0.12, 1.08),
        (0.02, 0.96),
        (-0.08, 0.74),
        (-0.24, 0.62),
        (-0.3, 0.44),
        (-0.34, 0.2),
    ]
    for x in (-0.25, 0.25):
        iron.append(side_prism(frame, 0.05, x, 0.008))
        iron.append(
            side_prism([(-0.46, 0.0), (0.46, 0.0), (0.44, 0.03), (-0.44, 0.03)], 0.09, x, 0.004)
        )
    for y, z in ((-0.26, 0.4), (0.24, 0.45), (0.2, 0.95)):
        iron.append(tube([(-0.24, y, z), (0.24, y, z)], 0.022, 12))
    lean = Matrix.Translation((0, 0.02, 0.86)) @ Matrix.Rotation(math.radians(-18), 4, "X")
    iron.append(move(slab(-0.2, 0.2, -0.03, 0.03, -0.2, 0.2, 0.008), matrix=lean))
    bright.append(move(slab(-0.16, 0.16, -0.045, -0.03, -0.14, 0.14, 0.002), matrix=lean))
    dark.append(move(slab(-0.12, 0.12, -0.052, -0.045, -0.1, 0.1, 0.0), matrix=lean))
    platen = Matrix.Translation((0, -0.2, 0.78)) @ Matrix.Rotation(math.radians(38), 4, "X")
    iron.append(move(slab(-0.2, 0.2, -0.05, 0.0, -0.17, 0.17, 0.008), matrix=platen))
    linen.append(move(slab(-0.15, 0.15, -0.0, 0.004, -0.13, 0.13, 0.0), matrix=platen))
    disc = Matrix.Translation((0, 0.12, 1.22)) @ Matrix.Rotation(math.radians(42), 4, "X")
    dark.append(move(cylinder(0.2, 0.018, 40, "Z", 0.004), matrix=disc))
    iron.append(move(cylinder(0.05, 0.12, 16, "Z", 0.004, -0.12), matrix=disc))
    for y, z in ((-0.02, 1.1), (-0.055, 1.06), (-0.09, 1.02)):
        dark.append(tube([(-0.17, y, z), (0.17, y, z)], 0.018, 14))
        bright.append(tube([(-0.235, y, z), (0.235, y, z)], 0.007, 8))
    for side in (-1, 1):
        iron.append(
            swept(
                [
                    (side * 0.235, -0.09, 1.0),
                    (side * 0.235, 0.05, 1.08),
                    (side * 0.235, 0.16, 0.86),
                ],
                [0.014, 0.018, 0.02],
                8,
                0.6,
            )
        )
    wheel = move(spoked(0.36, 0.045, 0.05, 6), (0.36, 0.16, 0.46))
    iron.append(wheel)
    bright.append(tube([(-0.32, 0.16, 0.46), (0.44, 0.16, 0.46)], 0.018, 12))
    iron.append(move(spoked(0.13, 0.03, 0.035, 4, 0.0), (-0.32, 0.16, 0.46)))
    # Its treadle, on a rod from the crank.
    iron.append(slab(-0.13, 0.13, -0.5, -0.3, 0.05, 0.066, 0.004))
    iron.append(tube([(0.0, -0.32, 0.06), (0.0, 0.3, 0.05)], 0.014, 8))
    iron.append(tube([(0.0, -0.05, 0.06), (0.0, 0.1, 0.42)], 0.011, 8))
    # The feed board and the delivery board, a pile of bills on each.
    for x, y, z, tip in ((-0.36, -0.22, 0.98, 6), (0.0, -0.4, 0.94, 0)):
        hold = Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(tip), 4, "X")
        wood.append(
            move(
                slab(
                    -0.11 if x < 0 else -0.16, 0.11 if x < 0 else 0.16, -0.1, 0.1, 0.0, 0.014, 0.003
                ),
                matrix=hold,
            )
        )
        linen.append(
            move(
                slab(-0.08, 0.08, -0.08, 0.07, 0.0145, 0.045 if x < 0 else 0.028, 0.001),
                matrix=hold,
            )
        )
        iron.append(tube([(x, y, z), (x * 0.68, y + 0.16, z - 0.24)], 0.01, 8))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Dark", join(*dark), 40.0)
    mesh(owner, "Linen", join(*linen), 40.0)
    return owner


def type_cabinet(at):
    owner = part("type_cabinet", at)
    wood, brass, linen, bright = [], [], [], []
    half, deep = 0.45, 0.275
    for x in (-half + 0.015, half - 0.015):
        side = [(-deep, 0.0), (deep, 0.0), (deep, 1.13), (deep - 0.02, 1.13), (-deep, 0.93)]
        wood.append(side_prism(side, 0.03, x, 0.004))
        wood.append(slab(x - 0.012, x + 0.012, -deep + 0.05, deep - 0.05, 0.12, 0.8, 0.008))
    wood.append(slab(-half + 0.03, half - 0.03, deep - 0.015, deep, 0.03, 1.1, 0.0))
    for k in range(10):
        z = 0.07 + 0.083 * k
        wood.append(
            slab(-half + 0.033, half - 0.033, -deep + 0.004, -deep + 0.026, z, z + 0.074, 0.004)
        )
        wood.append(
            slab(-half + 0.033, half - 0.033, -deep + 0.026, deep - 0.02, z + 0.05, z + 0.055, 0.0)
        )
        for x in (-0.24, 0.24):
            brass.append(
                move(
                    prism(rounded(-0.05, 0.0, 0.05, 0.034, 0.005), 0.004, "-Y"),
                    (x, -deep + 0.004, z + 0.02),
                )
            )
            linen.append(
                slab(x - 0.04, x + 0.04, -deep + 0.0005, -deep + 0.002, z + 0.026, z + 0.047, 0.0)
            )
            brass.append(
                tube(
                    [
                        (x - 0.04, -deep + 0.004, z + 0.018),
                        (x - 0.03, -deep - 0.014, z + 0.012),
                        (x + 0.03, -deep - 0.014, z + 0.012),
                        (x + 0.04, -deep + 0.004, z + 0.018),
                    ],
                    0.004,
                    6,
                )
            )
    # The open case on its slope: its boxes, each with its type.
    slope = Matrix.Translation((0, 0.0, 1.034)) @ Matrix.Rotation(math.atan2(0.2, 0.53), 4, "X")
    case = [slab(-half + 0.034, half - 0.034, -0.26, 0.26, -0.008, 0.0, 0.0)]
    for x in (-half + 0.04, half - 0.04):
        case.append(slab(x - 0.006, x + 0.006, -0.26, 0.26, 0.0, 0.032, 0.002))
    for y in (-0.256, 0.0, 0.256):
        case.append(slab(-half + 0.04, half - 0.04, y - 0.004, y + 0.004, 0.0, 0.032, 0.001))
    for k in range(1, 12):
        x = -half + 0.04 + (2 * half - 0.08) * k / 12
        case.append(slab(x - 0.0025, x + 0.0025, -0.252, 0.252, 0.0, 0.028, 0.0))
    for k in range(1, 6):
        y = -0.256 + 0.512 * k / 6
        case.append(slab(-half + 0.045, half - 0.045, y - 0.0025, y + 0.0025, 0.0, 0.028, 0.0))
    wood.append(move(join(*case), matrix=slope))
    chance = random.Random(6)
    letters = []
    for column in range(12):
        for row in range(6):
            x0 = -half + 0.045 + 0.0683 * column
            y0 = -0.25 + 0.0853 * row
            letters.append(
                slab(
                    x0 + 0.004,
                    x0 + 0.058,
                    y0 + 0.004,
                    y0 + 0.074,
                    0.0,
                    0.008 + 0.012 * chance.random(),
                    0.002,
                )
            )
    bright.append(move(join(*letters), matrix=slope))
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Linen", join(*linen), 40.0)
    mesh(owner, "Plate", join(*bright), 40.0)
    return owner


def dynamo_set(at):
    """An enclosed high-speed engine at -X, its flywheel, a four-pole dynamo at +X, one bedplate."""
    owner = part("dynamo_set", at)
    iron, brass, bright, plate = [], [], [], []
    iron.append(slab(-1.2, 1.2, -0.42, 0.42, 0.0, 0.05, 0.008))
    iron.append(slab(-1.16, 1.16, -0.38, 0.38, 0.05, 0.16, 0.012))
    for x in (-1.08, -0.4, 0.3, 1.08):
        for y in (-0.4, 0.4):
            bright.append(move(hexagon(0.04, 0.022, "Z"), (x, y, 0.05)))
    # The engine: its crank chamber with doors, two cylinders over it, their covers studded.
    iron.append(slab(-1.08, -0.42, -0.26, 0.26, 0.16, 0.74, 0.03))
    for x in (-0.92, -0.58):
        iron.append(move(cylinder(0.105, 0.012, 24, "-Y", 0.003), (x, -0.26, 0.46)))
        iron.append(move(slab(-0.11, 0.11, -0.016, 0.0, -0.16, 0.16, 0.01), (x, -0.26, 0.46)))
        for dx in (-0.09, 0.09):
            for dz in (-0.14, 0.14):
                bright.append(bolt((x + dx, -0.276, 0.46 + dz), 0.016, "-Y", 0.008))
        brass.append(
            move(
                turned([(0.012, 0.0), (0.02, 0.01), (0.024, 0.03), (0.01, 0.045)], 12, axis="-Y"),
                (x, -0.276, 0.46),
            )
        )
    iron.append(slab(-1.06, -0.44, -0.2, 0.2, 0.74, 0.82, 0.015))
    for x, r in ((-0.92, 0.15), (-0.59, 0.17)):
        iron.append(move(cylinder(r, 0.42, 32, "Z", 0.006), (x, 0.0, 0.82)))
        iron.append(move(cylinder(r + 0.028, 0.035, 32, "Z", 0.005), (x, 0.0, 1.21)))
        iron.append(move(cylinder(r * 0.6, 0.03, 24, "Z", 0.008), (x, 0.0, 1.245)))
        for z in (0.9, 1.12):
            brass.append(
                move(
                    lathe([(r, 0.0), (r + 0.004, 0.0), (r + 0.004, 0.022), (r, 0.022)], 32),
                    (x, 0.0, z),
                )
            )
        for k in range(10):
            a = 2 * math.pi * k / 10
            bright.append(
                move(
                    hexagon(0.022, 0.014, "Z"),
                    (x + (r + 0.012) * math.cos(a), (r + 0.012) * math.sin(a), 1.245),
                )
            )
    steam = spline(
        [(-1.02, 0.24, 1.5), (-1.02, 0.24, 1.2), (-1.0, 0.22, 1.08), (-0.9, 0.12, 1.06)], 5
    )
    iron.append(swept(steam, [0.04] * len(steam), 12))
    iron.append(move(cylinder(0.075, 0.022, 20, "Z", 0.003), (-1.02, 0.24, 1.32)))
    brass.append(
        move(
            wheel(0.075, 5, 0.012),
            matrix=Matrix.Translation((-1.02, 0.12, 1.2))
            @ Matrix.Rotation(math.radians(90), 4, "X"),
        )
    )
    bright.append(tube([(-1.02, 0.24, 1.2), (-1.02, 0.12, 1.2)], 0.01, 8))
    brass.append(move(cylinder(0.052, 0.02, 24, "-Y", 0.004), (-0.76, -0.2, 0.93)))
    plate.append(move(cylinder(0.043, 0.002, 24, "-Y"), (-0.76, -0.2205, 0.93)))
    bright.append(tube([(-0.76, -0.2, 0.93), (-0.76, -0.12, 0.93)], 0.008, 8))
    # The flywheel between them, half in its pit.
    iron.append(move(spoked(0.44, 0.08, 0.1, 6, 0.0), (-0.25, 0.0, 0.62)))
    bright.append(tube([(-0.44, 0.0, 0.62), (1.1, 0.0, 0.62)], 0.045, 16))
    # The dynamo: its ring yoke on feet, four poles' coils, the armature, the commutator and brushes.
    yoke = [
        (0.36, -0.17),
        (0.45, -0.17),
        (0.46, -0.16),
        (0.46, 0.16),
        (0.45, 0.17),
        (0.36, 0.17),
        (0.36, -0.17),
    ]
    iron.append(
        move(
            move(lathe(yoke, 40), matrix=Matrix.Rotation(math.radians(90), 4, "Y")),
            (0.32, 0.0, 0.62),
        )
    )
    for y in (-0.36, 0.36):
        iron.append(slab(0.17, 0.47, y - 0.08, y + 0.08, 0.16, 0.36, 0.012))
    for k in range(4):
        spun = Matrix.Translation((0.32, 0.0, 0.62)) @ Matrix.Rotation(
            math.radians(45 + 90 * k), 4, "X"
        )
        iron.append(move(slab(-0.12, 0.12, -0.09, 0.09, 0.225, 0.37, 0.006), matrix=spun))
        plate.append(move(slab(-0.15, 0.15, -0.125, 0.125, 0.25, 0.345, 0.02), matrix=spun))
    core = move(cylinder(0.212, 0.3, 36, "X", 0.006), (0.17, 0.0, 0.62))
    plate.append(core)
    winding = [(0.06, 0.0), (0.2, 0.0), (0.205, 0.02), (0.17, 0.09), (0.06, 0.1)]
    brass.append(
        move(
            move(lathe(winding, 32), matrix=Matrix.Rotation(math.radians(90), 4, "Y")),
            (0.47, 0.0, 0.62),
        )
    )
    segments = []
    for k in range(36):
        a = 2 * math.pi * k / 36
        segments.append(
            move(
                slab(0.0, 0.13, -0.0095, 0.0095, 0.1, 0.122, 0.0),
                matrix=Matrix.Translation((0.6, 0.0, 0.62)) @ Matrix.Rotation(a, 4, "X"),
            )
        )
    brass.append(join(*segments))
    for k in range(4):
        spun = Matrix.Translation((0.665, 0.0, 0.62)) @ Matrix.Rotation(
            math.radians(90 * k), 4, "X"
        )
        brass.append(
            move(
                join(
                    slab(-0.045, 0.045, -0.02, 0.02, 0.122, 0.175, 0.003),
                    tube([(0.0, 0.0, 0.16), (0.1, 0.0, 0.2)], 0.008, 7),
                ),
                matrix=spun,
            )
        )
    iron.append(
        move(
            move(
                lathe(
                    [
                        (0.17, -0.012),
                        (0.215, -0.012),
                        (0.215, 0.012),
                        (0.17, 0.012),
                        (0.17, -0.012),
                    ],
                    32,
                ),
                matrix=Matrix.Rotation(math.radians(90), 4, "Y"),
            ),
            (0.775, 0.0, 0.62),
        )
    )
    # The outer bearing on its pedestal, its cap and its oil cup.
    iron.append(
        side_prism(
            [(-0.17, 0.16), (0.17, 0.16), (0.09, 0.5), (0.085, 0.64), (-0.085, 0.64), (-0.09, 0.5)],
            0.16,
            0.95,
            0.01,
        )
    )
    iron.append(move(cylinder(0.088, 0.17, 24, "X", 0.006), (0.865, 0.0, 0.64)))
    brass.append(
        move(
            turned([(0.014, 0.0), (0.024, 0.012), (0.024, 0.05), (0.01, 0.06)], 12),
            (0.95, 0.0, 0.72),
        )
    )
    # Its terminals and its leads down to the deck.
    iron.append(slab(0.2, 0.44, -0.08, 0.08, 1.075, 1.1, 0.004))
    for y in (-0.045, 0.045):
        brass.append(move(cylinder(0.016, 0.05, 12, "Z", 0.003), (0.32, y, 1.1)))
        lead = spline(
            [
                (0.32, y, 1.135),
                (0.4, y * 3, 1.13),
                (0.5, y * 7, 0.8),
                (0.52, y * 8.4, 0.3),
                (0.52, y * 8.6, 0.06),
            ],
            5,
        )
        iron.append(swept(lead, [0.013] * len(lead), 8))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Plate", join(*plate), 40.0)
    return owner


def draped(x0, x1, y, z, down_front, down_back, seed):
    """A cloth over a rail along X, its two falls in soft folds."""
    chance = random.Random(seed)
    phase = chance.uniform(0, 6)
    rows = []
    columns = max(6, int((x1 - x0) / 0.045))
    steps = (
        [(-1, t) for t in (1.0, 0.8, 0.6, 0.4, 0.2)]
        + [(-1, 0.06), (0, 0.0), (1, 0.06)]
        + [(1, t) for t in (0.2, 0.4, 0.6, 0.8, 1.0)]
    )
    for side, t in steps:
        fall = down_front if side < 0 else down_back
        row = []
        for k in range(columns + 1):
            u = k / columns
            fold = (
                0.012
                * min(1.0, t * 3)
                * math.sin(2 * math.pi * (u * (x1 - x0) / 0.19) + phase + side)
            )
            out = side * (0.017 + 0.004 * t) + fold
            sag = 0.006 * math.sin(math.pi * u * 2 + phase) if t == 1.0 else 0.0
            row.append(
                (
                    x0 + (x1 - x0) * u,
                    y + (out if side else 0.0),
                    z + 0.017 - (fall * t if side else 0.0) + sag if side else z + 0.018,
                )
            )
        rows.append(row)
    outer = loft(rows, first=False, last=False, closed=False)
    outer = faced(
        outer,
        lambda face: face.calc_center_median() - Vector((face.calc_center_median().x, y, z - 0.3)),
    )
    # The other side of the cloth, a hair within it.
    inner = loft(
        [[(a, y + (b - y) * 0.72, c - 0.003) for a, b, c in row] for row in rows],
        first=False,
        last=False,
        closed=False,
    )
    inner = faced(
        inner,
        lambda face: Vector((face.calc_center_median().x, y, z - 0.3)) - face.calc_center_median(),
    )
    return join(outer, inner)


def drying_horse(at):
    owner = part("drying_horse", at)
    iron, linen = [], []
    for x in (-0.735, 0.735):
        iron.append(slab(x - 0.015, x + 0.015, -0.25, 0.25, 0.0, 0.035, 0.004))
        iron.append(tube([(x, 0.0, 0.03), (x, 0.0, 1.68)], 0.015, 10))
        iron.append(tube([(x, -0.2, 0.03), (x, 0.0, 0.42)], 0.009, 8))
        iron.append(tube([(x, 0.2, 0.03), (x, 0.0, 0.42)], 0.009, 8))
        for z in (0.95, 1.35, 1.66):
            iron.append(tube([(x, -0.19, z), (x, 0.19, z)], 0.01, 8))
    rails = [(-0.17, 1.35), (0.0, 1.66), (0.17, 1.35), (-0.17, 0.95), (0.17, 0.95)]
    for y, z in rails:
        iron.append(tube([(-0.735, y, z), (0.735, y, z)], 0.011, 10))
    falls = (
        (-0.7, 0.1, 0, 0.36, 0.34),
        (0.14, 0.7, 0, 0.36, 0.3),
        (-0.68, 0.66, 1, 0.26, 0.26),
        (-0.62, -0.02, 2, 0.35, 0.33),
        (0.1, 0.62, 2, 0.32, 0.35),
        (-0.69, 0.68, 3, 0.62, 0.55),
        (-0.6, 0.55, 4, 0.55, 0.6),
    )
    for seed, (x0, x1, rail, front, back) in enumerate(falls):
        y, z = rails[rail]
        linen.append(draped(x0, x1, y, z, front, back, seed))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Linen", join(*linen), 70.0)
    return owner


def laundry_hamper(at):
    """Willow woven round stakes: rounds of it one over another, waved in and out of the stakes."""
    owner = part("laundry_hamper", at)
    willow, leather, brass, hemp = [], [], [], []
    rounds = 13
    ring = loop(-1.0, 1.0, -1.0, 1.0, 0.28, 5)
    dense = []
    for k, (a, b) in enumerate(ring):
        c, d = ring[(k + 1) % len(ring)]
        steps = max(1, round(math.hypot(c - a, d - b) / 0.2))
        dense += [(a + (c - a) * m / steps, b + (d - b) * m / steps) for m in range(steps)]
    for k in range(rounds):
        z = 0.02 + 0.52 * k / (rounds - 1)
        grow = 0.9 + 0.08 * k / (rounds - 1)
        line = []
        for m, (a, b) in enumerate(dense):
            wave = 1.0 + (0.012 if (m + k) % 2 else -0.012)
            line.append((0.39 * grow * a * wave, 0.265 * grow * b * wave, z))
        willow.append(tube(line, 0.0215, 5, closed=True))
    for z, grow in ((0.55, 0.985), (0.565, 0.99)):
        willow.append(
            tube([(0.39 * grow * a, 0.265 * grow * b, z) for a, b in dense], 0.017, 6, closed=True)
        )
    willow.append(slab(-0.33, 0.33, -0.22, 0.22, 0.004, 0.02, 0.0))
    # Its lid: rounds drawn in to the middle, rising.
    for k in range(7):
        grow = 1.0 - 0.143 * k
        z = 0.592 + 0.045 * (1 - (1 - k / 7) ** 2)
        willow.append(
            tube([(0.395 * grow * a, 0.268 * grow * b, z) for a, b in dense], 0.021, 5, closed=True)
        )
    willow.append(slab(-0.38, 0.38, -0.25, 0.25, 0.575, 0.585, 0.0))
    for x in (-0.2, 0.2):
        strap = [
            (-0.272, 0.36),
            (-0.278, 0.36),
            (-0.292, 0.6),
            (-0.28, 0.628),
            (-0.1, 0.664),
            (0.1, 0.664),
            (0.26, 0.632),
            (0.28, 0.6),
            (0.272, 0.36),
            (0.266, 0.36),
            (0.268, 0.6),
            (0.25, 0.622),
            (0.1, 0.656),
            (-0.1, 0.656),
            (-0.27, 0.62),
            (-0.284, 0.596),
        ]
        leather.append(side_prism(strap, 0.032, x, 0.0))
        brass.append(
            move(
                prism(rounded(-0.022, -0.015, 0.022, 0.015, 0.004), 0.007, "-Y"), (x, -0.288, 0.48)
            )
        )
    for side in (-1, 1):
        grip = spline(
            [
                (side * 0.385, -0.09, 0.42),
                (side * 0.43, -0.06, 0.37),
                (side * 0.44, 0.0, 0.35),
                (side * 0.43, 0.06, 0.37),
                (side * 0.385, 0.09, 0.42),
            ],
            4,
        )
        hemp.append(swept(grip, [0.012] * len(grip), 8))
    mesh(owner, "Tread", join(*willow), 60.0)
    mesh(owner, "Leather", join(*leather), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Hemp", join(*hemp), 60.0)
    return owner


def ash_hoist(at):
    owner = part("ash_hoist", at)
    iron, plate, bright, coal = [], [], [], []
    for x in (-0.46, 0.46):
        for y in (0.0, 0.41):
            iron.append(slab(x - 0.025, x + 0.025, y - 0.025, y + 0.025, 0.0, 1.0, 0.003))
        iron.append(slab(x - 0.012, x + 0.012, 0.025, 0.385, 0.18, 0.23, 0.002))

    def ring(x, y0, y1, z):
        return [(-x, y0, z), (x, y0, z), (x, y1, z), (-x, y1, z)]

    hopper = loft(
        [
            ring(0.13, 0.12, 0.32, 0.34),
            ring(0.13, 0.12, 0.32, 0.46),
            ring(0.44, -0.04, 0.42, 0.86),
            ring(0.44, -0.04, 0.42, 1.06),
            ring(0.415, -0.015, 0.395, 1.06),
            ring(0.415, -0.015, 0.395, 0.9),
        ]
    )
    plate.append(hopper)
    iron.append(
        join(
            slab(-0.46, 0.46, -0.06, -0.035, 1.02, 1.07, 0.003),
            slab(-0.46, -0.435, -0.06, 0.44, 1.02, 1.07, 0.003),
            slab(0.435, 0.46, -0.06, 0.44, 1.02, 1.07, 0.003),
        )
    )
    for x in (-0.36, -0.12, 0.12, 0.36):
        for z in (0.9, 0.99):
            iron.append(rivet((x, -0.04, z), 0.011))
    # The lid thrown back against the bulkhead, its chains.
    lid = Matrix.Translation((0, 0.415, 1.07)) @ Matrix.Rotation(math.radians(8), 4, "X")
    plate.append(move(slab(-0.45, 0.45, -0.012, 0.0, 0.0, 0.48, 0.004), matrix=lid))
    for z in (0.1, 0.36):
        iron.append(move(slab(-0.43, 0.43, -0.024, -0.012, z, z + 0.04, 0.003), matrix=lid))
    for x in (-0.38, 0.38):
        for k in range(7):
            t = k / 6
            link = move(
                tube(arc((0, 0, 0), 0.016, 0, 360, 10)[:-1], 0.004, 5, closed=True),
                matrix=Matrix.Rotation(math.radians(90 * (k % 2)), 4, "Z"),
            )
            iron.append(
                move(link, (x, 0.36 - 0.36 * t, 1.42 - 0.34 * t - 0.09 * math.sin(math.pi * t)))
            )
    # The pipe that shoots the ashes over her side, its valve.
    shoot = spline([(0.0, 0.22, 0.36), (0.0, 0.22, 0.2), (0.0, 0.3, 0.12), (0.0, 0.44, 0.1)], 5)
    iron.append(swept(shoot, [0.09] * len(shoot), 18))
    bright.append(
        move(
            wheel(0.085, 5, 0.013),
            matrix=Matrix.Translation((0.26, 0.1, 0.4)) @ Matrix.Rotation(math.radians(90), 4, "X"),
        )
    )
    iron.append(tube([(0.26, 0.1, 0.4), (0.12, 0.2, 0.4)], 0.012, 8))
    # Two ash buckets before it, one full.
    pail = [
        (0.0, 0.0),
        (0.12, 0.0),
        (0.128, 0.01),
        (0.155, 0.36),
        (0.164, 0.37),
        (0.15, 0.37),
        (0.116, 0.02),
        (0.0, 0.02),
    ]
    for x, y in ((-0.24, -0.27), (0.17, -0.25)):
        plate.append(move(lathe(pail, 24), (x, y, 0.0)))
        for z in (0.1, 0.26):
            iron.append(
                move(
                    lathe(
                        [
                            (0.13 + 0.075 * z, z),
                            (0.136 + 0.075 * z, z),
                            (0.139 + 0.075 * z, z + 0.03),
                            (0.133 + 0.075 * z, z + 0.03),
                        ],
                        24,
                    ),
                    (x, y, 0.0),
                )
            )
        iron.append(
            move(
                tube(arc((0.0, 0.0, 0.34), 0.152, -20.0 if x > 0 else 12.0, 168.0, 14), 0.008, 7),
                (x, y, 0.0),
            )
        )
    chance = random.Random(9)
    for _ in range(26):
        a, r = chance.uniform(0, 6.28), 0.12 * math.sqrt(chance.random())
        s = chance.uniform(0.02, 0.045)
        lump = move(
            box((s, s * 0.8, s * 0.7), (0, 0, 0), s * 0.22, 1),
            matrix=Matrix.Rotation(chance.uniform(0, 3), 4, "Z")
            @ Matrix.Rotation(chance.uniform(0, 1), 4, "X"),
        )
        coal.append(
            move(
                lump,
                (-0.24 + r * math.cos(a), -0.27 + r * math.sin(a), 0.33 + 0.05 * (1 - r / 0.12)),
            )
        )
    coal.append(move(cylinder(0.142, 0.012, 20, "Z"), (-0.24, -0.27, 0.31)))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Plate", join(*plate), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Coal", join(*coal), 40.0)
    return owner


def knife_cleaner(at):
    """A drum of felt and brushes turned by a crank, knives stuck in the slots round its rim."""
    owner = part("knife_cleaner", at)
    iron, wood, brass, white, bright = [], [], [], [], []
    middle = (0.0, 0.02, 0.94)
    for side in (-1, 1):
        x = side * 0.2
        leg = [
            (-0.26, 0.0),
            (-0.2, 0.0),
            (-0.1, 0.36),
            (0.1, 0.36),
            (0.2, 0.0),
            (0.26, 0.0),
            (0.13, 0.5),
            (0.05, 0.9),
            (0.05, 0.98),
            (-0.05, 0.98),
            (-0.05, 0.9),
            (-0.13, 0.5),
        ]
        iron.append(side_prism([(y + 0.02, z) for y, z in leg], 0.035, x, 0.006))
        iron.append(
            side_prism([(-0.27, 0.0), (0.27, 0.0), (0.26, 0.022), (-0.26, 0.022)], 0.07, x, 0.003)
        )
    for y, z in ((-0.13, 0.3), (0.17, 0.3)):
        iron.append(tube([(-0.2, y, z), (0.2, y, z)], 0.014, 10))
    drum = [
        (0.0, -0.1),
        (0.25, -0.1),
        (0.275, -0.085),
        (0.28, -0.07),
        (0.28, 0.07),
        (0.275, 0.085),
        (0.25, 0.1),
        (0.0, 0.1),
    ]
    wood.append(
        move(move(lathe(drum, 40), matrix=Matrix.Rotation(math.radians(90), 4, "Y")), middle)
    )
    for side in (-1, 1):
        ring = [(0.235, 0.0), (0.255, 0.0), (0.252, 0.008), (0.238, 0.008), (0.235, 0.0)]
        turned_ring = move(lathe(ring, 36), matrix=Matrix.Rotation(math.radians(90 * side), 4, "Y"))
        brass.append(move(turned_ring, (side * 0.1, middle[1], middle[2])))
        brass.append(
            move(
                cylinder(0.05, 0.03, 20, "X" if side > 0 else "-X", 0.005),
                (side * 0.1, middle[1], middle[2]),
            )
        )
    iron.append(tube([(-0.26, middle[1], middle[2]), (0.3, middle[1], middle[2])], 0.016, 12))
    iron.append(
        swept(
            [
                (0.29, middle[1], middle[2]),
                (0.292, middle[1] - 0.09, middle[2] - 0.12),
                (0.29, middle[1] - 0.13, middle[2] - 0.2),
            ],
            [0.015, 0.012, 0.014],
            9,
        )
    )
    wood.append(
        move(
            turned(
                [(0.012, 0.0), (0.017, 0.012), (0.014, 0.05), (0.017, 0.085), (0.01, 0.095)],
                12,
                axis="X",
            ),
            (0.255 - 0.0, middle[1] - 0.13, middle[2] - 0.2),
        )
    )
    for k in range(7):
        a = math.radians(30 + 20 * k)
        out = Matrix.Translation(middle) @ Matrix.Rotation(a - math.radians(90), 4, "X")
        bright.append(move(slab(-0.011, 0.011, -0.0015, 0.0015, 0.27, 0.31, 0.0), matrix=out))
        white.append(move(slab(-0.013, 0.013, -0.006, 0.006, 0.31, 0.395, 0.004), matrix=out))
    brass.append(
        move(prism(rounded(-0.07, -0.03, 0.07, 0.03, 0.012), 0.004, "-Y"), (0.0, -0.262, 0.94))
    )
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    return owner


def iron_safe(at):
    owner = part("iron_safe", at)
    paint, brass, iron = [], [], []
    half, deep, top = 0.375, 0.35, 1.25
    paint.append(slab(-half + 0.008, half - 0.008, -deep + 0.035, deep, 0.07, top - 0.03, 0.012))
    iron.append(slab(-half, half, -deep + 0.02, deep, 0.0, 0.075, 0.01))
    iron.append(
        on_top(
            -half,
            half,
            -deep + 0.02,
            deep,
            ((0.012, 0.0), (0.0, 0.01), (0.0, 0.022), (0.016, 0.032)),
            top - 0.032,
            filled=True,
        )
    )
    front = -deep + 0.035
    paint.append(
        moulded(
            -half + 0.045,
            half - 0.045,
            0.13,
            top - 0.09,
            ((0.0, 0.0), (0.0, 0.022), (0.008, 0.028), (0.03, 0.028), (0.036, 0.02), (0.05, 0.02)),
            front,
            filled=True,
        )
    )
    for inset in (0.0, 0.028):
        line = 0.006
        brass.append(
            moulded(
                -half + 0.11 + inset,
                half - 0.11 - inset,
                0.2 + inset,
                top - 0.16 - inset,
                ((0.0, 0.0195), (0.0, 0.0212), (line, 0.0212), (line, 0.0195)),
                front,
            )
        )
    face = front - 0.02
    brass.append(
        move(
            wheel(0.062, 4, 0.012),
            matrix=Matrix.Translation((0.17, face - 0.04, 0.68))
            @ Matrix.Rotation(math.radians(90), 4, "X"),
        )
    )
    brass.append(tube([(0.17, face, 0.68), (0.17, face - 0.045, 0.68)], 0.013, 12))
    for x in (0.0, 0.12):
        scutcheon = [
            (0.0, -0.024),
            (0.012, -0.012),
            (0.017, 0.004),
            (0.01, 0.018),
            (0.0, 0.024),
            (-0.01, 0.018),
            (-0.017, 0.004),
            (-0.012, -0.012),
        ]
        brass.append(move(prism(scutcheon, 0.005, "-Y", 0.001, 1), (x - 0.04, face - 0.002, 0.8)))
    brass.append(
        move(prism(rounded(-0.1, -0.034, 0.1, 0.034, 0.01), 0.004, "-Y"), (0.0, face - 0.002, 1.0))
    )
    for z in (0.3, 0.98):
        iron.append(move(cylinder(0.019, 0.13, 16, "Z", 0.004), (-half + 0.034, front - 0.014, z)))
        brass.append(
            move(cylinder(0.01, 0.012, 10, "Z", 0.003), (-half + 0.034, front - 0.014, z + 0.13))
        )
    mesh(owner, "Brass", join(*brass), 40.0)
    mesh(owner, "Iron", join(*paint, *iron), 40.0)
    return owner


def butcher_block(at):
    owner = part("butcher_block", at)
    deal, iron, bright, wood = [], [], [], []
    top = 0.88
    for row in range(4):
        for column in range(6):
            x0 = -0.45 + 0.15 * column
            y0 = -0.325 + 0.1625 * row
            sink = 0.012 * math.exp(-((x0 + 0.05) ** 2 + (y0 + 0.02) ** 2) / 0.05)
            deal.append(
                slab(
                    x0 + 0.0006,
                    x0 + 0.1494,
                    y0 + 0.0006,
                    y0 + 0.1619,
                    top - 0.3,
                    top - sink,
                    0.0025,
                )
            )
    for x in (-0.37, 0.37):
        for y in (-0.25, 0.25):
            deal.append(move(tapered(0.0, 0.0, 0.0, top - 0.3, 0.045, 0.06, 0.006), (x, y, 0.0)))
    for z in (top - 0.08, top - 0.25):
        iron.append(
            join(
                slab(-0.455, 0.455, -0.33, -0.324, z, z + 0.035, 0.001),
                slab(-0.455, 0.455, 0.324, 0.33, z, z + 0.035, 0.001),
                slab(-0.456, -0.45, -0.33, 0.33, z, z + 0.035, 0.001),
                slab(0.45, 0.456, -0.33, 0.33, z, z + 0.035, 0.001),
            )
        )
        for x in (-0.3, 0.0, 0.3):
            iron.append(rivet((x, -0.33, z + 0.0175), 0.008))
    # A cleaver sunk by its corner in the block, a second lying, knives and a steel.
    chop = (
        Matrix.Translation((0.14, 0.05, top + 0.055))
        @ Matrix.Rotation(math.radians(25), 4, "Z")
        @ Matrix.Rotation(math.radians(14), 4, "Y")
    )
    bright.append(
        move(
            prism(
                [(-0.13, -0.06), (0.07, -0.065), (0.075, 0.03), (-0.12, 0.04)],
                0.005,
                "-Y",
                0.001,
                1,
            ),
            matrix=chop,
        )
    )
    wood.append(move(tube([(0.07, 0.0, 0.012), (0.2, 0.0, 0.02)], 0.014, 9), matrix=chop))
    for k, (x, y, long, spin) in enumerate(
        ((-0.3, -0.18, 0.24, 8), (-0.27, -0.1, 0.18, -5), (-0.31, -0.24, 0.28, 3))
    ):
        lie = Matrix.Translation((x, y, top)) @ Matrix.Rotation(math.radians(spin), 4, "Z")
        bright.append(
            move(slab(0.0, long * 0.6, -0.014 + 0.004 * k, 0.014, 0.004, 0.007, 0.001), matrix=lie)
        )
        wood.append(move(slab(-long * 0.42, 0.0, -0.011, 0.011, 0.0, 0.017, 0.004), matrix=lie))
    mesh(owner, "Tread", join(*deal), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    return owner


def tray_edge(x0, x1, y0, y1, inward, z):
    return [
        (x0 + inward, y0 + inward, z),
        (x1 - inward, y0 + inward, z),
        (x1 - inward, y1 - inward, z),
        (x0 + inward, y1 - inward, z),
    ]


def photo_bench(at):
    owner = part("photo_bench", at)
    wood, white, dark, brass, signal, foil = [], [], [], [], [], []
    top = 0.86
    wood.append(boards(-0.7, 0.7, -0.3, 0.3, top - 0.03, top, 3, 0.002))
    wood.append(slab(-0.68, 0.68, 0.27, 0.3, top, top + 0.07, 0.004))
    for x in (-0.64, 0.64):
        for y in (-0.24, 0.24):
            wood.append(slab(x - 0.03, x + 0.03, y - 0.03, y + 0.03, 0.0, top - 0.03, 0.004))
        wood.append(slab(x - 0.015, x + 0.015, -0.21, 0.21, 0.2, 0.26, 0.003))
    wood.append(slab(-0.61, 0.61, -0.262, -0.24, top - 0.12, top - 0.03, 0.003))
    wood.append(boards(-0.62, 0.62, -0.2, 0.2, 0.26, 0.28, 2, 0.006))
    for x in (-0.5, -0.17, 0.16):
        x0, x1 = x - 0.14, x + 0.14
        sides = ((0.02, 0.0), (0.0, 0.05), (-0.004, 0.054), (0.006, 0.054), (0.024, 0.012))
        white.append(
            loft([tray_edge(x0, x1, -0.25, 0.06, inward, top + up) for inward, up in sides])
        )
        dark.append(slab(x0 + 0.02, x1 - 0.02, -0.23, 0.04, top + 0.018, top + 0.026, 0.0))
    for k, x in enumerate((-0.58, -0.47, -0.36, -0.25, -0.14, -0.03)):
        glass, cap = bottle(0.036, 0.2 + 0.03 * (k % 2), 0.3)
        dark.append(move(glass, (x, 0.19, top)))
        foil.append(move(cap, (x, 0.19, top)))
        white.append(move(label(0.036, 0.05, 0.11), (x, 0.19, top)))
    # The ruby lamp on its stand, its chimney.
    brass.append(
        move(
            turned([(0.075, 0.0), (0.07, 0.012), (0.02, 0.03), (0.014, 0.07), (0.05, 0.09)], 20),
            (0.52, 0.08, top),
        )
    )
    signal.append(slab(0.455, 0.585, 0.015, 0.145, top + 0.09, top + 0.24, 0.003))
    brass += [
        slab(x, x + 0.01, y, y + 0.01, top + 0.088, top + 0.245, 0.001)
        for x in (0.45, 0.58)
        for y in (0.01, 0.14)
    ]
    brass.append(
        on_top(
            0.44, 0.6, 0.0, 0.16, ((0.0, 0.0), (0.0, 0.008), (0.05, 0.05)), top + 0.24, filled=True
        )
    )
    brass.append(move(cylinder(0.024, 0.055, 14, "Z", 0.003), (0.52, 0.08, top + 0.285)))
    # A rack of plates drying, a measure.
    wood.append(slab(0.4, 0.64, -0.24, -0.1, top, top + 0.016, 0.003))
    for k in range(7):
        x = 0.42 + 0.033 * k
        dark.append(
            move(
                slab(-0.0015, 0.0015, -0.055, 0.055, 0.012, 0.13, 0.0),
                matrix=Matrix.Translation((x, -0.17, top))
                @ Matrix.Rotation(math.radians(9), 4, "Y"),
            )
        )
    for x in (-0.4, -0.1, 0.25):
        wood.append(slab(x - 0.12, x + 0.12, -0.16, 0.14, 0.281, 0.281 + 0.13, 0.004))
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Dark", join(*dark), 40.0)
    mesh(owner, "Brass", join(*brass, *foil), 40.0)
    mesh(owner, "Signal", join(*signal), 40.0)
    return owner


def crew_bunk(at):
    """An iron bunk for two, one over the other: tube posts, a wire bottom, ticking, a dark blanket."""
    owner = part("crew_bunk", at)
    iron, ticking, blanket, linen, deal = [], [], [], [], []
    half, deep, top = 0.95, 0.35, 1.6
    for x in (-half + 0.02, half - 0.02):
        for y in (-deep + 0.02, deep - 0.02):
            iron.append(tube([(x, y, 0.0), (x, y, top - 0.045)], 0.0165, 10))
            iron.append(
                move(
                    turned([(0.017, 0.0), (0.022, 0.012), (0.018, 0.03), (0.004, 0.045)], 12),
                    (x, y, top - 0.045),
                )
            )
            iron.append(move(cylinder(0.034, 0.012, 14, "Z", 0.003), (x, y, 0.0)))
        for z in (0.3, 0.62, 1.05, 1.36):
            iron.append(tube([(x, -deep + 0.02, z), (x, deep - 0.02, z)], 0.0115, 8))
        for y in (-0.16, 0.0, 0.16):
            for low, high in ((0.3, 0.62), (1.05, 1.36)):
                iron.append(tube([(x, y, low), (x, y, high)], 0.006, 6))
    for index, z in enumerate((0.3, 1.05)):
        for y in (-deep + 0.02, deep - 0.02):
            iron.append(
                slab(-half + 0.03, half - 0.03, y - 0.006, y + 0.006, z - 0.02, z + 0.02, 0.002)
            )
        for k in range(12):
            x = -half + 0.12 + (2 * half - 0.24) * k / 11
            iron.append(slab(x - 0.012, x + 0.012, -deep + 0.026, deep - 0.026, z - 0.004, z, 0.0))
        ticking.append(
            cushion(
                -half + 0.05, half - 0.05, -deep + 0.04, deep - 0.04, z, z + 0.1, 0.012, 0.03, 0.05
            )
        )
        linen.append(
            cushion(
                -half + 0.08,
                -half + 0.38,
                -0.23,
                0.23,
                z + 0.092,
                z + 0.175,
                0.022,
                0.035,
                0.05,
            )
        )
        linen.append(bedding(-half + 0.42, -half + 0.6, z + 0.108, 0.004, index))
        blanket.append(bedding(-half + 0.56, half - 0.06, z + 0.105, 0.0, index + 2))
    # The board along the upper one that keeps a sleeper in, and the steps up to it.
    deal.append(slab(-0.5, 0.62, -deep + 0.004, -deep + 0.022, 1.07, 1.23, 0.005))
    for z in (0.62, 0.86):
        iron.append(tube([(0.7, -deep + 0.02, z), (0.93, -deep + 0.02, z)], 0.0115, 8))
    iron.append(tube([(0.7, -deep + 0.02, 0.3), (0.7, -deep + 0.02, 1.05)], 0.0115, 8))
    mesh(owner, "Iron", join(*iron), 40.0)
    mesh(owner, "Canvas", join(*ticking), 60.0)
    mesh(owner, "Linen", join(*linen), 60.0)
    mesh(owner, "Serge", join(*blanket), 60.0)
    mesh(owner, "Tread", join(*deal), 40.0)
    return owner


def bedding(x0, x1, z, lift, seed):
    """A blanket or a sheet laid over a mattress and hanging down its sides, rumpled a little."""
    chance = random.Random(seed)
    phase = chance.uniform(0, 6)
    profile = [
        (-0.327, -0.115),
        (-0.329, -0.05),
        (-0.318, -0.006),
        (-0.28, 0.008),
        (-0.14, 0.013),
        (0.0, 0.015),
        (0.14, 0.013),
        (0.28, 0.008),
        (0.318, -0.006),
        (0.329, -0.05),
        (0.327, -0.115),
    ]
    rows = []
    count = max(3, int((x1 - x0) / 0.09))
    for k in range(count + 1):
        x = x0 + (x1 - x0) * k / count
        row = []
        for m, (y, up) in enumerate(profile):
            wave = 0.006 * math.sin(9 * x + 1.7 * m + phase)
            out = 1.0 + (lift + (0.01 * math.sin(14 * x + phase) if abs(y) > 0.3 else 0.0))
            row.append((x, y * out, z + up + lift + (wave if abs(y) < 0.3 else 0.0)))
        rows.append(row)
    return faced(
        loft(rows, first=False, last=False, closed=False),
        lambda face: (
            face.calc_center_median() - Vector((face.calc_center_median().x, 0.0, z - 0.3))
        ),
    )


def goods_sack(at):
    """A sack of flour on its side: full in its middle, flat at its sewn ends, an ear at each corner."""
    owner = part("goods_sack", at)
    rows, around = [], 18
    ends = (0.0, 0.03, 0.08, 0.16, 0.27, 0.4, 0.5, 0.6, 0.73, 0.84, 0.92, 0.97, 1.0)
    for share in ends:
        y = -0.36 + 0.72 * share
        near = min(share, 1.0 - share)
        full = min(1.0, near / 0.27) ** 0.5
        wide, high = 0.178 + 0.036 * full, 0.012 + 0.094 * full
        row = []
        for k in range(around):
            a = 2 * math.pi * k / around
            c, s = math.cos(a), math.sin(a)
            x = wide * math.copysign(abs(c) ** 0.78, c)
            fold = 0.006 * full * math.sin(5 * a + 9 * share) + 0.005 * math.sin(17 * share + 2 * a)
            z = high * math.copysign(abs(s) ** 0.8, s) * (1.0 + 0.05 * math.sin(7 * share))
            row.append((x + fold, y, max(0.0, 0.108 + z + fold)))
        rows.append(row)
    cloth = [loft(rows)]
    for x in (-1, 1):
        for y in (-1, 1):
            ear = [(0.0, -0.03), (0.034, -0.024), (0.042, 0.004), (0.03, 0.022), (0.0, 0.014)]
            tuft = prism(ear, 0.018, "Z", 0.004, 1)
            cloth.append(
                move(
                    tuft,
                    matrix=Matrix.Translation((x * 0.165, y * 0.352, 0.1))
                    @ Matrix.Rotation(math.radians(0 if x > 0 else 180), 4, "Z")
                    @ Matrix.Rotation(math.radians(18 * x * y), 4, "Z"),
                )
            )
    twine = [(-0.17 + 0.34 * k / 16, -0.352, 0.109 + 0.006 * (-1) ** k) for k in range(17)]
    mesh(owner, "Canvas", join(*cloth), 70.0)
    mesh(owner, "Hemp", tube(twine, 0.0028, 5), 60.0)
    return owner


def lump(chance, size, points=11):
    """A piece of coal: the hull of points on a ball, so that it splits along flat faces."""
    made = bmesh.new()
    for _ in range(points):
        way = Vector([chance.gauss(0, 1) for _ in range(3)]).normalized()
        made.verts.new(way * size * chance.uniform(0.82, 1.1))
    bmesh.ops.convex_hull(made, input=made.verts)
    loose = [vert for vert in made.verts if not vert.link_faces]
    bmesh.ops.delete(made, geom=loose, context="VERTS")
    return made


def coal_heap(at):
    """Coal as it lies when it is shot: highest at the bulkhead, its lumps rolled to its foot."""
    owner = part("coal_heap", at)
    chance = random.Random(12)
    half, deep, high = 1.0, 1.1, 0.7

    def lies(x, y):
        side = max(0.0, 1.0 - abs(x / 0.93) ** 2.4)
        out = max(0.0, 1.0 + y / 1.0)
        roll = 1.0 + 0.11 * math.sin(4.3 * x + 1.2) + 0.07 * math.sin(8.7 * x + 6.1 * y)
        return min(0.93 * high, high * 0.8 * side**0.75 * out**0.9 * roll)

    # The small coal under the lumps, no smoother than they are; none where the heap has run out.
    bed, verts = bmesh.new(), {}
    across, out = 40, 22
    for i in range(across + 1):
        for j in range(out + 1):
            edge = i in (0, across) or j in (0, out)
            sway = 0.0 if edge else 0.02
            x = -half + 2 * half * i / across + chance.uniform(-sway, sway)
            y = -deep * j / out + chance.uniform(-sway, sway)
            z = 0.0 if i in (0, across) or j == out else lies(x, y) + chance.uniform(-0.03, 0.03)
            verts[i, j] = bed.verts.new((x, y, max(0.0, z)))
    for i in range(across):
        for j in range(out):
            a, b, c, d = (verts[at] for at in ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)))
            for face in ((a, b, c), (a, c, d)):
                if max(vert.co.z for vert in face) > 0.012:
                    bed.faces.new(face)
    alone = [vert for vert in bed.verts if not vert.link_faces]
    bmesh.ops.delete(bed, geom=alone, context="VERTS")
    lumps, taken = [], []
    for _ in range(5200):
        # Small coal stays up the slope; the big lumps roll down it.
        y = -deep * chance.random() ** 0.8
        size = 0.028 + 0.066 * chance.random() ** 1.7 * (0.5 - 0.65 * y / deep)
        x = chance.uniform(-half + size, half - size)
        y = max(-deep + size, min(-size, y))
        if any(math.hypot(x - a, y - b) < 0.66 * (size + c) for a, b, c in taken):
            continue
        taken.append((x, y, size))
        if lies(x, y) < 0.012 and chance.random() < 0.7:
            continue
        lumps.append(move(lump(chance, size), (x, y, lies(x, y) + size * 0.35)))
    for piece in lumps:
        for vert in piece.verts:
            vert.co.x = max(-half, min(half, vert.co.x))
            vert.co.y = max(-deep, min(0.0, vert.co.y))
            vert.co.z = max(0.0, min(high, vert.co.z))
    mesh(owner, "Coal", join(bed, *lumps), 15.0)
    return owner


def towel_rail(at):
    owner = part("towel_rail", at)
    bright, linen = [], []
    for x in (-0.29, 0.29):
        bright.append(move(cylinder(0.022, 0.008, 18, "-Y", 0.002), (x, 0.0, 0.58)))
        bright.append(tube([(x, 0.0, 0.58), (x, -0.062, 0.58)], 0.0085, 10))
    bright.append(tube([(-0.31, -0.062, 0.58), (0.31, -0.062, 0.58)], 0.0095, 12))
    linen.append(draped(-0.25, -0.02, -0.062, 0.58, 0.52, 0.4, 1))
    linen.append(draped(0.03, 0.25, -0.062, 0.58, 0.46, 0.36, 5))
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Linen", join(*linen), 70.0)
    return owner


def tool_board(at):
    owner = part("tool_board", at)
    deal, wood, bright, iron = [], [], [], []
    deal.append(boards(-0.5, 0.5, -0.016, 0.0, 0.0, 0.7, 1))
    for z in (0.0, 0.67):
        deal.append(slab(-0.5, 0.5, -0.026, -0.014, z, z + 0.03, 0.003))
    # Two hand saws hung by their handles, teeth down.
    for x, y in ((-0.33, -0.024), (-0.2, -0.032)):
        blade = [(x - 0.075, 0.08), (x - 0.03, 0.08), (x + 0.045, 0.5), (x - 0.06, 0.5)]
        bright.append(move(prism(blade, 0.002, "-Y"), (0.0, y, 0.0)))
        wood.append(
            move(
                prism(rounded(x - 0.07, 0.49, x + 0.055, 0.6, 0.03), 0.02, "-Y", 0.005, 1),
                (0.0, y, 0.0),
            )
        )
        iron.append(tube([(x, 0.0, 0.62), (x, -0.05, 0.62)], 0.005, 6))
    # A brace and its bit.
    crank = [
        (-0.05, -0.035, 0.62),
        (-0.05, -0.035, 0.5),
        (0.01, -0.035, 0.47),
        (0.01, -0.035, 0.36),
        (-0.05, -0.035, 0.33),
        (-0.05, -0.035, 0.24),
    ]
    bright.append(tube(crank, 0.007, 8))
    wood.append(
        move(
            turned([(0.012, 0.0), (0.03, 0.012), (0.026, 0.03), (0.0, 0.036)], 14),
            (-0.05, -0.035, 0.615),
        )
    )
    wood.append(
        move(
            turned([(0.01, 0.0), (0.016, 0.02), (0.016, 0.06), (0.01, 0.08)], 12),
            (0.01, -0.035, 0.375),
        )
    )
    bright.append(tube([(-0.05, -0.035, 0.24), (-0.05, -0.035, 0.1)], 0.005, 7))
    # Hammers and mallets head up in a rack, then chisels in theirs.
    for z in (0.46, 0.2):
        deal.append(slab(0.08, 0.48, -0.05, -0.014, z, z + 0.02, 0.003))
    for x in (0.13, 0.23, 0.33, 0.43):
        wood.append(tube([(x, -0.034, 0.32), (x, -0.034, 0.55)], 0.0095, 8))
        iron.append(slab(x - 0.045, x + 0.04, -0.047, -0.021, 0.53, 0.558, 0.005))
        iron.append(move(cylinder(0.015, 0.02, 12, "-X", 0.003), (x - 0.038, -0.034, 0.544)))
    for k in range(6):
        x = 0.11 + 0.066 * k
        bright.append(
            slab(x - 0.008 - 0.001 * k, x + 0.008 + 0.001 * k, -0.036, -0.031, 0.06, 0.2, 0.0005)
        )
        wood.append(
            move(
                turned(
                    [(0.008, 0.0), (0.013, 0.02), (0.011, 0.055), (0.015, 0.095), (0.009, 0.108)],
                    10,
                ),
                (x, -0.034, 0.222),
            )
        )
    mesh(owner, "Tread", join(*deal), 40.0)
    mesh(owner, "Wood", join(*wood), 40.0)
    mesh(owner, "Bright", join(*bright), 40.0)
    mesh(owner, "Iron", join(*iron), 40.0)
    return owner


PARTS = (
    store_rack,
    rack_tins,
    rack_loaves,
    rack_bottles,
    rack_lamps,
    rack_paint,
    bar_counter,
    bar_pumps,
    coat_rack,
    wardrobe,
    work_bench,
    scullery_sink,
    printing_press,
    type_cabinet,
    dynamo_set,
    drying_horse,
    laundry_hamper,
    ash_hoist,
    knife_cleaner,
    iron_safe,
    butcher_block,
    photo_bench,
    crew_bunk,
    goods_sack,
    coal_heap,
    towel_rail,
    tool_board,
)


def build():
    clear()
    for index, make in enumerate(PARTS):
        make((index * SPACING, 0.0, 0.0))
    stage()
    print("workrooms: triangles", triangles())


build()
save("workrooms")
