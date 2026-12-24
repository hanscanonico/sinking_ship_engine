"""People's eyes, painted here: both on one map, where the figures' eyeballs take them.

    python tools/figures/film_eyes.py

An iris is drawn as it grows: a pupil open as at night, a ruff round it, a jagged ring a third of
the way out, fibres that waver outward from there with pits between them, and a dark rim. Its
light and dark is what counts: drawing it gives each figure a colour of its own (figure_detail.wgsl).
The white is a dull one, redder toward its corners, with a few veins that stop short of the iris.

Needs Pillow and numpy (tools/requirements.txt).
"""

import os

import numpy as np
from PIL import Image

SIZE = 1024
# Painted this many times as fine, and shrunk.
FINER = 2
# As `figure_shading::EYES` has them, in shares of the map.
IRISES = ((0.706, 0.296), (0.291, 0.708))
IRIS = 0.112
# Of the iris's radius: the pupil, the jagged ring, and where the white has turned out of sight.
PUPIL, RING, BACK = 0.43, 0.60, 2.45
# Linear luminance of the iris as a whole (figure_detail.wgsl's IRIS_OWN), and its own hue.
IRIS_LIGHT = 0.05
BROWN = np.array([0.105, 0.043, 0.014])
# Linear: the white before the lens, toward its corners, and a vein's.
WHITE = np.array([0.565, 0.515, 0.470])
CORNER = np.array([0.420, 0.235, 0.195])
VEIN = np.array([0.36, 0.085, 0.065])
VEINS = 26
TARGET = os.path.join(
    os.path.dirname(__file__), "..", "..", "assets", "textures", "figure_eyes", "base_color.png"
)


