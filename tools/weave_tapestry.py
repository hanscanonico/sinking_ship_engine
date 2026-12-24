#!/usr/bin/env python3
"""Weave the tapestry of her reception room -> assets/textures/tapestry/base_color.jpg.

    python tools/weave_tapestry.py

She had an Aubusson facing the foot of the grand staircase, a hunt out of the *Chasses de Guise*. This is
one of our own drawing: a verdure of great trees with a hunt crossing its glade under a castle, in a border
of fruit and flowers. It is drawn as a weaver works, in flat dyed wools whose tones meet in hachures, each
leaf by itself. Nothing is fetched: the drawing is this file. Needs numpy and Pillow; run by hand, its
picture is in Git LFS.
"""

import math
import os
import random

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(REPO, "assets", "textures", "tapestry")

# As drawn, then as saved: twice as fine each way.
WIDE, HIGH = 4096, 2048
BORDER = 262

# Wools, sRGB, four centuries faded: each run from its shadow to its light.
LEAF = [(33, 47, 49), (47, 68, 64), (70, 92, 76), (104, 118, 80), (146, 148, 98), (178, 172, 120)]
BLUE_LEAF = [(36, 50, 60), (54, 76, 84), (82, 106, 108), (118, 138, 128), (152, 164, 142)]
FAR_LEAF = [(92, 112, 108), (112, 130, 120), (136, 150, 132), (160, 168, 142)]
BARK = [(44, 34, 30), (70, 53, 42), (102, 79, 58), (138, 110, 80), (170, 142, 106)]
GRASS = [(64, 72, 52), (86, 92, 60), (110, 112, 72), (136, 132, 86), (160, 150, 102)]
SKY = [(158, 168, 158), (178, 182, 164), (196, 194, 168), (212, 204, 174), (222, 211, 180)]
HILL = [(104, 124, 128), (124, 142, 140), (146, 158, 148)]
WATER = [(92, 116, 122), (118, 142, 144), (148, 168, 162), (184, 194, 178)]
STONE = [(112, 100, 86), (144, 130, 106), (178, 162, 130), (204, 190, 154)]
SLATE = [(66, 74, 88), (90, 102, 114), (120, 132, 138)]
STAG = [(72, 48, 34), (108, 74, 48), (146, 106, 70), (182, 146, 102)]
BAY = [(52, 32, 26), (86, 52, 36), (122, 78, 50), (158, 112, 76)]
GREY = [(98, 96, 92), (136, 132, 122), (174, 168, 150), (208, 200, 178)]
RED = [(84, 32, 32), (124, 48, 42), (160, 74, 58), (190, 112, 86)]
BLUE = [(40, 54, 76), (62, 82, 106), (94, 116, 134), (138, 154, 158)]
GOLD = [(102, 74, 38), (146, 110, 56), (184, 148, 82), (214, 184, 122)]
CREAM = [(168, 152, 118), (196, 180, 142), (218, 204, 166), (232, 222, 190)]
FLESH = [(150, 106, 82), (190, 146, 112), (214, 178, 140)]
INK = (46, 38, 38)
GROUND = [(52, 34, 34), (66, 42, 38)]

dice = random.Random(1912)
grain = np.random.default_rng(1912)
ROWS, COLUMNS = np.mgrid[0:HIGH, 0:WIDE].astype(np.float32)


def noise(across, down, octaves=3):
    """Smooth noise about nought, its first octave `across` by `down` cells over the cloth."""
    out = np.zeros((HIGH, WIDE), np.float32)
    share = 1.0
    for _ in range(octaves):
        cells = grain.uniform(-1.0, 1.0, (down, across)).astype(np.float32)
        out += share * np.asarray(Image.fromarray(cells).resize((WIDE, HIGH), Image.BICUBIC))
        across, down, share = across * 2, down * 2, share * 0.5
    return out


# A weaver shades by hachures: tongues of the next tone let into the last, all along the weft.
HACHURE = np.zeros((HIGH, WIDE), np.float32)
for _pitch, _depth in ((23.0, 0.42), (57.0, 0.34)):
    _phase = COLUMNS / _pitch + 0.35 * np.sin(ROWS / 61.0 + _pitch)
    HACHURE += _depth * (np.abs(_phase % 1.0 - 0.5) * 2.0 - 0.5)


def wool(run, light, hachure=1.0):
    """The run's tone at each point for a light of 0 to 1."""
    step = light * (len(run) - 1) + HACHURE * hachure
    return np.asarray(run, np.float32)[np.clip(np.rint(step), 0, len(run) - 1).astype(int)]


class Cloth:
    def __init__(self):
        self.image = Image.new("RGB", (WIDE, HIGH))
        self.pen = ImageDraw.Draw(self.image)

    def lay(self, colours, mask):
        """Colours of the whole cloth where a picture of the mask is over half."""
        part = Image.fromarray(np.clip(colours, 0, 255).astype(np.uint8))
        self.image.paste(part, (0, 0), mask)
        self.pen = ImageDraw.Draw(self.image)

    def shape(self, points, run, light, hachure=1.0, outline=INK, width=4):
        """A closed outline filled in a run's tones by a light over the whole cloth."""
        mask = Image.new("L", (WIDE, HIGH))
        ImageDraw.Draw(mask).polygon(points, fill=255)
        self.lay(wool(run, light, hachure), mask)
        if outline:
            self.pen.line([*points, points[0]], fill=outline, width=width, joint="curve")


