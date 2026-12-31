"""Water thrown up her plates: shoal/shoal_render/src/pictures/sea_splash.png (ADR 0629).

    uv run --with numpy --with pillow tools/make_sea_splash.py

The froth's piled bubbles (`make_sea_froth.py`) on a sheet drawn out into ropes, and drops that flew
off it. Red is how late a place goes as the water drops: the thin of the sheet, its ropes, then the
drops. Green is how open to the sky it lies, blue and alpha how it climbs across and down.
"""

import numpy as np
from make_sea_froth import packed, piled
from make_sea_lace import OUT as LACE
from make_sea_lace import SIDE, gathered, ranked, soft_by, texel
from PIL import Image

OUT = LACE.with_name("sea_splash.png")
# Metres a side (`SPLASH_TILE` in sea_wash.wgsl), and a texel's millimetres.
TILE = 0.9
MM = TILE / SIDE * 1000
CELLS = ((3, 1.6, 0.45), (7, 1.9, 0.55), (17, 1.7, 0.6), (40, 1.2, 0.6), (90, 0.7, 0.6))
# Its ropes are so many times as long as wide.
TALL = 1.9
GATHERS, STEPS, SEED = 2_500_000, 26, 23
# Millimetres the sheet is thick, and the share gathered that makes it whole.
SHEET, WHOLE = 7.0, 0.9
# Texels wide by half, and how many are strewn.
PILED = ((3.4, 700), (2.4, 5000), (1.7, 50_000), (1.1, 420_000))
DROPS = ((3.4, 160), (2.6, 1800), (2.0, 11_000), (1.6, 28_000))
# Flocks a side the drops fly in, and each size's share.
FLOCKS = ((5, 1.0), (14, 1.6))
# The sheet has gone by this, the first of the drops goes by that.
SHEET_GONE, DROPS_GO = 0.86, 0.45


def flown(dice):
    """How far each drop stands (mm), and how late it goes, 0 to 1: both 0 where there is none."""
    steps = np.fft.fftfreq(SIDE, 1 / SIDE)
    far = np.hypot(*np.meshgrid(steps, steps))
    far[0, 0] = 1
    noise = [np.fft.fft2(dice.normal(size=(SIDE, SIDE))) / far for _ in FLOCKS]
    bands = [np.exp(-0.5 * (np.log(far / cells) / 0.4) ** 2) for cells, _ in FLOCKS]
    flock = sum(
        share * np.fft.ifft2(n * band).real for n, band, (_, share) in zip(noise, bands, FLOCKS)
    )
    flock = ((flock - flock.mean()) / flock.std()).ravel()
    stands, goes = np.zeros(SIDE * SIDE), np.zeros(SIDE * SIDE)
    for wide, strewn in DROPS:
        x, y = dice.random((2, strewn)) * SIDE
        flies = dice.random(strewn) < np.clip(0.35 + 0.5 * flock[texel(x, y)], 0.02, 1)
        x, y = x[flies], y[flies]
        by, long = wide * dice.uniform(0.7, 1.3, len(x)), dice.uniform(1.0, 2.2, len(x))
        last = dice.random(len(x))
        reach = int(np.ceil(1.3 * wide)) + 1
        for down in range(-int(2.3 * reach), int(2.3 * reach) + 1):
            for across in range(-reach, reach + 1):
                at_x, at_y = np.floor(x) + across, np.floor(y) + down
                left = by**2 - (at_x + 0.5 - x) ** 2 - ((at_y + 0.5 - y) / long) ** 2
                on = left > 0
                at = texel(at_x[on], at_y[on])
                np.maximum.at(stands, at, MM * np.sqrt(left[on]))
                # Round as it shrinks: as late at its rim as in its middle, it was a square of texels.
                np.maximum.at(goes, at, last[on] * (left[on] / by[on] ** 2) ** 0.4)
    return stands.reshape(SIDE, SIDE), goes.reshape(SIDE, SIDE)


def picture():
    dice = np.random.default_rng(SEED)
    lies = gathered(dice, CELLS, GATHERS, STEPS, TALL) * (SIDE * SIDE / GATHERS)
    whole = 1 - np.exp(-(0.75 * soft_by(lies, 1.1) + 0.25 * soft_by(lies, 5)).clip(0) / WHOLE)
    top = piled(dice, SHEET * whole, whole, PILED, MM)
    late = ranked(9 * soft_by(whole, 1) + 0.25 * soft_by(top, 0.8) + 0.15 * top) * SHEET_GONE
    drops, goes = flown(dice)
    late = np.where(drops > 0, np.maximum(late, 255 * (DROPS_GO + (1 - DROPS_GO) * goes)), late)
    top = np.where(drops > 0, np.maximum(top, drops + 0.4 * top), top)
    opens = 0.75 + 0.06 * (top - soft_by(top, 5)) + 0.03 * (top - soft_by(top, 18))
    return packed(late.round().astype(np.uint8), opens, top, MM)


if __name__ == "__main__":
    Image.fromarray(picture(), "RGBA").save(OUT, optimize=True)
    print(f"{OUT}: {OUT.stat().st_size // 1024} KB")
