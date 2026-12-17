#!/usr/bin/env python3
"""The menus' pictures, made here from nothing but this file and the game's own ships (ADR 0177):

    python tools/menu_art.py                                      # the plates, buttons and rules
    python tools/menu_art.py --cards                              # and the ships' cards, painted
    python tools/menu_art.py --cards --exe target/play/last_one_dry.exe   # the ships sat again

A plate, a button's enamel and its rim are heights lit from high on the left, nine-sliced by the
game; the enamel, the rim and the well are grey, tinted where they are drawn. A card is a still of
the ship taken by the game (GPU; kept in target/sittings), painted over by tools/paint_pictures.py.
Needs numpy and Pillow; run by hand, its pictures are in Git LFS.
"""

import argparse
import os

import numpy as np
import paint_pictures
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "ui")
FINE = 4  # drawn this many times over, then cut down
BRASS = np.array([0.80, 0.60, 0.27])
LACQUER = np.array([0.098, 0.118, 0.152])

# ship, her length in metres, the eye in lengths of her (x, y, z), the crop's (left, top, width).
CARDS = [
    ("barque", 47, (0.22, 0.09, 0.95), (0.14, 0.12, 0.72)),
    ("ferry", 55, (0.22, 0.09, 0.80), (0.12, 0.22, 0.76)),
    ("freighter", 176, (0.22, 0.06, 0.74), (0.11, 0.23, 0.78)),
    ("steamer", 40, (0.22, 0.10, 0.85), (0.14, 0.22, 0.72)),
    ("titanic", 269, (0.22, 0.06, 0.74), (0.11, 0.22, 0.78)),
    ("trawler", 27, (0.22, 0.12, 0.90), (0.14, 0.20, 0.72)),
    ("tug", 24, (0.22, 0.13, 0.90), (0.14, 0.20, 0.72)),
]
CARD = (384, 216)


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def grid(n):
    at = (np.arange(n * FINE) + 0.5) / FINE - n / 2
    return np.meshgrid(at, at)


def boxed(x, y, half, radius):
    """Signed distance to a rounded box about the middle."""
    qx, qy = np.abs(x) - half + radius, np.abs(y) - half + radius
    return (
        np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - radius
    )


def bitten(x, y, half, bite):
    """Signed distance to a square whose corners are bitten out round, as a ticket's."""
    square = np.maximum(np.abs(x), np.abs(y)) - half
    corner = bite - np.hypot(np.abs(x) - half, np.abs(y) - half)
    return np.maximum(square, corner)


