#!/usr/bin/env python3
"""Draw the wall panelling, floors and plaster ceilings of a liner's rooms into
assets/textures/SET/ (ADR 0402), after photographs of the Olympic's, the Titanic's sister.

    python tools/make_linings.py              # every set of SETS
    python tools/make_linings.py panels_oak   # some
    python tools/make_linings.py --list       # the sets it draws, one a line

Nothing is taken from a photograph: each set is drawn here from what they show. A relief (a
panel's moulding, a plaster rib) is a height in metres, and its normals and the shade in its
hollows are worked out from that; a floor's pattern is drawn in its colours. The wood's figure
is the packed oak's (tools/pack_textures.py), each board cut from a place of its own. For each
set this writes, as tools/pack_textures.py does,

    base_color.jpg  base colour, sRGB
    normal.jpg      tangent-space normal, OpenGL (+Y), glTF's convention
    orm.png         R occlusion, G roughness, B metallic

A wall set stands on its floor and fits its room (`ShipPaint::lay`): BAYS panels across its
TILE metres. Deterministic: the same script draws the same pictures. Needs Pillow and numpy.
"""

import argparse
import math
import os

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, ".."))

# Drawn this many times larger, then reduced: a floor's edges are smooth.
OVER = 2

# A wall's tile, square, in metres, and its panels across it (game/client/src/paints.rs).
TILE, BAYS = 3.2, 4
BAY = TILE / BAYS
STILE = 0.06

MAHOGANY, PEARL = np.array([0.46, 0.235, 0.15]), np.array([0.80, 0.76, 0.66])


