"""The sea's foam a hand from the eye: shoal/shoal_render/src/pictures/sea_froth.png (ADR 0628).

    uv run --with numpy --with pillow tools/make_sea_froth.py

Bubbles of many sizes, most of them finer than a millimetre, piled on a sheet as thick as what gathered
there (`make_sea_lace.gathered`), and creased where it lies thick. Red is how late a place tears, green
how open to the sky it lies, blue and alpha how it climbs across and down.
"""

import numpy as np
from make_sea_lace import OUT as LACE
from make_sea_lace import SIDE, gathered, ranked, soft_by, texel, waves
from PIL import Image

OUT = LACE.with_name("sea_froth.png")
# Metres a side (`FROTH_TILE` in ocean.wgsl), and a texel's millimetres.
TILE = 0.55
MM = TILE / SIDE * 1000
CELLS = ((3, 1.6, 0.45), (8, 1.4, 0.6), (19, 1.1, 0.6), (44, 0.6, 0.6))
GATHERS, STEPS, SEED = 2_500_000, 20, 7
# Millimetres the sheet is thick and its heaps stand over it; the share gathered that makes it whole.
SHEET, HEAPS, WHOLE = 5.0, 5.0, 0.55
CREASES = ((11, 0.5), (27, 0.32), (60, 0.18))
# Texels a bubble is wide by half, and how many are strewn.
PILED = (
    (8.0, 45),
    (6.0, 200),
    (4.6, 900),
    (3.5, 3600),
    (2.6, 21_000),
    (1.9, 126_000),
    (1.35, 600_000),
    (0.9, 1_260_000),
)
# The steepest a slope is told (`FROTH_STEEPEST` in ocean.wgsl).
STEEPEST = 2.0


def creased(dice, cells, far):
    """Round above and creased between, 0 to 1."""
    field = np.fft.ifft2(waves(cells, dice, far)).real
    return np.minimum(np.abs(field) / (1.6 * field.std()), 1)


def piled(dice, heap, whole, sizes, mm):
    """The top of them all (mm)."""
    top = (heap - 0.8).ravel()
    for wide, strewn in sizes:
        x, y = dice.random((2, strewn)) * SIDE
        lands = dice.random(strewn) < np.clip(1.3 * whole.ravel()[texel(x, y)], 0.05, 1)
        x, y = x[lands], y[lands]
        by = wide * dice.uniform(0.85, 1.15, len(x))
        middle = heap.ravel()[texel(x, y)] + by * mm * dice.uniform(-1.5, -0.25, len(x))
        reach = int(np.ceil(1.15 * wide)) + 1
        for down in range(-reach, reach + 1):
            for across in range(-reach, reach + 1):
                at_x, at_y = np.floor(x) + across, np.floor(y) + down
                left = by**2 - (at_x + 0.5 - x) ** 2 - (at_y + 0.5 - y) ** 2
                on = left > 0
                np.maximum.at(top, texel(at_x[on], at_y[on]), middle[on] + mm * np.sqrt(left[on]))
    return top.reshape(SIDE, SIDE)


def packed(late, opens, top, mm):
    climbs = [(np.roll(top, -1, a) - np.roll(top, 1, a)) / (2 * mm) for a in (1, 0)]
    told = [(opens - 0.25) / 0.9] + [0.5 + c / (2 * STEEPEST) for c in climbs]
    return np.dstack([late] + [(t.clip(0, 1) * 255).round().astype(np.uint8) for t in told])


def picture():
    dice = np.random.default_rng(SEED)
    steps = np.fft.fftfreq(SIDE, 1 / SIDE)
    far = np.hypot(*np.meshgrid(steps, steps))
    far[0, 0] = 1
    lies = gathered(dice, CELLS, GATHERS, STEPS) * (SIDE * SIDE / GATHERS)
    whole = 1 - np.exp(-(0.45 * soft_by(lies, 2.2) + 0.55 * soft_by(lies, 9)).clip(0) / WHOLE)
    heaps = sum(share * creased(dice, cells, far) for cells, share in CREASES)
    top = piled(dice, SHEET * whole + HEAPS * heaps * whole**2, whole, PILED, MM)
    late = ranked(9 * soft_by(whole, 1) + 0.22 * soft_by(top, 0.8) + 0.2 * top)
    opens = 0.75 + 0.055 * (top - soft_by(top, 6)) + 0.03 * (top - soft_by(top, 24))
    return packed(late, opens, top, MM)


if __name__ == "__main__":
    Image.fromarray(picture(), "RGBA").save(OUT, optimize=True)
    print(f"{OUT}: {OUT.stat().st_size // 1024} KB")