def rounded(points, steps=6):
    """A closed Catmull-Rom curve through the points."""
    out = []
    count = len(points)
    for k in range(count):
        a, b, c, d = (points[(k + off) % count] for off in (-1, 0, 1, 2))
        for step in range(steps):
            t = step / steps
            out.append(
                tuple(
                    0.5
                    * (
                        2 * b[i]
                        + (c[i] - a[i]) * t
                        + (2 * a[i] - 5 * b[i] + 4 * c[i] - d[i]) * t * t
                        + (3 * b[i] - a[i] - 3 * c[i] + d[i]) * t**3
                    )
                    for i in (0, 1)
                )
            )
    return out


def leaf(pen, at, turn, long, wide, tone, vein=None, edge=None):
    """A pointed leaf from its stalk, a lighter vein down it, a darker edge under it."""
    way, side = (math.cos(turn), math.sin(turn)), (-math.sin(turn), math.cos(turn))
    halves = ((0.0, 0.0), (0.22, 0.78), (0.45, 1.0), (0.72, 0.62), (1.0, 0.0))
    ring = [(share, half) for share, half in halves]
    ring += [(share, -half) for share, half in reversed(halves[1:-1])]
    points = [
        (
            at[0] + way[0] * long * share + side[0] * wide * half,
            at[1] + way[1] * long * share + side[1] * wide * half,
        )
        for share, half in ring
    ]
    if edge:
        pen.polygon([(x + 2.5, y + 4.0) for x, y in points], fill=edge)
    pen.polygon(points, fill=tone)
    if vein:
        tip = (at[0] + way[0] * long * 0.86, at[1] + way[1] * long * 0.86)
        pen.line([at, tip], fill=vein, width=max(2, int(wide * 0.16)))


def foliage(cloth, clumps, run, size, density=1.0):
    """Clumps of leaves (x, y, rx, ry), the far ones first, each lit from the upper left."""
    for x, y, rx, ry in clumps:
        cloth.pen.ellipse((x - rx * 0.93, y - ry * 0.9, x + rx * 0.93, y + ry * 0.95), fill=run[0])
        count = int(density * 13.0 * rx * ry / size**2)
        spots = []
        for _ in range(count):
            turn, far = dice.uniform(0, 2 * math.pi), math.sqrt(dice.random())
            spots.append((far, turn))
        # The outer leaves first, their tips past the clump's edge; the lit crown last.
        spots.sort(key=lambda spot: -spot[0])
        for far, turn in spots:
            px, py = x + rx * far * math.cos(turn), y + ry * far * math.sin(turn)
            lit = 0.50 - 0.34 * far * math.cos(turn) - 0.48 * far * math.sin(turn)
            lit += dice.gauss(0.0, 0.13)
            tone = min(len(run) - 1, max(1, round(lit * (len(run) - 1))))
            way = turn + dice.gauss(0.0, 0.55)
            long = size * dice.uniform(0.8, 1.25)
            leaf(
                cloth.pen,
                (px, py),
                way,
                long,
                long * 0.27,
                run[tone],
                run[min(len(run) - 1, tone + 1)] if size > 30 else None,
                run[max(0, tone - 2)],
            )


def trunk(cloth, line, girths, light):
    """A trunk or a bough along a line of points, its girth at each."""
    left, right = [], []
    for k, (x, y) in enumerate(line):
        a, b = line[max(0, k - 1)], line[min(len(line) - 1, k + 1)]
        long = math.hypot(b[0] - a[0], b[1] - a[1]) or 1.0
        nx, ny = -(b[1] - a[1]) / long, (b[0] - a[0]) / long
        left.append((x + nx * girths[k], y + ny * girths[k]))
        right.append((x - nx * girths[k], y - ny * girths[k]))
    cloth.shape(left + right[::-1], BARK, light, 1.4)