def smooth(t):
    t = np.clip(t, 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def share(d, a, b):
    return np.clip((d - a) / (b - a), 0.0, 1.0)


def dome(t, middle, half):
    """A bead's round section, 1 at its middle."""
    return np.sqrt(np.clip(1.0 - ((t - middle) / half) ** 2, 0.0, 1.0))


def noise(size, cells, rng):
    """A soft noise about 0 that meets itself over the picture's edges."""
    made = np.pad(rng.random((cells, cells)), 2, mode="wrap")
    wide = round(size * (cells + 4) / cells)
    large = Image.fromarray((made * 255).astype("uint8")).resize((wide, wide), Image.BICUBIC)
    edge = (wide - size) // 2
    return np.asarray(large, float)[edge : edge + size, edge : edge + size] / 255.0 - 0.5


def blurred(field, radius):
    """Two box blurs one after the other, over the picture's edges."""
    reach = max(1, round(radius))
    for axis in (0, 1, 0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (reach + 1, reach)
        run = np.cumsum(np.pad(field, pad, mode="wrap"), axis=axis)
        far = np.take(run, np.arange(2 * reach + 1, run.shape[axis]), axis=axis)
        near = np.take(run, np.arange(0, run.shape[axis] - 2 * reach - 1), axis=axis)
        field = (far - near) / (2 * reach + 1)
    return field


def normals(height, metres):
    """Of a height in metres over a picture that wide, its first row the top."""
    px = metres / height.shape[1]
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * px)
    dy = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2 * px)
    n = np.dstack([-dx, -dy, np.ones_like(dx)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return Image.fromarray(((n * 0.5 + 0.5) * 255 + 0.5).astype("uint8"))


def hollows(height, metres):
    """The light left in a relief's hollows, 1 in the open."""
    px = metres / height.shape[1]
    near = np.clip((blurred(height, 0.007 / px) - height) / 0.006, 0, 1)
    far = np.clip((blurred(height, 0.022 / px) - height) / 0.010, 0, 1)
    return np.clip(1.0 - 0.5 * near - 0.35 * far, 0.25, 1.0)


# ------------------------------------------------------------------ walls


class Wall:
    """A panelled wall from its floor up: a skirting, a dado, a rail, tall panels, a carved band."""

    def __init__(self, size=2048):
        self.size = size
        px = TILE / size
        x = (np.arange(size) + 0.5) * px
        self.x, self.y = np.meshgrid(x, TILE - x)
        self.bx = np.mod(self.x, BAY)
        self.height = np.zeros((size, size))
        # The board each point is of, and whether its grain runs along the wall.
        self.board = np.zeros((size, size), int)
        self.along = np.zeros((size, size), bool)
        self.stiles()
        self.panel(0.235, 0.80, 0.008, True, 10)
        self.panel(1.01, 2.16, 0.011, False, 20)
        self.panel(2.44, 2.94, 0.008, False, 30)
        self.run(0.0, 0.165, self.skirting)
        self.run(0.862, 0.948, self.rail)
        self.run(2.225, 2.345, self.band)
        rng = np.random.default_rng(1912)
        self.height += noise(size, 48, rng) * 0.0005

    def stiles(self):
        bay = (self.x // BAY).astype(int)
        between = (self.bx > STILE) & (self.bx < BAY - STILE)
        stile = np.mod(np.floor((self.x + STILE) / BAY).astype(int), BAYS)
        self.board = np.where(between, 50 + bay, stile)
        self.along = between.copy()
        # A hairline where a rail meets a stile.
        joint = np.minimum(np.abs(self.bx - STILE), np.abs(self.bx - (BAY - STILE)))
        self.height -= 0.0007 * (joint < 0.0012)

    def panel(self, low, high, sink, fielded, number):
        """A panel in a moulding that stands proud of the frame round it."""
        d = np.minimum(
            np.minimum(self.bx - STILE, BAY - STILE - self.bx),
            np.minimum(self.y - low, high - self.y),
        )
        moulding = 0.0075 * dome(d, 0.004, 0.012) + 0.0045 * dome(d, 0.022, 0.007)
        fall = sink * smooth(share(d, 0.012, 0.034))
        bed = 0.0
        if fielded:
            bed = (sink - 0.002) * share(d, 0.050, 0.095) + 0.002 * (d > 0.095)
        else:
            # A flat panel, a thin bead run round inside it.
            bed = 0.0028 * dome(d, 0.085, 0.006)
        inner = d > -0.008
        self.height = np.where(inner, moulding - fall + bed, self.height)
        bay = (self.x // BAY).astype(int)
        self.board = np.where(d > 0.03, number + bay, self.board)
        self.along = np.where(d > 0.03, False, self.along)

    def run(self, low, high, section):
        row = (self.y >= low) & (self.y < high)
        self.height = np.where(row, section((self.y - low) / (high - low)), self.height)
        self.board = np.where(row, 90 + int(low * 10), self.board)
        self.along = np.where(row, True, self.along)

    def skirting(self, t):
        return 0.017 * np.where(
            t < 0.78, 1.0, np.sqrt(np.clip(1.0 - share(t, 0.78, 1.0) ** 2, 0, 1))
        )

    def rail(self, t):
        cap = 0.024 * dome(t, 0.81, 0.19)
        hollow = 0.004 + 0.013 * smooth(share(t, 0.2, 0.62))
        bead = 0.008 * dome(t, 0.1, 0.1)
        return np.where(t > 0.62, np.maximum(cap, 0.005), np.where(t > 0.2, hollow, bead))

    def band(self, t):
        """Egg and dart between two beads."""
        pitch = BAY / 16
        u = np.mod(self.x, pitch) / pitch - 0.5
        v = (t - 0.5) / 0.32
        egg = np.sqrt(np.clip(1 - (u / 0.30) ** 2 - (v * 0.95) ** 2, 0, 1)) * 0.011
        shell = np.exp(-(((np.sqrt((u / 0.40) ** 2 + (v * 0.8) ** 2) - 1.0) / 0.12) ** 2)) * 0.006
        dart = np.exp(-(((np.abs(u) - 0.5) / 0.05) ** 2)) * np.clip(1 - np.abs(v), 0, 1) * 0.008
        carved = np.maximum(np.maximum(egg, shell), dart) + 0.002
        return (
            np.where(np.abs(v) < 1.15, carved, 0)
            + 0.007 * dome(t, 0.08, 0.08)
            + 0.010 * dome(t, 0.92, 0.08)
        )

    def grain(self):
        """The packed oak's figure, up a stile and a panel and along a rail."""
        scan = Image.open(
            os.path.join(REPO, "assets", "textures", "oak", "base_color.jpg")
        ).convert("L")
        scan = np.asarray(scan, float) / 255.0
        scan /= scan.mean()
        edge = scan.shape[0]
        metre = edge / 1.2
        figure = np.ones((self.size, self.size))
        for board in np.unique(self.board):
            at = self.board == board
            rng = np.random.default_rng(int(board) * 7 + 3)
            aside, down = rng.integers(0, edge, 2)
            across = np.where(self.along[at], self.y[at], self.x[at]) * metre
            up = np.where(self.along[at], self.x[at], self.y[at]) * metre
            cut = scan[(up.astype(int) + down) % edge, (across.astype(int) + aside) % edge]
            figure[at] = cut * (1.0 + rng.normal(0, 0.04))
        return figure


def panels(kind):
    wall = Wall()
    light = hollows(wall.height, TILE)
    if kind == "white":
        shade = 0.93 * (0.60 + 0.40 * light)
        base = np.dstack([shade] * 3)
        rough = np.full_like(shade, 0.42) + (1 - light) * 0.25
    else:
        figure = wall.grain()
        shade = np.clip(0.80 * figure * (0.50 + 0.50 * light), 0, 1)
        base = np.dstack([shade] * 3)
        rough = 0.36 + (1 - light) * 0.30 + (1 - np.clip(figure, 0, 1)) * 0.25
        if kind == "inlaid":
            # In its own colours, not a tint's, or the pearl would take the wood's.
            pearl = inlay(wall)[..., None]
            base = base * MAHOGANY * (1 - pearl) + PEARL * pearl
            rough = rough * (1 - pearl[..., 0]) + 0.22 * pearl[..., 0]
    return base, normals(wall.height, TILE), light, rough


def leaf(x, y, angle, long, wide, curl):
    """A leaf's outline from its foot: it bends by `curl` radians and ends in a point."""
    steps = 18
    left, right = [], []
    for k in range(steps + 1):
        s = k / steps
        a = angle + curl * s * s
        half = wide * 0.5 * math.sin(math.pi * s**0.75) ** 0.8 if 0 < k < steps else 0.0
        left.append((x - half * math.sin(a), y + half * math.cos(a)))
        right.append((x + half * math.sin(a), y - half * math.cos(a)))
        x += long / steps * math.cos(a)
        y += long / steps * math.sin(a)
    return left + right[::-1]


def mirrored(x, y, angle, long, wide, curl):
    """A leaf and its fellow across the upright."""
    return leaf(x, y, angle, long, wide, curl), leaf(-x, y, math.pi - angle, long, wide, -curl)


def inlay(wall):
    """Mother-of-pearl up every stile and along the frieze: leaves off a stem (the smoking room's)."""
    size = wall.size * OVER
    metre = size / TILE
    im = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(im)

    def put(points, x, y, turned=False):
        """Metres about (x, y), y up; `turned` runs the ornament along the wall."""
        for over in (-TILE, 0, TILE):
            at = [
                (
                    (x + over + (v if turned else u)) * metre,
                    (TILE - y - (u if turned else v)) * metre,
                )
                for u, v in points
            ]
            if max(p[0] for p in at) > 0 and min(p[0] for p in at) < size:
                draw.polygon(at, fill=255)

    def stem(x, y, long, turned=False):
        joints = max(1, round(long / 0.105))
        step = long / joints
        half = 0.0014
        put([(-half, 0), (half, 0), (half, long), (-half, long)], x, y, turned)
        for n in range(joints):
            foot = n * step
            leaves = (
                (0.0, foot, 0.62, 0.062, 0.0135, 2.9),
                (0.0, foot + step * 0.30, 0.95, 0.046, 0.0100, 1.7),
                (0.0, foot + step * 0.62, 1.10, 0.028, 0.0085, -0.9),
            )
            for one in leaves:
                for points in mirrored(*one):
                    put(points, x, y, turned)
            put(
                [
                    (0, foot + step - 0.012),
                    (0.006, foot + step),
                    (0, foot + step + 0.012),
                    (-0.006, foot + step),
                ],
                x,
                y,
                turned,
            )

    for bay in range(BAYS):
        stem(bay * BAY, 1.045, 1.09)
        stem(bay * BAY + 0.09, 2.40, BAY - 0.18, True)
    marks = np.asarray(im.resize((wall.size, wall.size), Image.LANCZOS), float) / 255.0
    return marks * 0.88


def timbered():
    """Dark posts, rails and braces, white plaster between them: a private promenade's walls."""
    size = 2048
    at = (np.arange(size) + 0.5) * TILE / size
    x, y = np.meshgrid(at, TILE - at)
    bay = (x // BAY).astype(int)
    bx = np.mod(x, BAY)
    post = 0.07 - np.minimum(bx, BAY - bx)
    level = np.maximum.reduce([0.17 - y, 0.065 - np.abs(y - 0.995), 0.075 - np.abs(y - 2.225)])
    # A straight brace under the rail, leaning the other way in the next bay; an arch over it.
    slope = np.array([BAY, 0.80]) / math.hypot(BAY, 0.80)
    lean = np.where(bay % 2 == 0, bx, BAY - bx)
    brace = np.where(y < 0.95, 0.05 - np.abs(slope[0] * (y - 0.15) - slope[1] * lean), -1.0)
    arch = np.hypot((bx - BAY / 2) / 0.33, (y - 1.62) / 0.53)
    arch = 0.038 * smooth(share(y, 1.60, 1.76)) - np.abs(arch - 1.0) * 0.40
    arch = np.where((y > 1.62) & (y < 2.2), arch, -1.0)
    rng = np.random.default_rng(1540)
    wander = noise(size, 26, rng) * 0.012
    wood = np.maximum.reduce([post, level, brace, arch]) + wander
    proud = smooth(share(wood, 0.0, 0.007))
    height = 0.016 * proud + noise(size, 60, rng) * (0.0016 + 0.0012 * proud)
    scan = Image.open(os.path.join(REPO, "assets", "textures", "oak", "base_color.jpg")).convert(
        "L"
    )
    scan = np.asarray(scan, float) / 255.0
    scan /= scan.mean()
    metre = scan.shape[0] / 1.2
    flat = (level > post) | (brace > np.maximum(post, level))
    across, up = np.where(flat, y, x) * metre, np.where(flat, x, y) * metre
    figure = scan[up.astype(int) % scan.shape[0], (across + bay * 210).astype(int) % scan.shape[0]]
    for joint in (0.97, 1.02, 2.20, 2.25):
        peg = np.hypot(np.minimum(bx, BAY - bx) - 0.022, y - joint)
        height += 0.003 * np.sqrt(np.clip(1 - (peg / 0.010) ** 2, 0, 1))
    light = hollows(height, TILE)
    oak = np.array([0.27, 0.185, 0.125]) * (figure**1.6)[..., None]
    white = np.array([0.90, 0.87, 0.79]) * (1.0 + noise(size, 30, rng) * 0.05)[..., None]
    base = (oak * proud[..., None] + white * (1 - proud[..., None])) * (0.55 + 0.45 * light)[
        ..., None
    ]
    rough = 0.62 * proud + 0.78 * (1 - proud)
    return np.clip(base, 0, 1), normals(height, TILE), light, rough


# ------------------------------------------------------------------ floors


def canvas(size, colour):
    im = Image.new("RGB", (size * OVER, size * OVER), colour)
    return im, ImageDraw.Draw(im)


def shrink(im):
    return im.resize((im.width // OVER, im.height // OVER), Image.LANCZOS)


def around(x, y, *spokes):
    """Points about a middle, each an angle and a reach."""
    return [(x + r * math.cos(a), y + r * math.sin(a)) for a, r in spokes]


def diamond(draw, x, y, r, colour):
    draw.polygon([(x - r, y), (x, y - r), (x + r, y), (x, y + r)], fill=colour)


def square(draw, x, y, r, colour):
    draw.rectangle([x - r, y - r, x + r, y + r], fill=colour)


def linoleum(im, seed, tiles, metres):
    """Its colours run through with flecks, its joints and its polish."""
    base = np.asarray(shrink(im), float) / 255.0
    size = base.shape[0]
    rng = np.random.default_rng(seed)
    swirl = noise(size, 16, rng) * 0.5 + noise(size, 64, rng) * 0.3 + noise(size, 200, rng) * 0.3
    fine = rng.random((size, size)) - 0.5
    base = np.clip(base * (1.0 + swirl * 0.13 + fine * 0.03)[..., None], 0, 1)
    height = noise(size, 90, rng) * 0.0004
    if tiles:
        at = (np.arange(size) + 0.5) / size * tiles % 1.0
        off = np.minimum(at, 1 - at) * metres / tiles
        joint = np.minimum(*np.meshgrid(off, off))
        height -= 0.0006 * (joint < metres / size)
        base *= (1.0 - 0.18 * (joint < metres / size))[..., None]
    rough = 0.34 + swirl * 0.10 + fine * 0.03
    return base, normals(height, metres), np.ones((size, size)), rough


CREAM, DARK, BROWN = (222, 209, 180), (56, 49, 45), (122, 86, 60)


def lino_hall():
    """The grand staircase's: cream ruled off in dark lines, a star of darts where they cross."""
    size, metres = 2048, 2.4
    metre = size * OVER / metres
    im, draw = canvas(size, CREAM)
    pitch = 1.2 * metre
    for n in range(3):
        at = n * pitch
        for off, wide, colour in (
            (0.0, 0.046, DARK),
            (0.058, 0.009, BROWN),
            (-0.058, 0.009, BROWN),
        ):
            a, b = at + (off - wide / 2) * metre, at + (off + wide / 2) * metre
            draw.rectangle([a, 0, b, im.height], fill=colour)
            draw.rectangle([0, a, im.width, b], fill=colour)
    for i in range(3):
        for j in range(3):
            x, y = i * pitch, j * pitch
            eighth = math.pi / 4
            r = 0.165 * metre
            draw.polygon(
                around(x, y, *((eighth / 2 + k * eighth, r) for k in range(8))), fill=CREAM
            )
            for k in range(8):
                a = k * eighth
                tip = (a, (0.215 if k % 2 == 0 else 0.150) * metre)
                draw.polygon([(x, y), *around(x, y, (a - 0.45, 0.058 * metre), tip)], fill=DARK)
                paler = BROWN if k % 2 == 0 else CREAM
                draw.polygon([(x, y), *around(x, y, (a + 0.45, 0.058 * metre), tip)], fill=paler)
    for i in range(2):
        for j in range(2):
            x, y = (i + 0.5) * pitch, (j + 0.5) * pitch
            for k in range(4):
                a = math.pi / 4 + k * math.pi / 2
                dart = around(
                    x, y, (a - 0.8, 0.034 * metre), (a, 0.1 * metre), (a + 0.8, 0.034 * metre)
                )
                draw.polygon([(x, y), *dart], fill=BROWN)
    return linoleum(im, 1, 0, metres)


def cross(draw, x, y, arm, half, colour, flare):
    for k in range(4):
        c, s = [(1, 0), (0, 1), (-1, 0), (0, -1)][k]
        points = [(0, -half), (arm, -half - flare), (arm, half + flare), (0, half)]
        draw.polygon([(x + u * c - v * s, y + u * s + v * c) for u, v in points], fill=colour)


def lino_smoking():
    """The smoking room's: framed squares, a cross in every other, a cut-cornered one between."""
    size, metres = 1024, 0.96
    ground, light, red, blue = (128, 58, 42), (196, 172, 128), (90, 36, 30), (46, 56, 70)
    im, draw = canvas(size, light)
    half = im.width / 4
    for i in range(2):
        for j in range(2):
            x, y = (2 * i + 1) * half, (2 * j + 1) * half
            if (i + j) % 2 == 0:
                for r, colour in ((0.93, ground), (0.72, light), (0.64, blue)):
                    square(draw, x, y, half * r, colour)
                cross(draw, x, y, half * 0.60, half * 0.15, light, half * 0.12)
                square(draw, x, y, half * 0.12, red)
            else:
                for r, colour in ((0.93, light), (0.86, blue), (0.62, ground)):
                    square(draw, x, y, half * r, colour)
                diamond(draw, x, y, half * 0.60, light)
                diamond(draw, x, y, half * 0.42, red)
                cross(draw, x, y, half * 0.20, half * 0.05, light, half * 0.03)
    return linoleum(im, 2, 2, metres)


def lino_second():
    """The second class's: diamonds in a double line, a cross of five squares in each."""
    size, metres = 1024, 0.72
    ground, line, light = (84, 44, 35), (178, 152, 110), (146, 100, 64)
    im, draw = canvas(size, ground)
    half = im.width / 4
    for i in range(-1, 6):
        for j in range(-1, 6):
            if (i + j) % 2:
                continue
            x, y = i * half, j * half
            for r, colour in ((0.94, line), (0.82, ground), (0.74, light), (0.60, ground)):
                diamond(draw, x, y, r * half, colour)
            s = half * 0.115
            for dx, dy in ((0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)):
                square(draw, x + dx * s, y + dy * s, s, line)
    return linoleum(im, 3, 0, metres)


def lino_saloon():
    """The dining saloon's: an eight-pointed star in an octagon, small diamonds between."""
    size, metres = 1024, 0.9
    metre = size * OVER / metres
    blue, gold, red, cream = (42, 56, 78), (186, 150, 92), (108, 38, 35), (206, 190, 152)
    im, draw = canvas(size, cream)
    c = im.width / 2
    eighth = math.pi / 4

    def octagon(r, turn, colour):
        draw.polygon(around(c, c, *((turn + k * eighth, r * metre) for k in range(8))), fill=colour)

    for r, colour in ((0.480, gold), (0.462, blue), (0.350, gold), (0.336, cream)):
        octagon(r, eighth / 2, colour)
    for k in range(8):
        a = k * eighth
        draw.polygon([(c, c), *around(c, c, (a - 0.39, 0.13 * metre), (a, 0.33 * metre))], fill=red)
        draw.polygon(
            [(c, c), *around(c, c, (a + 0.39, 0.13 * metre), (a, 0.33 * metre))], fill=blue
        )
        [(x, y)] = around(c, c, (a + eighth / 2, 0.405 * metre))
        diamond(draw, x, y, 0.026 * metre, gold)
    octagon(0.075, 0, gold)
    octagon(0.052, 0, blue)
    for x in (0, im.width):
        for y in (0, im.height):
            for r, colour in ((0.185, gold), (0.168, red), (0.095, cream), (0.078, blue)):
                diamond(draw, x, y, r * metre, colour)
    return linoleum(im, 4, 2, metres)


def chequers():
    """The verandah's: squares of white and near black, a stride across."""
    size, metres = 1024, 0.8
    im, draw = canvas(size, (208, 200, 182))
    half = im.width / 2
    for x, y in ((0, 0), (half, half)):
        draw.rectangle([x, y, x + half - 1, y + half - 1], fill=(58, 55, 52))
    return linoleum(im, 8, 2, metres)


def lino_gym():
    """The gymnasium's: white, a small dark square set cornerwise where its tiles meet."""
    size, metres = 1024, 0.9
    im, draw = canvas(size, (214, 206, 188))
    half = im.width / 2
    for i in range(3):
        for j in range(3):
            diamond(draw, i * half, j * half, half * 0.15, (62, 60, 60))
    return linoleum(im, 9, 2, metres)


def woven(colours, seed):
    """A carpet's all-over leaves, close in tone, a palmette in each half-drop, tufted in rows."""
    size, metres, repeats = 1024, 1.28, 2
    ground, tone, light = colours
    im, draw = canvas(size, ground)
    unit = im.width / repeats

    def put(points, colour):
        for i in range(-1, repeats + 1):
            for j in range(-1, repeats * 2 + 1):
                x, y = (i + 0.5 * (j % 2)) * unit, j * 0.5 * unit
                draw.polygon([(x + u * unit, y - v * unit) for u, v in points], fill=colour)

    def grown(x, y, angle, long, wide, curl):
        for sign in (1, -1):
            whole = mirrored(x, y, angle, long, wide, curl)[0 if sign == 1 else 1]
            put(whole, tone)
            heart = mirrored(
                x + 0.16 * long * math.cos(angle),
                y + 0.16 * long * math.sin(angle),
                angle,
                long * 0.62,
                wide * 0.36,
                curl * 0.6,
            )[0 if sign == 1 else 1]
            put(heart, light)

    # Scrolls that carry from one palmette to the next, then the palmette on them.
    grown(0.00, -0.13, 0.15, 0.34, 0.075, 2.5)
    grown(0.02, -0.15, -0.55, 0.30, 0.062, -2.3)
    grown(0.10, -0.03, 0.75, 0.24, 0.056, -1.9)
    grown(0.24, -0.02, 1.35, 0.17, 0.045, 1.6)
    grown(0.05, 0.13, 1.15, 0.20, 0.046, -1.5)
    grown(0.20, 0.17, -0.35, 0.13, 0.036, 1.8)
    for k, long in ((3, 0.115), (2, 0.150), (1, 0.175)):
        grown(0.0, -0.05, math.pi / 2 - k * 0.42, long, 0.052, -0.25 * k)
    put(leaf(0.0, -0.05, math.pi / 2, 0.20, 0.060, 0.0), tone)
    put(leaf(0.0, -0.01, math.pi / 2, 0.13, 0.026, 0.0), light)
    for r, colour in ((0.034, light), (0.020, tone)):
        put(
            [
                (r * math.cos(k * math.pi / 8), -0.055 + r * math.sin(k * math.pi / 8))
                for k in range(16)
            ],
            colour,
        )

    base = np.asarray(shrink(im), float) / 255.0
    rng = np.random.default_rng(seed)
    tufts = rng.random((size, size)) - 0.5
    rows = np.sin(np.arange(size) * 2 * math.pi / 4)[:, None] * np.ones(size)
    worn = noise(size, 9, rng)
    base = np.clip(base * (1.0 + rows * 0.05 + tufts * 0.18 + worn * 0.10)[..., None], 0, 1)
    height = rows * 0.0004 + blurred(tufts, 1) * 0.0012
    return (
        base,
        normals(height, metres),
        np.ones((size, size)),
        np.full((size, size), 0.93) + tufts * 0.05,
    )


def carpet_lounge():
    return woven(((102, 106, 80), (124, 126, 96), (146, 140, 106)), 5)


def carpet_reception():
    return woven(((36, 30, 42), (78, 36, 40), (134, 102, 66)), 6)


# ------------------------------------------------------------------ ceilings


def ribs(d, wide, high):
    """A plaster rib along the line d = 0, a groove down it."""
    t = np.clip(1 - np.abs(d) / (wide / 2), 0, 1)
    return high * np.sqrt(np.clip(t * (2 - t), 0, 1)) - high * 0.3 * (np.abs(d) < wide * 0.14)


def plaster(kind):
    """White, in relief: a rib round each panel (`panels`), strapwork (`straps`), or none (`plain`)."""
    size, metres, pitch = (512, 1.6, 1.6) if kind == "plain" else (2048, 3.2, 1.6)
    at = (np.arange(size) + 0.5) * metres / size
    x, y = np.meshgrid(at, at)
    height = np.zeros((size, size))
    if kind == "panels":
        bx, by = np.mod(x, pitch), np.mod(y, pitch)
        bx, by = np.minimum(bx, pitch - bx), np.minimum(by, pitch - by)
        edge = np.minimum(bx, by)
        height = 0.030 * (1 - smooth(share(edge, 0.085, 0.115)))
        height += 0.012 * dome(edge, 0.128, 0.014) + 0.008 * dome(edge, 0.066, 0.010)
        height += ribs(edge - 0.235, 0.034, 0.011)
        beads = 0.5 + 0.5 * np.cos((x + y) * 2 * math.pi / 0.025)
        height += 0.004 * beads * (np.abs(edge - 0.235) < 0.008)
        # A shell of leaves in each corner.
        u, v = bx - 0.235, by - 0.235
        r, a = np.hypot(u, v), np.arctan2(v, u)
        fan = np.clip(1 - np.abs(r - 0.085) / 0.085, 0, 1) * (
            0.5 + 0.5 * np.cos((a - math.pi / 4) * 12)
        )
        height += 0.012 * np.sqrt(np.clip(fan, 0, 1)) * ((u > 0) & (v > 0))
    elif kind == "straps":
        bx, by = np.mod(x, pitch) - pitch / 2, np.mod(y, pitch) - pitch / 2
        r, a = np.hypot(bx, by), np.arctan2(by, bx)
        lobe = 0.40 + 0.13 * np.abs(np.cos(2 * a))
        height = np.maximum(height, ribs(r - lobe, 0.055, 0.018))
        height += 0.005 * (0.5 + 0.5 * np.cos(a * 72)) * (np.abs(r - lobe) < 0.012)
        frame = np.maximum(np.abs(bx), np.abs(by))
        height = np.maximum(height, ribs(frame - 0.17, 0.045, 0.016) * (r < 0.40))
        rose = np.clip(1 - r / 0.13, 0, 1) * (0.6 + 0.4 * np.cos(8 * a))
        height += 0.022 * np.sqrt(np.clip(rose, 0, 1))
        for line, other in ((bx, by), (by, bx)):
            height = np.maximum(height, ribs(line, 0.055, 0.018) * (np.abs(other) > 0.535))
        slant = (np.abs(bx) + np.abs(by) - 1.18) / math.sqrt(2)
        height = np.maximum(height, ribs(slant, 0.055, 0.018))
    rng = np.random.default_rng(7)
    height += noise(size, int(12.5 * metres), rng) * 0.0008
    light = hollows(height, metres)
    shade = 0.92 * (0.62 + 0.38 * light)
    return np.dstack([shade] * 3), normals(height, metres), light, np.full((size, size), 0.72)


SETS = {
    "panels_oak": lambda: panels("oak"),
    "panels_white": lambda: panels("white"),
    "panels_inlaid": lambda: panels("inlaid"),
    "timbered": timbered,
    "chequers": chequers,
    "lino_gym": lino_gym,
    "lino_hall": lino_hall,
    "lino_smoking": lino_smoking,
    "lino_second": lino_second,
    "lino_saloon": lino_saloon,
    "carpet_lounge": carpet_lounge,
    "carpet_reception": carpet_reception,
    "plaster_panels": lambda: plaster("panels"),
    "plaster_straps": lambda: plaster("straps"),
    "plaster_plain": lambda: plaster("plain"),
}


def picture(field):
    return Image.fromarray((np.clip(field, 0, 1) * 255 + 0.5).astype("uint8"))


def write(out, name, made):
    base, normal, light, rough = made
    folder = os.path.join(out, name)
    os.makedirs(folder, exist_ok=True)
    picture(base).save(os.path.join(folder, "base_color.jpg"), quality=92, subsampling=0)
    normal.save(os.path.join(folder, "normal.jpg"), quality=95, subsampling=0)
    # Stepped as tools/pack_textures.py steps them: they pack far smaller.
    step = lambda field: picture(field).point(lambda value: (value // 4) * 4 + 2)  # noqa: E731
    metal = Image.new("L", normal.size, 2)
    Image.merge("RGB", (step(light), step(rough), metal)).save(
        os.path.join(folder, "orm.png"), optimize=True
    )
    print("textures: %s - drawn at %d" % (name, normal.width))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default=os.path.join(REPO, "assets", "textures"))
    parser.add_argument("--list", action="store_true", help="print the set names and stop")
    parser.add_argument("only", nargs="*", help="the sets to draw; all of them when none is named")
    args = parser.parse_args()
    if args.list:
        print("\n".join(SETS))
        return
    unknown = [name for name in args.only if name not in SETS]
    if unknown:
        parser.error("no set named %s" % ", ".join(unknown))
    for name in args.only or SETS:
        write(args.out, name, SETS[name]())


if __name__ == "__main__":
    main()