def lit(height, shine=26.0):
    """(diffuse, gleam) of a height field in pixels, lit from high on the left."""
    down, across = np.gradient(height, 1.0 / FINE)
    normal = np.stack([-across, -down, np.ones_like(height)], axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    lamp = np.array([-0.45, -0.68, 0.58])
    lamp /= np.linalg.norm(lamp)
    half = lamp + np.array([0.0, 0.0, 1.0])
    half /= np.linalg.norm(half)
    return np.clip(normal @ lamp, 0, 1), np.clip(normal @ half, 0, 1) ** shine


def band(d, middle, width):
    """A half-round moulding along a distance."""
    return np.sqrt(np.clip(1.0 - ((d - middle) / (width / 2)) ** 2, 0.0, 1.0))


def cut(rgb, alpha):
    """Cut down premultiplied, so nothing dark bleeds into an edge."""
    n = alpha.shape[0] // FINE
    solid = np.dstack([rgb * alpha[..., None], alpha])
    small = solid.reshape(n, FINE, n, FINE, 4).mean(axis=(1, 3))
    small[..., :3] /= np.maximum(small[..., 3:], 1e-6)
    return Image.fromarray(np.round(np.clip(small, 0, 1) * 255).astype(np.uint8), "RGBA")


def over(below, above, alpha):
    return below * (1 - alpha[..., None]) + above * alpha[..., None]


def plaque():
    """Lacquer in a double brass moulding, its shadow 24 px about it (nine-sliced, 88 px in)."""
    n = 256
    x, y = grid(n)
    half = n / 2 - 24
    d = bitten(x, y, half, 20)
    body = smooth(0.5, -0.5, d)
    fall = np.clip(y / half * 0.5 + 0.5, 0, 1)
    rgb = LACQUER * (1.22 - 0.5 * fall)[..., None]
    rgb = rgb * (1.0 - 0.45 * np.exp(d / 16.0) * (d < 0))[..., None]
    for middle, width, high in ((-4.0, 8.0, 4.0), (-15.5, 3.0, 1.4)):
        shape = band(d, middle, width)
        diffuse, gleam = lit(shape * high)
        metal = BRASS * (0.30 + 0.80 * diffuse)[..., None] + 0.55 * gleam[..., None]
        rgb = over(rgb, metal, smooth(0.0, 0.35, shape))
    stud = np.hypot(np.abs(x) - half + 33, np.abs(y) - half + 33)
    diffuse, gleam = lit(np.sqrt(np.clip(36.0 - stud**2, 0, None)))
    metal = BRASS * (0.25 + 0.85 * diffuse)[..., None] + 0.7 * gleam[..., None]
    rgb = rgb * (1 - 0.5 * np.exp(-((stud / 8.0) ** 2)))[..., None]
    rgb = over(rgb, metal, smooth(6.4, 5.6, stud))
    shade = 0.62 * smooth(22.0, -6.0, boxed(x, y - 5, half, 18))
    alpha = body + shade * (1 - body)
    return cut(rgb * (body / np.maximum(alpha, 1e-6))[..., None], alpha)


def enamel():
    """A button's face: grey, pillowed, lighter to its head (nine-sliced, 24 px in)."""
    x, y = grid(96)
    d = boxed(x, y, 46, 10)
    diffuse, _ = lit(-5.0 * np.exp(d / 5.0))
    flat = 0.58 / np.linalg.norm([0.45, 0.68, 0.58])
    tone = 0.80 + 0.50 * (diffuse - flat) - 0.16 * (y / 48)
    return cut(np.repeat(np.clip(tone, 0, 1)[..., None], 3, 2), smooth(0.5, -0.5, d))


def rim():
    """A button's moulding: grey, open within (nine-sliced, 24 px in)."""
    x, y = grid(96)
    d = boxed(x, y, 47, 11)
    shape = band(d, -2.6, 5.2)
    diffuse, gleam = lit(shape * 2.6)
    tone = 0.34 + 0.62 * diffuse + 0.5 * gleam
    inner = 0.75 * np.exp(-(((d + 6.4) / 1.5) ** 2))
    edge = smooth(0.0, 0.4, shape)
    alpha = np.maximum(edge, inner * (d < -2.6))
    return cut(np.repeat((np.clip(tone, 0, 1) * edge)[..., None], 3, 2), alpha)


def well():
    """What sinks a field into its plate: black, deepest under its upper edge (24 px in)."""
    x, y = grid(96)
    d = boxed(x, y, 46, 8)
    sunk = boxed(x, y - 7, 46, 8)
    alpha = 0.62 * np.exp(np.minimum(sunk, 0) / 5.0) * smooth(0.5, -0.5, d)
    return cut(np.zeros((*x.shape, 3)), alpha)


def rule():
    """Under a title: a brass line thinning to both ends, a lozenge at its middle."""
    wide, high = 512, 24
    at_x = (np.arange(wide * FINE) + 0.5) / FINE - wide / 2
    at_y = (np.arange(high * FINE) + 0.5) / FINE - high / 2
    x, y = np.meshgrid(at_x, at_y)
    line = smooth(0.5, -0.5, np.abs(y) - 1.6 * (1 - np.abs(x) / 256)) * (np.abs(x) > 17)
    gem = smooth(0.5, -0.5, np.abs(x) * 0.62 + np.abs(y) - 7)
    beads = smooth(0.5, -0.5, np.hypot(np.abs(x) - 19, y) - 2.4)
    tone = np.clip(0.86 - 0.35 * (y / 9) + 0.35 * (np.abs(x) + y * 1.6 < 0) * gem, 0, 1.2)
    alpha = np.maximum(np.maximum(line, gem), beads)
    solid = np.dstack([np.clip(BRASS * 1.08 * tone[..., None], 0, 1) * alpha[..., None], alpha])
    small = solid.reshape(high, FINE, wide, FINE, 4).mean(axis=(1, 3))
    small[..., :3] /= np.maximum(small[..., 3:], 1e-6)
    return Image.fromarray(np.round(np.clip(small, 0, 1) * 255).astype(np.uint8), "RGBA")


def cards(exe):
    for index, (ship, length, eye, (left, top, part)) in enumerate(CARDS):
        path = os.path.join(paint_pictures.SITTINGS, "card_%s.png" % ship)
        if exe:
            paint_pictures.sit_one(os.path.abspath(exe), ship, "afternoon", length, eye, path)
        with Image.open(path) as photo:
            w, h = photo.size
            size = (part * w, part * w * CARD[1] / CARD[0])
            box = (left * w, top * h, left * w + size[0], min(h, top * h + size[1]))
            sitter = photo.convert("RGB").resize((CARD[0] * 3, CARD[1] * 3), Image.LANCZOS, box)
        rng = np.random.default_rng(1898 + index)
        done = paint_pictures.varnished(paint_pictures.painted(sitter, rng), rng)
        yield ship, done.resize(CARD, Image.LANCZOS)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--cards", action="store_true", help="the ships' cards too")
    parser.add_argument("--exe", help="a dev build of the game, to sit the ships again")
    args = parser.parse_args()
    for make in (plaque, enamel, rim, well, rule):
        make().save(os.path.join(OUT, make.__name__ + ".png"), optimize=True)
    if args.cards:
        for ship, card in cards(args.exe):
            card.save(os.path.join(OUT, "card_%s.png" % ship), optimize=True)
            print("painted:", ship)


if __name__ == "__main__":
    main()