def great_tree(cloth, foot, sign, light):
    """A framing tree: its trunk leaning in over the glade, its boughs, its crown past the border."""
    x, y = foot
    trunk(
        cloth,
        [(x, y), (x + sign * 14, y - 320), (x + sign * 64, y - 640), (x + sign * 40, y - 1000)],
        [74, 52, 46, 40],
        light,
    )
    trunk(
        cloth,
        [(x + sign * 50, y - 600), (x + sign * 220, y - 780), (x + sign * 430, y - 880)],
        [30, 23, 12],
        light,
    )
    trunk(
        cloth,
        [(x + sign * 40, y - 740), (x - sign * 120, y - 900), (x - sign * 220, y - 1000)],
        [26, 20, 12],
        light,
    )
    # Its roots, and the leaves in three depths.
    for out, long in ((-1.0, 150), (0.25, 110), (1.0, 170)):
        trunk(
            cloth,
            [(x + out * 30, y - 60), (x + out * long * 0.6, y - 6), (x + out * long, y + 26)],
            [32, 18, 5],
            light,
        )
    back = [
        (x - sign * 230, y - 1060, 230, 210),
        (x + sign * 250, y - 1130, 280, 230),
        (x + sign * 560, y - 1040, 230, 170),
        (x + sign * 20, y - 1260, 320, 220),
        (x + sign * 430, y - 1290, 300, 180),
    ]
    foliage(cloth, back, BLUE_LEAF, 46)
    front = [
        (x + sign * 760, y - 1130, 180, 110),
        (x + sign * 610, y - 1210, 210, 140),
        (x - sign * 150, y - 880, 200, 130),
        (x + sign * 200, y - 920, 190, 115),
        (x + sign * 480, y - 850, 180, 90),
        (x - sign * 40, y - 1080, 210, 150),
        (x + sign * 330, y - 1060, 200, 130),
        (x + sign * 160, y - 1240, 200, 130),
        (x - sign * 200, y - 1270, 180, 130),
    ]
    foliage(cloth, front, LEAF, 48)


def thicket(cloth, spots):
    """Bushes in the middle distance, a birch or two standing in them."""
    for x, y, size, run in spots:
        for off, high, girth in ((-0.55, 1.6, 0.045), (0.25, 1.9, 0.055)):
            foot = (x + off * size, y)
            top = (x + (off + 0.12) * size, y - high * size)
            cloth.pen.line([foot, top], fill=INK, width=max(5, int(size * girth * 2 + 4)))
            cloth.pen.line([foot, top], fill=GREY[2], width=max(3, int(size * girth * 2)))
        clumps = [
            (x - size * 0.50, y - size * 1.70, size * 0.46, size * 0.36),
            (x + size * 0.36, y - size * 1.95, size * 0.52, size * 0.40),
            (x - size * 0.10, y - size * 1.42, size * 0.50, size * 0.32),
            (x - size * 0.62, y - size * 0.30, size * 0.52, size * 0.36),
            (x + size * 0.62, y - size * 0.26, size * 0.50, size * 0.32),
            (x, y - size * 0.40, size * 0.60, size * 0.42),
        ]
        foliage(cloth, clumps, run, size * 0.17)


def far_trees(cloth, spots):
    for x, y, size in spots:
        cloth.pen.line([(x, y), (x, y - size)], fill=BARK[1], width=max(4, int(size * 0.09)))
        clumps = [
            (x - size * 0.30, y - size * 0.92, size * 0.36, size * 0.30),
            (x + size * 0.32, y - size * 0.95, size * 0.36, size * 0.30),
            (x, y - size * 1.28, size * 0.42, size * 0.36),
            (x, y - size * 0.86, size * 0.34, size * 0.24),
        ]
        foliage(cloth, clumps, FAR_LEAF, size * 0.105)


def castle(cloth, at, size, light):
    """On its hill: a keep, a gatehouse and four round towers under slate cones."""
    x, y = at

    def tower(cx, wide, high, roof):
        cloth.shape(
            [
                (cx - wide, y),
                (cx - wide, y - high),
                (cx + wide, y - high),
                (cx + wide, y),
            ],
            STONE,
            0.80 - (COLUMNS - cx + wide) / (2 * wide) * 0.75,
            0.7,
            width=4,
        )
        cloth.shape(
            [(cx - wide * 1.2, y - high), (cx, y - high - roof), (cx + wide * 1.2, y - high)],
            SLATE,
            0.85 - (COLUMNS - cx + wide) / (2 * wide) * 0.8,
            0.6,
            width=4,
        )
        for k in range(2):
            top = y - high * (0.42 + 0.30 * k)
            cloth.pen.rectangle(
                (cx - wide * 0.14, top, cx + wide * 0.14, top + size * 0.07), fill=STONE[0]
            )

    tower(x + size * 0.12, size * 0.13, size * 0.98, size * 0.46)
    cloth.shape(
        [
            (x - size * 0.62, y),
            (x - size * 0.62, y - size * 0.46),
            (x + size * 0.70, y - size * 0.46),
            (x + size * 0.70, y),
        ],
        STONE,
        0.62 + 0.10 * light,
        0.8,
        width=4,
    )
    for k in range(9):
        cx = x - size * 0.58 + k * size * 0.156
        cloth.pen.rectangle(
            (cx, y - size * 0.52, cx + size * 0.085, y - size * 0.45), fill=STONE[2]
        )
    for cx, wide, high in (
        (-0.62, 0.11, 0.62),
        (-0.18, 0.09, 0.70),
        (0.44, 0.10, 0.72),
        (0.72, 0.12, 0.60),
    ):
        tower(x + size * cx, size * wide, size * high, size * 0.34)
    gate = [
        (x - size * 0.46, y),
        (x - size * 0.46, y - size * 0.18),
        (x - size * 0.40, y - size * 0.25),
        (x - size * 0.34, y - size * 0.18),
        (x - size * 0.34, y),
    ]
    cloth.pen.polygon(gate, fill=INK)


