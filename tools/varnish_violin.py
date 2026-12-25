"""The band's violins and cello as varnished wood -> assets/textures/varnish/base_color.png.

    python tools/varnish_violin.py

One picture (tools/models/fiddle.py says where each part lies on it): a belly of spruce, its grain
running down it finer toward the middle, its f-holes and purfling; a back of flamed maple, the two
halves of one board opened like a book; plain maple for the ribs, the neck and the scroll; the bow's
pernambuco and the ebony of its board, its pegs and its chin rest.
"""

import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "models"))
import fiddle  # noqa: E402

OUT = os.path.join(os.path.dirname(HERE), "assets", "textures", "varnish", "base_color.png")
SIZE = 1024
# Painted this many times finer, then drawn together.
FINER = 2

rng = np.random.default_rng(1910)
LATTICE = rng.random((512, 512))


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def noise(x, y):
    """Smooth, 0 to 1, a cell to a unit."""
    left, under = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - left, y - under
    sx, sy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)

    def at(i, j):
        return LATTICE[(under + j) % 512, (left + i) % 512]

    low = at(0, 0) * (1 - sx) + at(1, 0) * sx
    high = at(0, 1) * (1 - sx) + at(1, 1) * sx
    return low * (1 - sy) + high * sy


def srgb(r, g, b):
    return np.array([r, g, b], float) / 255.0


def near(px, py, line):
    """Metres from every point to a line of (x, y, half its width): under 0 on it."""
    best = np.full(px.shape, 1e9)
    for (ax, ay, aw), (bx, by, bw) in zip(line[:-1], line[1:], strict=True):
        dx, dy = bx - ax, by - ay
        t = np.clip(((px - ax) * dx + (py - ay) * dy) / max(dx * dx + dy * dy, 1e-12), 0, 1)
        gone = np.hypot(px - ax - t * dx, py - ay - t * dy) - (aw + t * (bw - aw))
        best = np.minimum(best, gone)
    return best


def inside(x, down):
    """Metres in from its edge, under 0 outside."""
    line = [(wide, at, 0.0) for wide, at in fiddle.outline(4)]
    off = near(np.abs(x), down, line)
    downs = np.array([at for _, at, _ in line])
    wides = np.array([wide for wide, _, _ in line])
    order = np.argsort(downs, kind="stable")
    within = np.abs(x) < np.interp(down, downs[order], wides[order], left=0.0, right=0.0)
    return np.where(within, off, -off)


def laid(colour, over, how):
    return colour * (1 - how[..., None]) + over * how[..., None]


def aged(colour, x, down, edge):
    """Its varnish: thick and dark at the edges, worn thin where it was held, dirt in its corners."""
    dark = 1.0 - 0.32 * (1 - smooth(0.0, 0.026, edge)) - 0.12 * (1 - smooth(0.010, 0.060, edge))
    worn = np.exp(-(((x + 0.055) / 0.030) ** 2) - ((down - 0.055) / 0.040) ** 2)
    worn += 0.6 * np.exp(-((x / 0.030) ** 2) - ((down - 0.190) / 0.060) ** 2)
    cloudy = 0.90 + 0.20 * noise(x / 0.030 + 9, down / 0.045)
    colour = colour * (dark * cloudy)[..., None]
    return laid(colour, colour * 1.18 + 0.030, np.clip(worn, 0, 1) * 0.6)


def purfled(colour, edge):
    """Three threads let in along the edge, seen as one dark line with a pale heart."""
    line = np.abs(edge - 0.0042)
    colour = laid(colour, srgb(34, 18, 10), 1 - smooth(0.0007, 0.0012, line))
    return laid(colour, srgb(150, 96, 48), 0.5 * (1 - smooth(0.0001, 0.0004, line)))


