#!/usr/bin/env python3
"""Weave her first class's carpet, an Axminster of our own drawing -> assets/textures/axminster/.

    python tools/weave_carpet.py

An ogee trellis of gold on deep red, a palmette in each of its cells and a rosette where its bands
meet, drawn here tuft by tuft (TUFTS across the repeat) and lit by the pile of the `carpet` scan,
whose normals and ORM it takes. Nothing is fetched: the drawing is this file. Needs numpy and
Pillow; run by hand, its pictures are in Git LFS.
"""

import math
import os

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SETS = os.path.join(os.path.dirname(HERE), "assets", "textures")
PILE = os.path.join(SETS, "carpet")
OUT = os.path.join(SETS, "axminster")

SIZE = 2048
TUFTS = 512
# The pile's scan repeats this often across the woven repeat.
PILES = 4
OVER = 3

# sRGB, as dyed wool.
RED = (104, 22, 28)
DEEP = (70, 13, 20)
NAVY = (26, 31, 54)
GOLD = (176, 132, 66)
PALE = (208, 180, 128)
GREEN = (62, 74, 46)


def rolled(x, y, across, down):
    """Both measures about the nearest of two lattices, the second a half drop from the first."""
    ax, ay = (x / across + 0.5) % 1.0 - 0.5, (y / down + 0.5) % 1.0 - 0.5
    bx, by = (x / across) % 1.0 - 0.5, (y / down) % 1.0 - 0.5
    first = np.hypot(ax * across, ay * down) < np.hypot(bx * across, by * down)
    return np.where(first, ax, bx) * across, np.where(first, ay, by) * down


def petals(x, y, count, inner, outer, sharp=1.0, turn=0.0):
    """Under nought inside a flower of `count` petals."""
    angle = np.arctan2(x, -y) + turn
    reach = np.abs(np.cos(angle * count / 2.0)) ** sharp
    return np.hypot(x, y) - (inner + (outer - inner) * reach)


def leaf(x, y, at, turn, length, width):
    """Under nought inside a leaf whose foot is `at`, pointing `turn` radians from straight up."""
    dx, dy = x - at[0], y - at[1]
    along = dx * math.sin(turn) - dy * math.cos(turn)
    side = dx * math.cos(turn) + dy * math.sin(turn)
    t = np.clip(along / length, 0.0, 1.0)
    half = width * np.sin(math.pi * t**0.75)
    return np.where((along > 0) & (along < length), np.abs(side) - half, 1.0)


