#!/usr/bin/env python3
"""Weave the cloth of her first class's chairs, a brocade of our own drawing -> assets/textures/brocade/.

    python tools/weave_brocade.py

Sprays of old rose and green on an ivory ground, a half drop apart, their stems curling from one to the
next, as the lounge's chairs were photographed in; drawn here thread by thread (THREADS across the
repeat) and lit by the `damask` cloth, whose normals and ORM it takes. Nothing is fetched: the drawing is
this file. Needs numpy and Pillow; run by hand, its pictures are in Git LFS.
"""

import math
import os

import numpy as np
from PIL import Image
from weave_carpet import leaf, petals, rolled

HERE = os.path.dirname(os.path.abspath(__file__))

SETS = os.path.join(os.path.dirname(HERE), "assets", "textures")
CLOTH = os.path.join(SETS, "damask")
OUT = os.path.join(SETS, "brocade")

SIZE = 1024
THREADS = 512
# The damask's own weave repeats this often across the woven repeat.
WEAVES = 2
OVER = 3

# sRGB, as dyed silk.
IVORY = (216, 204, 172)
FIGURE = (199, 185, 147)
SAGE = (98, 112, 76)
MOSS = (58, 76, 52)
ROSE = (158, 78, 70)
WINE = (108, 40, 44)
BLUSH = (208, 146, 122)
GOLD = (170, 130, 70)


def scroll(x, y, at, radius, start, sweep, width):
    """Under nought on a stem curling in from `start` through `sweep` radians, thinning as it goes."""
    dx, dy = x - at[0], y - at[1]
    turn = (
        np.arctan2(dy, dx) * (1.0 if sweep > 0 else -1.0) - start * (1.0 if sweep > 0 else -1.0)
    ) % (2.0 * math.pi)
    share = turn / abs(sweep)
    reach = radius * (1.0 - 0.45 * share)
    return np.where(
        share <= 1.0, np.abs(np.hypot(dx, dy) - reach) - width * (1.0 - 0.6 * share), 1.0
    )


def spray(dye, x, y, hand):
    """One spray about its flower, its stem and leaves curling to a side."""
    x = x * hand
    for at, radius, start, sweep in (
        ((0.10, 0.20), 0.150, 2.6, -3.9),
        ((-0.13, -0.20), 0.140, 0.2, 3.7),
        ((0.20, -0.13), 0.085, 3.0, -4.0),
        ((-0.21, 0.10), 0.080, 0.0, 4.0),
    ):
        dye(scroll(x, y, at, radius, start, sweep, 0.0090) < 0.0, MOSS)
    leaves = (
        ((0.05, 0.10), 2.2, 0.21, 0.040),
        ((-0.04, 0.12), 3.6, 0.23, 0.042),
        ((0.13, 0.02), 1.5, 0.19, 0.034),
        ((-0.12, 0.03), -1.7, 0.20, 0.036),
        ((0.09, -0.10), 0.75, 0.21, 0.038),
        ((-0.08, -0.11), -0.65, 0.22, 0.038),
        ((0.02, -0.13), 0.10, 0.16, 0.028),
        ((0.22, 0.24), 1.9, 0.11, 0.022),
        ((-0.24, -0.26), -1.3, 0.12, 0.022),
        ((0.25, -0.17), 0.9, 0.10, 0.020),
        ((-0.27, 0.13), -2.2, 0.10, 0.020),
    )
    for at, turn, length, width in leaves:
        dye(leaf(x, y, at, turn, length, width * 1.16) < 0.0, MOSS)
        dye(leaf(x, y, at, turn, length * 0.95, width * 0.86) < 0.0, SAGE)
        dye(leaf(x, y, at, turn, length * 0.86, width * 0.13) < 0.0, IVORY)
    # The flower, three whorls of petals one in another.
    dye(petals(x, y, 7, 0.098, 0.142, 0.7) < 0.0, WINE)
    dye(petals(x, y, 7, 0.088, 0.132, 0.7) < 0.0, ROSE)
    dye(petals(x, y, 7, 0.060, 0.096, 0.8, math.pi / 7.0) < 0.0, WINE)
    dye(petals(x, y, 7, 0.053, 0.088, 0.8, math.pi / 7.0) < 0.0, BLUSH)
    dye(petals(x, y, 5, 0.032, 0.054, 0.9) < 0.0, ROSE)
    dye(np.hypot(x, y) < 0.022, GOLD)
    dye(np.hypot(x, y) < 0.011, WINE)
    # Buds at the ends of its longest stems.
    for at, size in (
        ((0.245, 0.265), 0.040),
        ((-0.265, -0.285), 0.042),
        ((0.285, -0.075), 0.030),
        ((-0.295, 0.055), 0.030),
    ):
        bx, by = x - at[0], y - at[1]
        dye(petals(bx, by, 5, 0.62 * size, size) < 0.0, WINE)
        dye(petals(bx, by, 5, 0.50 * size, 0.86 * size) < 0.0, BLUSH)
        dye(np.hypot(bx, by) < 0.28 * size, GOLD)


