"""The sea's foam as it gathers: shoal/shoal_render/src/pictures/sea_lace.png (ADR 0613).

    uv run --with numpy --with pillow tools/make_sea_lace.py

Bubbles by the million adrift on water that turns and wells up in cells of four sizes: they leave the
middles, where it wells up, and gather in threads and knots where it sinks. A texel is its share's
rank among all, so a threshold `t` leaves `1 - t` of the picture white: a sheet with holes, then lace.
"""

from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).parent.parent / "shoal" / "shoal_render" / "src" / "pictures" / "sea_lace.png"
SIDE, BUBBLES, STEPS = 1024, 6_000_000, 46
# Cells a side, texels a step, and the share of it that wells up and does not turn.
CELLS = ((4, 1.5, 0.35), (9, 1.3, 0.5), (20, 0.9, 0.6), (45, 0.5, 0.6))
JITTER = 0.25
SEED = 5


def waves(cells, dice, far):
    """A smooth field's spectrum, its cells so many a side."""
    size = np.exp(-0.5 * (np.log(far / cells) / 0.35) ** 2) / far
    size[0, 0] = 0
    return size * (dice.normal(size=(SIDE, SIDE)) + 1j * dice.normal(size=(SIDE, SIDE)))


def slopes(spectrum, kx, ky):
    """The field's slopes, their root mean square 1."""
    x, y = (np.fft.ifft2(1j * k * spectrum).real for k in (kx, ky))
    size = np.sqrt((x * x + y * y).mean())
    return x / size, y / size


def texel(x, y):
    return (y.astype(np.int32) % SIDE) * SIDE + x.astype(np.int32) % SIDE


def soft_by(values, texels):
    """Blurred by a Gaussian so many texels wide, wrapping."""
    steps = np.fft.fftfreq(SIDE)
    far = np.hypot(*np.meshgrid(steps, steps))
    return np.fft.ifft2(np.fft.fft2(values) * np.exp(-2 * (np.pi * far * texels) ** 2)).real


def gathered(dice, all_cells, bubbles, steps_on, tall=1.0):
    """How many bubbles lie on each texel in the end; its cells so many times as tall as wide."""
    steps = np.fft.fftfreq(SIDE, 1 / SIDE)
    kx, ky = np.meshgrid(steps, steps)
    far = np.hypot(kx, ky * tall)
    far[0, 0] = 1
    x = dice.random(bubbles, dtype=np.float32) * SIDE
    y = dice.random(bubbles, dtype=np.float32) * SIDE
    fields = [[waves(cells, dice, far) for _ in range(4)] for cells, _, _ in all_cells]
    for step in range(steps_on):
        east, south = np.zeros((SIDE, SIDE)), np.zeros((SIDE, SIDE))
        for (cells, pace, wells), (one, other, up, up_too) in zip(all_cells, fields):
            # A small cell is another sooner than a large one.
            turn = 2 * np.pi * step / steps_on * (cells / 9) ** 0.6
            sx, sy = slopes(one * np.cos(turn) + other * np.sin(turn), kx, ky)
            wx, wy = slopes(up * np.cos(0.6 * turn) + up_too * np.sin(0.6 * turn), kx, ky)
            east += pace / tall**0.3 * (wells * wx - (1 - wells) * sy)
            south += pace * tall**0.3 * (wells * wy + (1 - wells) * sx)
        at = texel(x, y)
        shaken = [dice.normal(0, JITTER, bubbles).astype(np.float32) for _ in range(2)]
        x = (x + east.ravel()[at].astype(np.float32) + shaken[0]) % SIDE
        y = (y + south.ravel()[at].astype(np.float32) + shaken[1]) % SIDE
    return np.bincount(texel(x, y), minlength=SIDE * SIDE).reshape(SIDE, SIDE)


def ranked(values):
    """Each value's rank among all, 0 to 255."""
    order = np.argsort(values, axis=None, kind="stable")
    ranks = np.empty(values.size, dtype=np.uint8)
    ranks[order] = np.arange(values.size) * 256 // values.size
    return ranks.reshape(values.shape)


if __name__ == "__main__":
    OUT.parent.mkdir(exist_ok=True)
    lies = gathered(np.random.default_rng(SEED), CELLS, BUBBLES, STEPS)
    Image.fromarray(ranked(soft_by(lies, 1))).save(OUT, optimize=True)
    print(f"{OUT}: {OUT.stat().st_size // 1024} KB")