def belly(x, down):
    across = np.abs(x) + 0.0011 * (noise(down / 0.09 + 3, x / 0.05) - 0.5)
    # Rings of 0.9 mm at the joint, 2.1 mm at the edge.
    rings = np.log1p(across / 0.066) * 0.066 / 0.0009
    late = np.mod(rings, 1.0)
    late = smooth(0.35, 0.86, late) * (1 - smooth(0.90, 1.0, late))
    late *= 0.6 + 0.5 * noise(rings * 0.9, down / 0.05)
    colour = laid(
        np.broadcast_to(srgb(190, 104, 38), (*x.shape, 3)), srgb(118, 54, 17), late * 0.75
    )
    colour = laid(colour, srgb(90, 40, 14), 0.5 * (1 - smooth(0.0, 0.0004, np.abs(x))))
    edge = inside(x, down)
    colour = purfled(aged(colour, x, down, edge), edge)
    # Rosin, blown off the strings on to it.
    dust = np.exp(-((x / 0.022) ** 2) - ((down - 0.187) / 0.020) ** 2) * noise(
        x / 0.004, down / 0.004
    )
    colour = laid(colour, srgb(205, 180, 140), 0.30 * dust)
    cut = near(np.abs(x), down, [(a, b, w / 2) for a, b, w in fiddle.smoothed(fiddle.HOLE, 6)])
    for a, b, r in fiddle.EYES:
        cut = np.minimum(cut, np.hypot(np.abs(x) - a, down - b) - r)
    # Its nicks, by which the bridge is set.
    cut = np.minimum(cut, np.hypot((np.abs(x) - 0.0382) / 1.9, down - fiddle.BRIDGE) - 0.0018)
    colour = laid(
        colour, srgb(214, 150, 82), 0.5 * (1 - smooth(0.0003, 0.0009, np.abs(cut - 0.0002)))
    )
    return laid(colour, srgb(9, 6, 5), 1 - smooth(-0.0004, 0.0003, cut))


def maple(along, across, flamed=0.8):
    """Flamed: bands of light across its grain, wandering."""
    lean = along + 0.16 * across + 0.006 * (noise(along / 0.03, across / 0.02) - 0.5)
    flame = 0.5 + 0.5 * np.sin(lean / 0.0088 * TAU + 3.0 * noise(along / 0.05 + 5, across / 0.03))
    flame = flame * (0.35 + 0.65 * noise(along / 0.045 + 21, across / 0.035 + 7))
    pores = noise(along / 0.0050, across / 0.00055)
    colour = laid(
        np.broadcast_to(srgb(148, 70, 24), (*along.shape, 3)), srgb(206, 124, 52), flame * flamed
    )
    return colour * (0.93 + 0.12 * pores)[..., None]


def back(x, down):
    edge = inside(x, down)
    colour = maple(down, np.abs(x))
    colour = laid(colour, srgb(80, 36, 14), 0.5 * (1 - smooth(0.0, 0.0004, np.abs(x))))
    return purfled(aged(colour, x, down, edge), edge)


TAU = 2 * np.pi


def main():
    fine = SIZE * FINER
    at = (np.arange(fine) + 0.5) / fine * fiddle.PICTURE
    u, v = np.meshgrid(at, at)
    # Flamed as its back is, a rib bent round looks pleated.
    picture = maple(u, v, 0.22) * 0.9
    # A neck is worn pale by the hand.
    held = smooth(fiddle.NECK - 0.012, fiddle.NECK, v)
    picture = laid(picture, picture * 1.15 + 0.03, held * 0.5)
    # Pernambuco for the bow, and ebony, that is brown only where the light rakes it.
    grain = noise(u / 0.0006, v / 0.030) * 0.6 + noise(u / 0.0017 + 40, v / 0.090) * 0.4
    strips = v < fiddle.RIBS - 0.004
    for middle, dark, light in (
        (fiddle.STICK, srgb(74, 28, 13), srgb(128, 56, 24)),
        (fiddle.EBONY, srgb(20, 16, 15), srgb(44, 34, 29)),
    ):
        here = strips & (np.abs(u - middle) <= 0.026)
        picture[here] = laid(np.broadcast_to(dark, picture.shape), light, grain)[here]
    down = v - fiddle.TOP
    for middle, painted in ((fiddle.BELLY, belly), (fiddle.BACK, back)):
        here = (np.abs(u - middle) < 0.1085) & (v < fiddle.LENGTH + 2 * fiddle.TOP)
        rows, cols = np.any(here, 1), np.any(here, 0)
        box = np.ix_(rows, cols)
        picture[box] = painted((u - middle)[box], down[box])
    # Drawn together in light, not in sRGB's numbers.
    light = np.clip(picture, 0, 1) ** 2.2
    light = light.reshape(SIZE, FINER, SIZE, FINER, 3).mean((1, 3))
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    image = Image.fromarray((light ** (1 / 2.2) * 255 + 0.5).astype(np.uint8))
    image.save(OUT, optimize=True)
    print(OUT, image.size, os.path.getsize(OUT))


if __name__ == "__main__":
    main()