# Beasts and men by their outlines, facing right in a box a unit long, y up from the ground.
DEER = [
    (1.00, 0.80), (0.95, 0.86), (0.88, 0.90), (0.83, 0.86), (0.77, 0.73), (0.67, 0.64),
    (0.48, 0.60), (0.28, 0.63), (0.17, 0.60), (0.13, 0.50), (0.05, 0.42), (-0.08, 0.36),
    (-0.22, 0.20), (-0.26, 0.21), (-0.24, 0.16), (-0.18, 0.15), (-0.03, 0.27), (0.13, 0.30),
    (0.27, 0.40), (0.48, 0.38), (0.65, 0.38), (0.80, 0.33), (0.95, 0.28), (1.02, 0.18),
    (1.07, 0.20), (1.01, 0.33), (0.85, 0.42), (0.80, 0.52), (0.84, 0.64), (0.90, 0.74),
    (0.96, 0.76),
]  # fmt: skip
HOUND = [
    (1.02, 0.66), (0.95, 0.73), (0.86, 0.76), (0.80, 0.70), (0.70, 0.60), (0.50, 0.57),
    (0.28, 0.60), (0.15, 0.62), (0.00, 0.74), (-0.10, 0.80), (0.02, 0.66), (0.12, 0.52),
    (0.02, 0.40), (-0.14, 0.32), (-0.26, 0.18), (-0.18, 0.18), (-0.02, 0.28), (0.18, 0.34),
    (0.32, 0.44), (0.50, 0.38), (0.66, 0.34), (0.82, 0.34), (0.98, 0.24), (1.06, 0.26),
    (0.90, 0.42), (0.78, 0.48), (0.82, 0.56), (0.92, 0.60),
]  # fmt: skip
HORSE = [
    (1.03, 0.74), (1.00, 0.82), (0.92, 0.93), (0.89, 1.00), (0.85, 0.95), (0.75, 0.88),
    (0.62, 0.73), (0.45, 0.69), (0.26, 0.74), (0.16, 0.69), (0.12, 0.57), (0.13, 0.46),
    (0.02, 0.36), (-0.07, 0.20), (-0.14, 0.10), (-0.05, 0.09), (0.04, 0.22), (0.14, 0.31),
    (0.27, 0.40), (0.45, 0.42), (0.63, 0.41), (0.76, 0.42), (0.88, 0.45), (0.90, 0.33),
    (0.86, 0.23), (0.93, 0.21), (0.98, 0.35), (0.97, 0.50), (0.85, 0.57), (0.84, 0.66),
    (0.90, 0.75), (0.97, 0.70),
]  # fmt: skip


def placed(points, at, size, hand=1.0):
    return [(at[0] + hand * x * size, at[1] - y * size) for x, y in points]


def beast(cloth, points, at, size, run, hand=1.0, legs=()):
    """A beast lit along its back, its far legs behind it in shadow."""
    under = (at[1] - ROWS) / size
    for leg in legs:
        cloth.shape(rounded(placed(leg, at, size, hand)), run, np.full_like(ROWS, 0.12), 0.4)
    light = np.clip((under - 0.30) * 2.0, 0.0, 1.0)
    cloth.shape(rounded(placed(points, at, size, hand)), run, light, 0.8, width=6)


def antlers(cloth, at, size, hand):
    for lean in (0.0, 0.07):
        stem = [(0.86 + lean, 0.88), (0.80 + lean, 1.00), (0.70 + lean, 1.10), (0.66 + lean, 1.22)]
        cloth.pen.line(placed(stem, at, size, hand), fill=INK, width=13, joint="curve")
        cloth.pen.line(placed(stem, at, size, hand), fill=CREAM[1], width=6, joint="curve")
        for root, tip in (
            ((0.80, 1.00), (0.90, 1.07)),
            ((0.75, 1.05), (0.83, 1.16)),
            ((0.70, 1.10), (0.75, 1.24)),
        ):
            tine = [(root[0] + lean, root[1]), (tip[0] + lean, tip[1])]
            cloth.pen.line(placed(tine, at, size, hand), fill=INK, width=11)
            cloth.pen.line(placed(tine, at, size, hand), fill=CREAM[1], width=5)


