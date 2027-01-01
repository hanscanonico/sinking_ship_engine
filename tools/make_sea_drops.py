"""Water thrown up her plates, near the eye: shoal/shoal_render/src/pictures/sea_drops.png (ADR 0637).

    uv run --with numpy --with pillow tools/make_sea_drops.py

A crowd of drops, from haze to clots, flying in ragged clumps taller than wide: packed they are a
sheet, and it thins to clumps, then to drops. Its channels are `make_sea_splash.py`'s, whose ropes
it takes over from where they are seen to be a web.
"""

import numpy as np
from make_sea_froth import packed, piled
from make_sea_lace import OUT as LACE
from make_sea_lace import SIDE, ranked, soft_by, texel
from PIL import Image

OUT = LACE.with_name("sea_drops.png")
# Metres a side (`SPLASH_TILE` in sea_wash.wgsl), and a texel's millimetres.
TILE = 0.9
MM = TILE / SIDE * 1000
# Clumps a side, and each size's share.
CLUMPS = ((4, 0.75), (9, 0.7), (20, 0.55), (45, 0.42), (100, 0.3))
# They are so many times as tall as wide, and bent by so many texels.
TALL, BENT = 2.0, 5
# Over 1, less of it stays late: it thins sooner as the water drops.
THINS = 1.1
# Texels wide by half, how many are strewn, and how long the longest is.
DROPS = (
    (10, 40, 1.5),
    (7, 160, 1.6),
    (4.8, 900, 1.7),
    (3.4, 4500, 1.7),
    (2.4, 24_000, 1.6),
    (1.7, 110_000, 1.5),
    (1.2, 260_000, 1.3),
)
# How far a drop goes sooner or later than its clump, and the share of its clump's time the water
# between them stays.
STRAYS, BETWEEN = 0.5, 0.62
# Millimetres the clumps are thick, and the bubbles piled on them: texels wide by half, how many.
SHEET = 20.0
PILED = ((3.4, 700), (2.4, 5000), (1.7, 50_000), (1.1, 300_000))
SEED, PARTS = 23, 24


def banded(dice, cells, tall):
    """Noise of so many cells a side, each so many times as tall as wide."""
    steps = np.fft.fftfreq(SIDE, 1 / SIDE)
    across, down = np.meshgrid(steps, steps)
    far = np.hypot(across, down * tall)
    far[0, 0] = 1
    band = np.exp(-0.5 * (np.log(far / cells) / 0.45) ** 2)
    noise = np.fft.ifft2(np.fft.fft2(dice.normal(size=(SIDE, SIDE))) / far * band).real
    return (noise - noise.mean()) / noise.std()


def clumped(dice):
    """How late each place goes by its clump, 0 to 1."""
    lies = sum(share * banded(dice, cells, TALL) for cells, share in CLUMPS)
    east, south = banded(dice, 12, 1.3) * BENT * 0.6, banded(dice, 12, 1.3) * BENT
    x, y = np.meshgrid(np.arange(SIDE), np.arange(SIDE))
    bent = lies.ravel()[texel(x + east + SIDE, y + south + SIDE)].reshape(SIDE, SIDE)
    return (ranked(bent) / 255) ** THINS


def strewn(stands, goes, x, y, by, long, last):
    """Each drop's height (mm) and how late it goes, left where it lies over what was there."""
    for part in np.array_split(np.argsort(by), PARTS):
        if not len(part):
            continue
        reach = int(np.ceil(by[part].max())) + 1
        tall = int(np.ceil((by[part] * long[part]).max())) + 1
        for down in range(-tall, tall + 1):
            for across in range(-reach, reach + 1):
                at_x, at_y = np.floor(x[part]) + across, np.floor(y[part]) + down
                aside = (at_x + 0.5 - x[part]) ** 2 + ((at_y + 0.5 - y[part]) / long[part]) ** 2
                left = by[part] ** 2 - aside
                on = left > 0
                at = texel(at_x[on], at_y[on])
                np.maximum.at(stands, at, MM * np.sqrt(left[on]))
                # Round as it shrinks: as late at its rim as in its middle, it was a square of texels.
                round_by = (left[on] / by[part][on] ** 2) ** 0.3
                np.maximum.at(goes, at, last[part][on] * round_by)


def flown(dice, clump):
    """How far each drop stands (mm), and how late it goes, 0 to 1: both 0 where there is none."""
    stands, goes = np.zeros(SIDE * SIDE), np.zeros(SIDE * SIDE)
    for wide, count, longest in DROPS:
        x, y = dice.random((2, count)) * SIDE
        late = clump.ravel()[texel(x, y)]
        # The clots keep to the thick of it; the haze is anywhere.
        flies = dice.random(count) < np.clip(1.1 * late ** (1.5 * wide / 10), 0.02, 1)
        x, y, late = x[flies], y[flies], late[flies]
        strays = (dice.random(len(x)) ** 1.5 - 0.35) * (1.25 - 0.5 * wide / 10)
        last = (late * (1 - 0.5 * STRAYS) + STRAYS * strays).clip(0.01, 1)
        by, long = wide * dice.uniform(0.75, 1.25, len(x)), dice.uniform(1, longest, len(x))
        strewn(stands, goes, x, y, by, long, last)
    return stands.reshape(SIDE, SIDE), goes.reshape(SIDE, SIDE)


def picture():
    dice = np.random.default_rng(SEED)
    clump = clumped(dice)
    drops, goes = flown(dice, clump)
    late = np.maximum(goes, clump * BETWEEN)
    whole = soft_by(clump, 1.5).clip(0, 1)
    top = piled(dice, SHEET * whole, whole, PILED, MM)
    top = np.where(drops > 0, np.maximum(top, drops + SHEET * whole - 0.6), top)
    sunk = [top - soft_by(top, texels) for texels in (5, 18, 45)]
    opens = 0.72 + 0.05 * sunk[0] + 0.03 * sunk[1] + 0.02 * sunk[2]
    return packed((late.clip(0, 1) * 255).round().astype(np.uint8), opens, top, MM)


if __name__ == "__main__":
    Image.fromarray(picture(), "RGBA").save(OUT, optimize=True)
    print(f"{OUT}: {OUT.stat().st_size // 1024} KB")