def drawn():
    """The repeat as colours, one a thread's OVER by OVER part."""
    count = THREADS * OVER
    line = (np.arange(count) + 0.5) / count
    u, v = np.meshgrid(line, line)
    picture = np.empty((count, count, 3), np.float32)
    picture[:] = IVORY

    def dye(mask, colour):
        picture[mask] = colour

    # The ground's own figure, tone on tone: a small sprig in a diaper.
    gx, gy = rolled(u, v, 1.0 / 12.0, 1.0 / 12.0)
    dye(petals(gx * 12.0, gy * 12.0, 4, 0.05, 0.21, 1.6) < 0.0, FIGURE)
    dye(np.hypot(gx * 12.0, gy * 12.0) < 0.05, IVORY)
    # A spray in each half drop, one curling each way.
    ax, ay = (u - 0.25 + 0.5) % 1.0 - 0.5, (v - 0.25 + 0.5) % 1.0 - 0.5
    bx, by = (u - 0.75 + 0.5) % 1.0 - 0.5, (v - 0.75 + 0.5) % 1.0 - 0.5
    spray(dye, ax * 1.12, ay * 1.12, 1.0)
    spray(dye, bx * 1.12, by * 1.12, -1.0)
    # A single small flower where neither reaches.
    for at in ((0.75, 0.25), (0.25, 0.75)):
        cx, cy = (u - at[0] + 0.5) % 1.0 - 0.5, (v - at[1] + 0.5) % 1.0 - 0.5
        for turn in (0.6, 2.7, 4.8):
            dye(leaf(cx, cy, (0.0, 0.0), turn, 0.088, 0.017) < 0.0, SAGE)
        dye(petals(cx, cy, 6, 0.026, 0.041) < 0.0, WINE)
        dye(petals(cx, cy, 6, 0.021, 0.035) < 0.0, ROSE)
        dye(np.hypot(cx, cy) < 0.011, GOLD)
    return picture


def woven(picture):
    """One colour a thread's crossing, the weft a shade under the warp, at SIZE."""
    blocks = picture.reshape(THREADS, OVER, THREADS, OVER, 3)
    threads = blocks.mean(axis=(1, 3))
    dice = np.random.default_rng(1911)
    shade = dice.normal(1.0, 0.018, (THREADS, 1, 1)) * dice.normal(1.0, 0.018, (1, THREADS, 1))
    rib = 1.0 - 0.045 * (np.arange(THREADS) % 2)[:, None, None]
    threads = np.clip(threads * shade * rib, 0, 255).astype(np.uint8)
    return np.asarray(Image.fromarray(threads).resize((SIZE, SIZE), Image.BICUBIC), np.float32)


def tiled(name, mode):
    with Image.open(os.path.join(CLOTH, name)) as scan:
        part = scan.convert(mode).resize((SIZE // WEAVES,) * 2, Image.LANCZOS)
    out = Image.new(mode, (SIZE, SIZE))
    for column in range(WEAVES):
        for row in range(WEAVES):
            out.paste(part, (column * part.width, row * part.height))
    return out


def main():
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray(np.clip(woven(drawn()), 0, 255).astype(np.uint8)).save(
        os.path.join(OUT, "base_color.jpg"), quality=92
    )
    tiled("normal.jpg", "RGB").save(os.path.join(OUT, "normal.jpg"), quality=92)
    tiled("orm.png", "RGB").save(os.path.join(OUT, "orm.png"), optimize=True)
    print("brocade: woven")


if __name__ == "__main__":
    main()