def rider(cloth, at, size, hand, coat, horse, horn):
    """A huntsman on a cantering horse, a plume in his hat, a horn or a spear in his hand."""
    legs = (
        [
            (0.20, 0.52),
            (0.28, 0.38),
            (0.30, 0.22),
            (0.22, 0.08),
            (0.30, 0.07),
            (0.37, 0.22),
            (0.38, 0.44),
        ],
        [
            (0.68, 0.50),
            (0.80, 0.34),
            (0.74, 0.18),
            (0.70, 0.08),
            (0.78, 0.08),
            (0.88, 0.34),
            (0.82, 0.50),
        ],
    )
    tail = [
        (0.17, 0.69),
        (0.05, 0.72),
        (-0.08, 0.60),
        (-0.16, 0.42),
        (-0.06, 0.48),
        (0.04, 0.58),
        (0.14, 0.60),
    ]
    cloth.shape(rounded(placed(tail, at, size, hand)), horse, np.full_like(ROWS, 0.25), 1.0)
    beast(cloth, HORSE, at, size, horse, hand, legs)
    mane = [(0.89, 0.98), (0.80, 0.97), (0.70, 0.88), (0.62, 0.76), (0.72, 0.80), (0.82, 0.88)]
    cloth.shape(rounded(placed(mane, at, size, hand)), horse, np.full_like(ROWS, 0.05), 0.6)
    flat = np.full_like(ROWS, 0.62)
    cover = [(0.34, 0.75), (0.62, 0.78), (0.66, 0.58), (0.60, 0.48), (0.40, 0.48), (0.33, 0.58)]
    cloth.shape(rounded(placed(cover, at, size, hand)), GOLD, flat, 1.2)
    side = (COLUMNS - at[0]) * hand / size
    light = np.clip(1.15 - (side - 0.38) * 3.4, 0.0, 1.0)
    skirt = [(0.40, 0.92), (0.58, 0.92), (0.66, 0.76), (0.60, 0.64), (0.44, 0.62), (0.34, 0.72)]
    cloth.shape(rounded(placed(skirt, at, size, hand)), coat, light, 1.0)
    thigh = [
        (0.50, 0.74),
        (0.62, 0.74),
        (0.68, 0.60),
        (0.66, 0.42),
        (0.72, 0.36),
        (0.62, 0.35),
        (0.58, 0.46),
        (0.56, 0.60),
    ]
    cloth.shape(rounded(placed(thigh, at, size, hand)), BARK, flat, 0.8)
    body = [
        (0.42, 1.14),
        (0.52, 1.18),
        (0.60, 1.12),
        (0.60, 0.98),
        (0.57, 0.88),
        (0.44, 0.88),
        (0.40, 1.00),
    ]
    cloth.shape(rounded(placed(body, at, size, hand)), coat, light, 1.0)
    face = [(0.49, 1.20), (0.50, 1.32), (0.57, 1.33), (0.60, 1.26), (0.57, 1.18)]
    cloth.shape(rounded(placed(face, at, size, hand)), FLESH, flat, 0.4, width=4)
    ruff = [(0.45, 1.17), (0.53, 1.21), (0.61, 1.17), (0.53, 1.13)]
    cloth.shape(rounded(placed(ruff, at, size, hand)), CREAM, flat, 0.4, width=4)
    hat = [
        (0.43, 1.31),
        (0.46, 1.36),
        (0.49, 1.42),
        (0.57, 1.41),
        (0.60, 1.34),
        (0.66, 1.31),
        (0.54, 1.30),
    ]
    cloth.shape(rounded(placed(hat, at, size, hand)), BLUE, flat * 0.5, 0.4, width=4)
    plume = [(0.50, 1.40), (0.42, 1.47), (0.31, 1.44), (0.26, 1.35), (0.36, 1.37), (0.45, 1.36)]
    cloth.shape(rounded(placed(plume, at, size, hand)), CREAM, flat, 0.8, width=4)
    if horn:
        arm = [
            (0.52, 1.10),
            (0.62, 1.02),
            (0.72, 1.12),
            (0.70, 1.20),
            (0.66, 1.16),
            (0.62, 1.10),
            (0.55, 1.14),
        ]
        curl = [(0.62, 1.25), (0.72, 1.17), (0.84, 1.20), (0.90, 1.32)]
        for girth, tone in ((17, INK), (10, GOLD[2])):
            cloth.pen.line(placed(curl, at, size, hand), fill=tone, width=girth, joint="curve")
    else:
        arm = [
            (0.50, 1.10),
            (0.58, 0.98),
            (0.70, 1.00),
            (0.76, 1.06),
            (0.72, 1.09),
            (0.62, 1.06),
            (0.56, 1.13),
        ]
        spear = [(0.36, 0.94), (1.24, 1.18)]
        for girth, tone in ((13, INK), (7, BARK[3])):
            cloth.pen.line(placed(spear, at, size, hand), fill=tone, width=girth)
        tip = [(1.22, 1.20), (1.38, 1.22), (1.24, 1.15)]
        cloth.pen.polygon(placed(tip, at, size, hand), fill=GREY[2], outline=INK)
    cloth.shape(rounded(placed(arm, at, size, hand)), coat, light, 0.8)


def flower(pen, at, size, run, petals=6, heart=GOLD[2]):
    """Petals about a heart, a darker ring under them."""
    x, y = at
    for shade, reach in ((run[0], 1.0), (run[2], 0.84)):
        for k in range(petals):
            turn = 2 * math.pi * k / petals + 0.3
            px, py = x + math.cos(turn) * size * 0.52, y + math.sin(turn) * size * 0.52
            r = size * 0.46 * reach
            pen.ellipse((px - r, py - r, px + r, py + r), fill=shade)
    for k in range(petals):
        turn = 2 * math.pi * k / petals + 0.3
        px, py = x + math.cos(turn) * size * 0.44, y + math.sin(turn) * size * 0.44
        r = size * 0.20
        pen.ellipse((px - r - 2, py - r - 3, px + r - 2, py + r - 3), fill=run[3])
    r = size * 0.24
    pen.ellipse((x - r, y - r, x + r, y + r), fill=INK)
    r *= 0.72
    pen.ellipse((x - r, y - r, x + r, y + r), fill=heart)