def drawn():
    """The repeat as colours, one a tuft's OVER by OVER part."""
    count = TUFTS * OVER
    line = (np.arange(count) + 0.5) / count
    u, v = np.meshgrid(line, line)
    # Two by two cells a repeat, each half dropped: lengths in cells.
    x, y = u * 2.0, v * 2.0
    picture = np.empty((count, count, 3), np.float32)
    picture[:] = RED

    def dye(mask, colour):
        picture[mask] = colour

    cx, cy = rolled(x, y, 1.0, 1.0)

    # A small diaper in the ground, so no hand's breadth of it is plain.
    gx, gy = (x * 16.0) % 1.0 - 0.5, (y * 16.0) % 1.0 - 0.5
    dye(np.abs(gx) + np.abs(gy) < 0.2, DEEP)

    # The ogee trellis: two waves a half apart, meeting at the rosettes.
    wave = 0.25 * np.cos(2.0 * math.pi * y)
    band = np.minimum(
        np.abs((x - 0.25 - wave * 0.96 + 0.5) % 1.0 - 0.5),
        np.abs((x + 0.25 + wave * 0.96 + 0.5) % 1.0 - 0.5),
    )
    slope = np.sqrt(1.0 + (0.25 * 2.0 * math.pi * np.sin(2.0 * math.pi * y)) ** 2)
    band = band / slope
    dye(band < 0.052, NAVY)
    dye(np.abs(band - 0.044) < 0.007, GOLD)
    beads = (y * 14.0) % 1.0 - 0.5
    dye((band < 0.017) & (np.abs(beads) < 0.33), GOLD)
    dye((band < 0.008) & (np.abs(beads) < 0.18), PALE)

    # The palmette in each cell: a fan of leaves over a calyx, scrolls at its foot.
    for size, colour in ((1.14, DEEP), (1.0, GOLD)):
        for turn, length, width in (
            (0.0, 0.27, 0.042),
            (0.52, 0.235, 0.034),
            (-0.52, 0.235, 0.034),
            (1.02, 0.18, 0.027),
            (-1.02, 0.18, 0.027),
            (1.55, 0.13, 0.02),
            (-1.55, 0.13, 0.02),
            (math.pi, 0.2, 0.03),
            (2.6, 0.15, 0.022),
            (-2.6, 0.15, 0.022),
        ):
            dye(leaf(cx, cy, (0.0, 0.02), turn, length * size, width * size) < 0.0, colour)
    for turn, length, width in ((0.0, 0.2, 0.02), (0.52, 0.17, 0.016), (-0.52, 0.17, 0.016)):
        dye(leaf(cx, cy, (0.0, -0.02), turn, length, width) < 0.0, RED)
    for turn in (2.2, -2.2):
        dye(leaf(cx, cy, (0.0, 0.06), turn, 0.17, 0.024) < 0.0, GREEN)
    dye(petals(cx, cy - 0.02, 8, 0.035, 0.062) < 0.0, NAVY)
    dye(petals(cx, cy - 0.02, 8, 0.024, 0.048) < 0.0, PALE)
    dye(np.hypot(cx, cy - 0.02) < 0.017, RED)

    # A rosette where the bands meet and where they part.
    for shift in (0.0, 0.5):
        rx, ry = (x + shift) % 1.0 - 0.5, (y + shift + 0.5) % 1.0 - 0.5
        dye(petals(rx, ry, 8, 0.055, 0.085) < 0.0, NAVY)
        dye(petals(rx, ry, 8, 0.042, 0.07) < 0.0, GOLD)
        dye(petals(rx, ry, 8, 0.02, 0.046, 1.0, math.pi / 8.0) < 0.0, RED)
        dye(np.hypot(rx, ry) < 0.016, PALE)
    return picture


def tufted(picture):
    """One colour a tuft, each its own wool's shade, at SIZE with a tuft's soft edge."""
    blocks = picture.reshape(TUFTS, OVER, TUFTS, OVER, 3)
    # The middle of a tuft says its colour: a loom has no half tones.
    tufts = blocks[:, OVER // 2, :, OVER // 2]
    shade = np.random.default_rng(1912).normal(1.0, 0.045, (TUFTS, TUFTS, 1))
    tufts = np.clip(tufts * shade, 0, 255).astype(np.uint8)
    edge = SIZE // TUFTS
    big = np.asarray(Image.fromarray(tufts).resize((SIZE, SIZE), Image.NEAREST), np.float32)
    at = (np.arange(SIZE) % edge + 0.5) / edge - 0.5
    round_ = 1.0 - 0.5 * (at[None, :] ** 2 + at[:, None] ** 2)
    return big * round_[..., None]


def tiled(name, mode):
    with Image.open(os.path.join(PILE, name)) as scan:
        part = scan.convert(mode).resize((SIZE // PILES,) * 2, Image.LANCZOS)
    out = Image.new(mode, (SIZE, SIZE))
    for column in range(PILES):
        for row in range(PILES):
            out.paste(part, (column * part.width, row * part.height))
    return out


def main():
    os.makedirs(OUT, exist_ok=True)
    pile = np.asarray(tiled("base_color.jpg", "L"), np.float32)
    lit = tufted(drawn()) * (pile / pile.mean())[..., None]
    Image.fromarray(np.clip(lit, 0, 255).astype(np.uint8)).save(
        os.path.join(OUT, "base_color.jpg"), quality=92
    )
    tiled("normal.jpg", "RGB").save(os.path.join(OUT, "normal.jpg"), quality=92)
    tiled("orm.png", "RGB").save(os.path.join(OUT, "orm.png"), optimize=True)
    print("axminster: woven")


if __name__ == "__main__":
    main()
