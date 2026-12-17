#!/usr/bin/env python3
"""Paint the pictures hung in her rooms from the game's own ships -> assets/textures/paintings/.

    python tools/paint_pictures.py --exe target/play/last_one_dry.exe   # sit the ships, then paint
    python tools/paint_pictures.py                                      # paint the sittings kept

Eight seascapes, one a cell of a 4 by 2 atlas (tools/models/saloon.py frames them). Each sitting is
a still of one of her fleet at an hour, taken by the game itself (GPU), kept in target/sittings;
each is then painted over in strokes, broad to fine, laid along its forms, and varnished. No
picture comes from anywhere else. Needs numpy and Pillow; run by hand, its picture is in Git LFS.
"""

import argparse
import math
import os
import subprocess
import time

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITTINGS = os.path.join(REPO, "target", "sittings")
OUT = os.path.join(REPO, "assets", "textures", "paintings")

# ship, hour, her length in metres, the eye in lengths of her (x, y, z), the crop's (left, top, width).
SITTERS = [
    ("barque", "dusk", 47, (-0.7, 0.062, 0.5), (0.12, 0.0, 0.62)),
    ("steamer", "dusk", 40, (0.25, 0.1, 0.85), (0.18, 0.06, 0.7)),
    ("titanic", "dusk", 269, (-0.7, 0.03, 0.5), (0.14, 0.12, 0.6)),
    ("trawler", "afternoon", 27, (-0.7, 0.09, 0.5), (0.04, 0.02, 0.72)),
    ("steamer", "night", 40, (0.25, 0.1, 0.85), (0.2, 0.1, 0.66)),
    ("barque", "afternoon", 47, (0.25, 0.1, 0.85), (0.22, 0.0, 0.68)),
    ("freighter", "dusk", 176, (-0.7, 0.034, 0.5), (0.14, 0.14, 0.6)),
    ("ferry", "afternoon", 55, (-0.7, 0.055, 0.5), (0.1, 0.04, 0.66)),
]
# The game's exit while another holds the GPU (ADR 0070).
GPU_HELD = 3
CELL = 512
COLUMNS = 4
# Painted four by three and this many times over its cell, then squeezed into it.
OVER = 2
EASEL = (CELL * OVER * 4 // 3, CELL * OVER)

# Each layer's brush in pixels of the easel, its stroke's length in brushes, its reach over the last.
BRUSHES = [(44, 5.0, 0.0), (22, 5.0, 9.0), (11, 4.5, 11.0), (5, 4.0, 13.0), (3, 3.0, 20.0)]
VARNISH = (1.03, 0.98, 0.86)


def still(index):
    return os.path.join(SITTINGS, "%d.png" % index)


def sit_one(exe, ship, hour, length, eye, path):
    """A still of a ship at an hour, the eye in lengths of her, once the GPU is free."""
    os.makedirs(SITTINGS, exist_ok=True)
    at = " ".join("%.1f" % (length * part) for part in eye)
    shot = path.replace("\\", "/")
    script = "hud off; camera %s 0 %.1f 0; wait 1.5; shot %s; quit" % (at, length * 0.1, shot)
    command = [exe, "--ship", ship, "--time", hour, "--drive", script]
    while (
        subprocess.run(command, check=False, cwd=REPO, capture_output=True).returncode == GPU_HELD
    ):
        time.sleep(5)
    print("sat:", ship, hour)


def sit(exe):
    for index, (ship, hour, length, eye, _) in enumerate(SITTERS):
        sit_one(exe, ship, hour, length, eye, still(index))


def luminance(picture):
    return picture @ np.array([0.299, 0.587, 0.114], np.float32)


def painted(sitter, rng):
    """The sitting in strokes, each layer mending what the one before it left far off."""
    width, height = sitter.size
    canvas = Image.new("RGB", sitter.size, (92, 70, 48))
    for brush, length, reach in BRUSHES:
        seen = sitter.filter(ImageFilter.GaussianBlur(brush * 0.5))
        colours = np.asarray(seen, np.float32)
        light = luminance(
            np.asarray(seen.filter(ImageFilter.GaussianBlur(brush * 0.7)), np.float32)
        )
        down, across = np.gradient(light)
        off = np.abs(colours - np.asarray(canvas, np.float32)).sum(axis=2) / 3.0
        pitch = max(2, int(brush * 0.55))
        spots = [(x, y) for y in range(0, height, pitch) for x in range(0, width, pitch)]
        rng.shuffle(spots)
        draw = ImageDraw.Draw(canvas)
        for x, y in spots:
            x = min(width - 1, max(0, int(x + rng.uniform(-0.5, 0.5) * pitch)))
            y = min(height - 1, max(0, int(y + rng.uniform(-0.5, 0.5) * pitch)))
            if off[y, x] < reach:
                continue
            steep = math.hypot(across[y, x], down[y, x])
            # Along the form where there is one; else level, as a sky and a sea are laid in.
            way = math.atan2(across[y, x], -down[y, x]) if steep > 0.35 else rng.normal(0.0, 0.22)
            half = brush * length * 0.5 * rng.uniform(0.6, 1.1)
            colour = colours[y, x] * rng.normal(1.0, 0.035) + rng.normal(0.0, 2.5, 3)
            fill = tuple(int(c) for c in np.clip(colour, 0, 255))
            dx, dy = math.cos(way) * half, math.sin(way) * half
            bow = rng.uniform(-0.12, 0.12)
            line = [(x - dx, y - dy), (x - dy * bow, y + dx * bow), (x + dx, y + dy)]
            draw.line(line, fill=fill, width=brush, joint="curve")
            for px, py in (line[0], line[2]):
                r = brush * 0.5
                draw.ellipse((px - r, py - r, px + r, py + r), fill=fill)
    return canvas


def varnished(canvas, rng):
    """The weave and the bristles' ridges caught by the light, under an old warm varnish."""
    picture = np.asarray(canvas, np.float32)
    height, width, _ = picture.shape
    ridge = luminance(picture)
    ridge = ridge - np.asarray(
        Image.fromarray(ridge.astype(np.uint8)).filter(ImageFilter.GaussianBlur(3)), np.float32
    )
    rows, columns = np.mgrid[0:height, 0:width]
    weave = np.sin(columns * math.pi / 2.0) * np.sin(rows * math.pi / 2.0)
    grain = rng.normal(0.0, 1.0, (height, width))
    picture = picture + (ridge * 0.22 + weave * 1.6 + grain * 1.2)[..., None]
    out = np.hypot((columns / width - 0.5) * 1.1, rows / height - 0.5)
    picture = picture * (1.0 - 0.3 * np.clip(out - 0.3, 0.0, 1.0))[..., None] * np.array(VARNISH)
    return Image.fromarray(np.clip(picture, 0, 255).astype(np.uint8))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--exe", help="a dev build of the game, to sit the ships again")
    args = parser.parse_args()
    if args.exe:
        sit(os.path.abspath(args.exe))
    rows = math.ceil(len(SITTERS) / COLUMNS)
    atlas = Image.new("RGB", (CELL * COLUMNS, CELL * rows))
    for index, (ship, hour, _, _, (left, top, wide)) in enumerate(SITTERS):
        with Image.open(still(index)) as photo:
            w, h = photo.size
            size = (wide * w, wide * w * 0.75)
            at = (left * w, top * h)
            sitter = photo.convert("RGB").resize(
                EASEL, Image.LANCZOS, (at[0], at[1], at[0] + size[0], min(h, at[1] + size[1]))
            )
        rng = np.random.default_rng(1912 + index)
        done = varnished(painted(sitter, rng), rng).resize((CELL, CELL), Image.LANCZOS)
        atlas.paste(done, (index % COLUMNS * CELL, index // COLUMNS * CELL))
        print("painted:", ship, hour)
    os.makedirs(OUT, exist_ok=True)
    atlas.save(os.path.join(OUT, "base_color.jpg"), quality=93)


if __name__ == "__main__":
    main()