def plant(cloth, at, size, run, bloom=None):
    """A foreground plant: broad leaves arching out of one root, a flower or two over them."""
    x, y = at
    ways = [
        (-2.75, 0.8),
        (-0.40, 0.8),
        (-2.45, 1.0),
        (-0.70, 1.0),
        (-2.1, 1.05),
        (-1.05, 1.05),
        (-1.57, 1.1),
    ]
    for turn, long in ways:
        turn += dice.gauss(0.0, 0.10)
        tone = 3 if math.cos(turn) < 0 else 2
        leaf(cloth.pen, (x, y), turn, size * long, size * 0.15, run[tone], run[tone + 1], run[0])
    for k in range(0 if bloom is None else 3):
        turn = -1.57 + (k - 1) * 0.42 + dice.gauss(0.0, 0.05)
        far = size * (1.34 if k == 1 else 1.18)
        tip = (x + math.cos(turn) * far, y + math.sin(turn) * far)
        cloth.pen.line([(x, y - size * 0.2), tip], fill=run[0], width=8)
        flower(cloth.pen, tip, size * 0.17, bloom)


def field(cloth):
    """The scene, from the sky down to the plants under the hunt's feet."""
    left, right, top, foot = BORDER, WIDE - BORDER, BORDER, HIGH - BORDER
    soft = noise(9, 5)
    drift = noise(26, 7)
    down = (ROWS - top) / (foot - top)
    everywhere = Image.new("L", (WIDE, HIGH), 255)
    clouds = np.clip(0.20 + down * 1.35 + 0.42 * np.clip(drift, -0.3, 1.0), 0.0, 1.0)
    cloth.lay(wool(SKY, clouds, 1.1), everywhere)
    # Three ranges of hills, each a tone nearer.
    for tone, (base, rise, pitch) in enumerate(
        ((0.44, 0.10, 760.0), (0.485, 0.075, 520.0), (0.525, 0.05, 610.0))
    ):
        crest = top + (foot - top) * (
            base
            - rise * np.sin(COLUMNS / pitch + 1.7 * tone + 0.6)
            - 0.5 * rise * np.sin(COLUMNS / (pitch * 0.37) + tone)
        )
        mask = Image.fromarray(((ROWS > crest) * 255).astype(np.uint8))
        light = np.clip(0.95 - (ROWS - crest) / 210.0 + 0.2 * soft, 0.0, 1.0)
        runs = (HILL[::-1][:2][::-1] + [HILL[2]], HILL, FAR_LEAF)
        cloth.lay(wool(runs[tone], light), mask)
    # Far off, the sky's own light is over it.
    before = cloth.image.copy()
    castle(cloth, (WIDE * 0.555, top + (foot - top) * 0.452), 232, soft)
    cloth.image = Image.blend(before, cloth.image, 0.66)
    cloth.pen = ImageDraw.Draw(cloth.image)
    far_trees(
        cloth,
        [
            (WIDE * 0.488, top + (foot - top) * 0.470, 92),
            (WIDE * 0.512, top + (foot - top) * 0.482, 74),
            (WIDE * 0.602, top + (foot - top) * 0.476, 84),
            (WIDE * 0.628, top + (foot - top) * 0.490, 100),
        ],
    )
    # The meadow, and a river winding down it out of the hills.
    lip = top + (foot - top) * (0.555 + 0.012 * np.sin(COLUMNS / 330.0))
    mask = Image.fromarray(((ROWS > lip) * 255).astype(np.uint8))
    light = np.clip(0.98 - (ROWS - lip) / 620.0 + 0.32 * drift, 0.0, 1.0)
    cloth.lay(wool(GRASS, light, 1.3), mask)
    share = np.clip((ROWS - lip) / (foot - lip), 0.0, 1.0)
    middle = WIDE * (0.520 + 0.060 * np.sin(share * 5.6) + 0.205 * share)
    broad = 9.0 + 170.0 * share**1.3
    stream = (np.abs(COLUMNS - middle) < broad) & (ROWS > lip)
    bank = (np.abs(COLUMNS - middle) < broad + 14.0) & (ROWS > lip)
    cloth.lay(wool([BARK[1]], light), Image.fromarray((bank * 255).astype(np.uint8)))
    ripple = np.clip(0.62 + 0.45 * np.sin(ROWS / 9.0 + drift * 5.0) * share + 0.2 * soft, 0.0, 1.0)
    cloth.lay(wool(WATER, ripple, 1.2), Image.fromarray((stream * 255).astype(np.uint8)))
    ground = top + (foot - top) * 0.60
    far_trees(
        cloth,
        [
            (WIDE * 0.300, ground - 30, 150),
            (WIDE * 0.345, ground - 46, 120),
            (WIDE * 0.470, ground - 48, 130),
            (WIDE * 0.690, ground - 40, 150),
            (WIDE * 0.735, ground - 18, 190),
            (WIDE * 0.255, ground - 6, 200),
        ],
    )
    thicket(
        cloth,
        [
            (WIDE * 0.415, ground + 44, 150, FAR_LEAF),
            (WIDE * 0.770, ground + 30, 170, FAR_LEAF),
            (WIDE * 0.255, ground + 60, 190, BLUE_LEAF),
            (WIDE * 0.700, ground + 74, 150, BLUE_LEAF),
        ],
    )
    # The hunt, left to right: a huntsman blowing, hounds, the stag; another coming on behind.
    track = top + (foot - top) * 0.865
    for x, y, long in ((0.30, 0.0, 330), (0.475, 26, 250), (0.545, 4, 240), (0.655, 10, 280)):
        cloth.pen.ellipse(
            (WIDE * x - 40, track + y - 26, WIDE * x + long, track + y + 16), fill=GRASS[0]
        )
    rider(cloth, (WIDE * 0.205, track - 66), 330, 1.0, BLUE, GREY, False)
    rider(cloth, (WIDE * 0.312, track + 10), 372, 1.0, RED, BAY, True)
    far_legs = (
        [
            (0.24, 0.50),
            (0.18, 0.36),
            (0.04, 0.28),
            (-0.06, 0.12),
            (0.00, 0.11),
            (0.12, 0.25),
            (0.32, 0.40),
        ],
        [
            (0.66, 0.46),
            (0.82, 0.42),
            (0.94, 0.40),
            (1.06, 0.30),
            (1.08, 0.34),
            (0.94, 0.47),
            (0.76, 0.54),
        ],
    )
    for x, y, size, run in (
        (0.452, -34, 178, GREY),
        (0.488, 30, 206, STAG),
        (0.548, -8, 196, GREY),
    ):
        beast(cloth, HOUND, (WIDE * x, track + y), size, run, 1.0, far_legs)
    stag = (WIDE * 0.655, track - 6)
    beast(cloth, DEER, stag, 372, STAG, 1.0, far_legs)
    antlers(cloth, stag, 372, 1.0)
    for x, y in ((0.86, 0.80),):
        eye = placed([(x + 0.06, y + 0.02)], stag, 372)[0]
        cloth.pen.ellipse((eye[0] - 6, eye[1] - 5, eye[0] + 6, eye[1] + 5), fill=INK)
    light = np.clip(0.62 - (COLUMNS % 150.0) / 190.0 + 0.4 * soft, 0.0, 1.0)
    great_tree(cloth, (left + 250, foot - 60), 1, light)
    great_tree(cloth, (right - 270, foot - 40), -1, light)
    # The bank under it all: grasses, burdock, and flowers set as thick as stars.
    for _ in range(420):
        x = dice.uniform(left, right)
        y = foot - abs(dice.gauss(0.0, 0.060)) * (foot - top)
        turn = -1.57 + dice.gauss(0.0, 0.45)
        long = dice.uniform(34, 74)
        leaf(cloth.pen, (x, y), turn, long, 6.5, GRASS[dice.randrange(1, 5)], None, GRASS[0])
    blooms = (RED, CREAM, BLUE, None, GOLD, RED, None, CREAM)
    spots = [left + 60 + k * (right - left - 120) / 17 for k in range(18)]
    dice.shuffle(spots)
    for k, x in enumerate(spots):
        size = dice.uniform(96, 158)
        plant(cloth, (x, foot + 14), size, BLUE_LEAF if k % 3 == 0 else LEAF, blooms[k % 8])
    for _ in range(90):
        x = dice.uniform(left + 40, right - 40)
        y = foot - dice.uniform(30, 250)
        if track - 260 < y < track - 20 and 0.2 < x / WIDE < 0.8:
            continue
        flower(cloth.pen, (x, y), dice.uniform(9, 15), dice.choice((CREAM, RED, BLUE)), 5)