def eased(low, high, at):
    share = np.clip((at - low) / (high - low), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


class Noise:
    """Smooth noise round a ring and out from it, 0 to 1, the same each time it is asked."""

    def __init__(self, rng, round_, out):
        self.table = rng.random((round_, out + 2))

    def __call__(self, turn, out):
        """`turn` 0 to 1 round, `out` 0 to 1 outward."""
        many, rows = self.table.shape
        x, y = turn * many, np.clip(out, 0.0, 1.0) * (rows - 2)
        i, j = np.floor(x).astype(int), np.floor(y).astype(int)
        a, b = eased(0.0, 1.0, x - i), eased(0.0, 1.0, y - j)
        t = self.table
        near = t[i % many, j] * (1 - a) + t[(i + 1) % many, j] * a
        far = t[i % many, j + 1] * (1 - a) + t[(i + 1) % many, j + 1] * a
        return near * (1 - b) + far * b


def iris(r, turn, rng):
    """Its light at each place, about 1 as a rule; r in its own radii."""
    out = np.clip((r - PUPIL) / (1.0 - PUPIL), 0.0, 1.0)
    # The fibres waver together, and each a little by itself.
    sway = 0.010 * (Noise(rng, 11, 3)(turn, out) - 0.5) + 0.004 * (
        Noise(rng, 47, 5)(turn, out) - 0.5
    )
    at = turn + sway * eased(0.0, 1.0, out)
    fibres = np.zeros_like(r)
    for many, rows, share in ((58, 2, 0.30), (120, 3, 0.36), (230, 4, 0.34)):
        ridge = 1.0 - np.abs(2.0 * Noise(rng, many, rows)(at, out) - 1.0)
        fibres += share * ridge**1.6
    ring = (
        RING
        + 0.055 * (Noise(rng, 34, 1)(turn, out) - 0.5)
        + 0.05 * (Noise(rng, 9, 1)(turn, out) - 0.5)
    )
    outer = eased(-0.02, 0.05, r - ring)
    light = 0.30 + 1.75 * fibres
    # Within the ring finer and duller, the ring itself raised and pale.
    light = light * (0.62 + 0.38 * outer) + 0.75 * np.exp(-(((r - ring) / 0.030) ** 2))
    pits = eased(0.60, 0.86, Noise(rng, 23, 3)(at, out)) * outer * (1.0 - eased(0.80, 0.93, r))
    light *= 1.0 - 0.62 * pits
    for fold, deep in ((0.76, 0.16), (0.86, 0.13)):
        wander = fold + 0.03 * (Noise(rng, 7, 1)(turn, out) - 0.5)
        light *= 1.0 - deep * np.exp(-(((r - wander) / 0.012) ** 2)) * Noise(rng, 6, 1)(turn, out)
    light *= 1.0 - 0.78 * eased(0.80, 1.0, r)
    # The ruff at the pupil's edge is dark, and the pupil black.
    light *= 0.25 + 0.75 * eased(PUPIL, PUPIL + 0.055, r)
    return light


def veins(shape, middle, radius, rng):
    """How much of a vein runs through each texel of the white, 0 to 1."""
    tall, wide = shape
    drawn = np.zeros(shape)
    for _ in range(VEINS):
        turn = rng.uniform(0.0, 2.0 * np.pi)
        r, thick, way = BACK * rng.uniform(0.85, 1.0), rng.uniform(0.6, 1.5), 0.0
        stops = rng.uniform(1.30, 1.9)
        while r > stops:
            way = 0.90 * way + rng.normal(0.0, 0.022)
            turn += way * 0.055
            r -= 0.010
            x = middle[0] + np.cos(turn) * r * radius
            y = middle[1] + np.sin(turn) * r * radius
            i, j = int(y), int(x)
            if 2 <= i < tall - 3 and 2 <= j < wide - 3:
                yy, xx = np.mgrid[i - 2 : i + 4, j - 2 : j + 4]
                fade = thick * min((r - stops) / 0.35, 1.0)
                here = np.exp(-((yy - y) ** 2 + (xx - x) ** 2) / 1.6) * fade
                spot = drawn[i - 2 : i + 4, j - 2 : j + 4]
                np.maximum(spot, here, out=spot)
    return np.clip(drawn, 0.0, 1.0)


def main():
    size = SIZE * FINER
    rows, columns = (np.mgrid[0:size, 0:size] + 0.5) / size
    picture = np.broadcast_to(CORNER, (size, size, 3)).copy()
    rng = np.random.default_rng(1912)
    for middle in IRISES:
        x, y = columns - middle[0], rows - middle[1]
        r = np.hypot(x, y) / IRIS
        turn = np.arctan2(y, x) / (2.0 * np.pi) + 0.5
        own = r < BACK * 1.02
        whole = [WHITE, CORNER, VEIN]
        white, corner, vein = (np.broadcast_to(c, (size, size, 3)) for c in whole)
        ball = white + (corner - white) * (0.85 * eased(1.25, BACK, r) ** 1.4)[..., None]
        ball = ball * (0.94 + 0.10 * Noise(rng, 14, 6)(turn, r / BACK))[..., None]
        middle_px = (middle[0] * size, middle[1] * size)
        red = veins((size, size), middle_px, IRIS * size, rng) * 0.55
        ball = ball + (vein - ball) * red[..., None]
        light = iris(r, turn, rng)
        ringed = (r > PUPIL + 0.03) & (r < 0.92)
        light = light / light[ringed].mean()
        luminance = float(BROWN @ np.array([0.2126, 0.7152, 0.0722]))
        coloured = BROWN[None, None] * (light * (IRIS_LIGHT / luminance))[..., None]
        coloured = coloured * eased(PUPIL - 0.012, PUPIL + 0.012, r)[..., None] + 0.0012
        there = (1.0 - eased(0.96, 1.06, r))[..., None]
        eye = ball + (coloured - ball) * there
        picture = np.where(own[..., None], eye, picture)
    small = picture.reshape(SIZE, FINER, SIZE, FINER, 3).mean((1, 3))
    coded = np.where(small <= 0.0031308, small * 12.92, 1.055 * small ** (1 / 2.4) - 0.055)
    made = Image.fromarray((np.clip(coded, 0, 1) * 255 + 0.5).astype(np.uint8))
    made.save(os.path.normpath(TARGET), optimize=True)
    print("eyes:", os.path.normpath(TARGET), os.path.getsize(TARGET) // 1024, "KB")


if __name__ == "__main__":
    main()