def fruit(pen, at, size, run):
    x, y = at
    pen.ellipse((x - size - 4, y - size - 4, x + size + 4, y + size + 4), fill=INK)
    for k, tone in enumerate(run):
        r = size * (1.0 - 0.21 * k)
        ox, oy = x - size * 0.09 * k, y - size * 0.10 * k
        pen.ellipse((ox - r, oy - r, ox + r, oy + r), fill=tone)


def bunch(pen, at, size):
    """Grapes, three by three down to one."""
    for row in range(4):
        for k in range(4 - row):
            spot = (at[0] + (k - (3 - row) / 2) * size * 0.86, at[1] + row * size * 0.76)
            fruit(pen, spot, size * 0.46, BLUE)


def border(cloth):
    """Fruit, flowers and leaves on a dark ground between two gold bands, a rose at each corner."""
    pen = cloth.pen
    inner = Image.new("L", (WIDE, HIGH), 255)
    ImageDraw.Draw(inner).rectangle((BORDER, BORDER, WIDE - BORDER, HIGH - BORDER), fill=0)
    cloth.lay(wool(GROUND, np.clip(0.5 + noise(40, 20), 0, 1)), inner)
    pen = cloth.pen
    band = BORDER / 2 + 4
    # The garland's own line round the cloth, a cluster every so often along it.
    line = []
    for (ax, ay), (bx, by) in (
        ((band, band), (WIDE - band, band)),
        ((WIDE - band, band), (WIDE - band, HIGH - band)),
        ((WIDE - band, HIGH - band), (band, HIGH - band)),
        ((band, HIGH - band), (band, band)),
    ):
        long = math.hypot(bx - ax, by - ay)
        count = round(long / 196)
        for k in range(1, count):
            line.append((ax + (bx - ax) * k / count, ay + (by - ay) * k / count, bx - ax, by - ay))
    for k, (x, y, dx, dy) in enumerate(line):
        along = math.atan2(dy, dx)
        for hand in (-1, 1):
            for lean, long in ((0.45, 128), (0.95, 96), (1.5, 74)):
                turn = along + hand * lean + dice.gauss(0, 0.08)
                tone = 2 + (k + (hand > 0)) % 3
                leaf(pen, (x, y), turn, long, 19, LEAF[tone], LEAF[min(5, tone + 1)], INK)
                turn += math.pi
                leaf(pen, (x, y), turn, long, 19, BLUE_LEAF[min(4, tone)], BLUE_LEAF[4], INK)
        what = k % 6
        if what == 0:
            flower(pen, (x, y), 62, RED, 7)
        elif what == 1:
            for ox, oy, run in ((-34, 12, GOLD), (34, 16, RED), (0, -28, GOLD)):
                fruit(pen, (x + ox, y + oy), 34, run)
        elif what == 2:
            flower(pen, (x, y), 58, CREAM, 6, RED[2])
        elif what == 3:
            bunch(pen, (x, y - 34), 40)
        elif what == 4:
            flower(pen, (x, y), 56, BLUE, 6)
        else:
            for ox, oy in ((-26, -14), (26, -10), (0, 26)):
                flower(pen, (x + ox, y + oy), 32, CREAM if ox else RED, 5)
    for x in (band, WIDE - band):
        for y in (band, HIGH - band):
            r = band * 0.86
            pen.ellipse((x - r, y - r, x + r, y + r), fill=GOLD[1], outline=INK, width=6)
            pen.ellipse((x - r + 16, y - r + 16, x + r - 16, y + r - 16), fill=GROUND[0])
            flower(pen, (x, y), r * 0.74, RED, 8, GOLD[2])
    for off, wide, run in ((0, 26, GOLD), (BORDER - 30, 30, GOLD)):
        for k in range(wide):
            tone = run[1 + int(2.4 * (1.0 - abs(2.0 * k / wide - 1.0)))]
            pen.rectangle((off + k, off + k, WIDE - 1 - off - k, HIGH - 1 - off - k), outline=tone)
        for edge in (off + wide, off - 4):
            if edge > 0:
                pen.rectangle((edge, edge, WIDE - 1 - edge, HIGH - 1 - edge), outline=INK, width=4)


def woven(picture):
    """At its size on the wall: a thread's own shade, a slub here and there, the wools' slow fading."""
    small = picture.resize((WIDE // 2, HIGH // 2), Image.LANCZOS)
    cloth = np.asarray(small, np.float32)
    high, wide = cloth.shape[:2]
    # A pass of weft runs some way along the cloth before the bobbin is changed.
    passes = grain.normal(0.0, 1.0, (high, wide // 24 + 1)).astype(np.float32)
    passes = np.asarray(Image.fromarray(passes).resize((wide, high), Image.NEAREST))
    warp = np.cos(np.arange(wide) * math.pi) * 0.012
    shade = 1.0 + 0.030 * passes + warp[None, :] + 0.012 * grain.normal(0, 1, (high, wide))
    faded = np.asarray(
        Image.fromarray(grain.uniform(-1, 1, (4, 7)).astype(np.float32)).resize(
            (wide, high), Image.BICUBIC
        )
    )
    cloth = cloth * shade[..., None] * (1.0 + 0.035 * faded[..., None])
    # Four centuries of daylight: the wools paler, nearer each other and to the undyed yarn's yellow.
    grey = cloth @ np.array([0.30, 0.59, 0.11], np.float32)
    cloth = grey[..., None] + (cloth - grey[..., None]) * 0.76
    cloth = 26.0 + cloth * 0.86 * np.array([1.02, 0.995, 0.93], np.float32)
    return Image.fromarray(np.clip(cloth, 0, 255).astype(np.uint8))


def main():
    os.makedirs(OUT, exist_ok=True)
    cloth = Cloth()
    field(cloth)
    border(cloth)
    picture = cloth.image.filter(ImageFilter.MedianFilter(3))
    woven(picture).save(os.path.join(OUT, "base_color.jpg"), quality=92)
    print("tapestry: woven")


if __name__ == "__main__":
    main()
