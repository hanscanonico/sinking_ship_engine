"""The sheets the sea throws up her side in a match: assets/textures/spray/sheets.png.

    uv run --with numpy --with scipy --with pillow tools/make_spray_sheets.py

A sheet of water flung up, near enough to be seen torn: what it is uneven by draws its water into
threads, the film between them opens, and the threads shed drops of every size. Four throws, each at
sixteen ages from left to right and on down; its foot is at the tile's foot. Its grey is the light
that reaches it from above.
"""

from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

OUT = Path(__file__).parent.parent / "assets" / "textures" / "spray" / "sheets.png"
THROWS, AGES, ACROSS = 4, 16, 8
TILE, FINER = 256, 2
WATER, DROPS = 700_000, 5200
SIDE = TILE * FINER


class Waves:
    """A smooth unevenness of many scales; what drifts down its slope gathers in threads."""

    def __init__(self, dice, count, longest, finest, falls, tall):
        often = longest * (finest / longest) ** dice.uniform(size=count)
        turn = dice.uniform(0, 2 * np.pi, count)
        self.ways = np.stack([np.cos(turn) * often, np.sin(turn) * often * tall], 1)
        self.high, self.phase = often**-falls, dice.uniform(0, 2 * np.pi, count)
        self.high /= self.slope(dice.uniform(-1, 1, (4000, 2))).std()

    def slope(self, at):
        out = np.zeros_like(at)
        for way, high, phase in zip(self.ways, self.high, self.phase):
            out += way / np.hypot(*way) * (np.sin(at @ way + phase) * high)[:, None]
        return out


class Throw:
    """A sheet's water, across it (-1 to 1) and up it, and what becomes of each drop of it."""

    def __init__(self, seed):
        dice = np.random.default_rng(seed)
        self.at = np.stack([dice.uniform(-1, 1, WATER), dice.uniform(0, 1, WATER) ** 0.75], 1)
        self.threads = Waves(dice, 70, 5, 22, 0.8, 0.38).slope(self.at)
        self.strings = Waves(dice, 120, 26, 110, 0.7, 0.75).slope(self.at)
        self.often = dice.uniform(1.5, 60, 40)
        self.phase = dice.uniform(0, 2 * np.pi, 40)
        # No thread is straight: each sways its own way, and those at its sides fall outward.
        self.sways = Waves(dice, 24, 1.2, 5, 0.6, 1.3).slope(self.at)[:, 0]
        self.fine = dice.uniform(size=WATER) < 0.10
        self.strays = dice.normal(size=(WATER, 2))
        # They leave from its rim more than from its foot.
        some = dice.integers(0, WATER, DROPS * 6)
        leaves = dice.uniform(size=len(some)) < self.at[some, 1] ** 2.0
        self.shed = some[leaves][:DROPS]
        count = len(self.shed)
        self.wide = np.minimum(0.32 * dice.pareto(1.9, count) + 0.28, 2.3)
        self.goes = dice.normal(size=(count, 2))
        self.flung = dice.uniform(0, 1, count) ** 2
        self.born = dice.uniform(-0.1, 0.9, count)
        self.tail = dice.uniform(0.5, 1.7, count)

    def rim(self, across):
        waves = np.sin(across[:, None] * self.often + self.phase) * self.often**-0.55
        return waves.sum(1) / np.sqrt((self.often**-1.1).sum() / 2)

    def places(self, which, age):
        across, up = self.at[which].T
        x = across * (0.62 + 0.30 * age) * (0.70 + 0.30 * up)
        y = up * (0.55 + 0.45 * age) * (1 + 0.30 * self.rim(across) * (0.45 + 0.55 * age))
        x += (0.085 * self.sways[which] + 0.16 * across * up) * up * (0.35 + 0.65 * age)
        y -= 0.20 * np.abs(across) ** 2 * up * age
        opens, breaks = 0.45 + age, 0.25 + 1.6 * age
        x += self.threads[which, 0] * 0.040 * opens + self.strings[which, 0] * 0.011 * breaks
        y += self.threads[which, 1] * 0.045 * opens + self.strings[which, 1] * 0.014 * breaks
        return x, y


def pixels(x, y):
    return (x / 1.28 * 0.5 + 0.5) * SIDE, SIDE * (0.98 - y / 1.42 * 0.95)


def drops(throw, age):
    ink = np.zeros((SIDE, SIDE))
    flown = np.clip(age - throw.born, 0, None)
    x, y = throw.places(throw.shed, age)
    x = x + throw.goes[:, 0] * 0.06 * flown
    y = y + (throw.goes[:, 1] * 0.05 + throw.flung * 0.32) * flown
    for a, b, wide, tail, out in zip(*pixels(x, y), throw.wide, throw.tail, flown):
        if out <= 0:
            continue
        r = max(FINER * wide * 0.62, 0.7)
        long = r * (1.1 + tail)
        left, right = int(max(a - 2 * r - 1, 0)), int(min(a + 2 * r + 2, SIDE))
        top, foot = int(max(b - 2 * long - 1, 0)), int(min(b + 2 * long + 2, SIDE))
        if right <= left or foot <= top:
            continue
        down, across = np.mgrid[top:foot, left:right]
        off = ((across + 0.5 - a) / r) ** 2 + ((down + 0.5 - b) / long) ** 2
        here = np.exp(-1.4 * off) * 1.7 * min(1, wide * 1.6)
        ink[top:foot, left:right] = np.maximum(ink[top:foot, left:right], here)
    return ink


def seen(throw, age):
    """Its white and its cover, so far into its life."""
    x, y = throw.places(slice(None), age)
    loose = np.where(throw.fine, 0.045 * (0.5 + age), 0.0022 * (1 + 3 * age))
    x = x + throw.strays[:, 0] * loose
    y = np.where(throw.fine, 0.86 * y, y) + throw.strays[:, 1] * loose

    def laid(which):
        across, down = pixels(x[which], y[which])
        bins = [np.arange(SIDE + 1)] * 2
        return np.histogram2d(down, across, bins=bins)[0] * SIDE * SIDE / WATER

    sheet = gaussian_filter(laid(~throw.fine), (FINER * (0.45 + 0.4 * age), FINER * 0.32))
    haze = gaussian_filter(laid(throw.fine), FINER * (3 + 5 * age))
    # Too thin to hold it opens: its water is in the threads round the hole.
    near = gaussian_filter(sheet, FINER * 0.5)
    held = np.clip((near - (0.10 + 2.1 * age**1.3)) / (0.35 + 0.6 * age), 0, 1)
    thick = sheet * held * (0.34 - 0.16 * age) + haze * (0.16 - 0.04 * age) + drops(throw, age)
    cover = 1.0 - np.exp(-1.1 * thick)
    # What lies over a drop keeps the light from it.
    over = np.cumsum(gaussian_filter(thick, FINER * 2), 0) / SIDE
    lies = gaussian_filter(thick, FINER * 0.9)
    leans = -np.gradient(lies, axis=0) / (0.06 + lies) * FINER
    white = (0.62 + 0.38 * np.exp(-2.2 * over)) * (1 + 0.6 * np.clip(leans, -0.45, 0.45))
    down = np.linspace(0, 1, SIDE)[:, None]
    across = np.abs(np.linspace(-1, 1, SIDE))[None]
    cover *= np.clip((1 - down) / 0.20, 0, 1) ** 0.8 * np.clip(down / 0.05, 0, 1)
    cover *= np.clip((1 - across) / 0.10, 0, 1)

    def small(of):
        return of.reshape(TILE, FINER, TILE, FINER).mean((1, 3))

    kept = small(cover)
    grey = np.where(kept > 1e-3, small(white * cover) / np.maximum(kept, 1e-4), 0.8)
    return np.dstack([grey, grey, grey, kept])


def row(number):
    throw = Throw(1912 + number)
    return [seen(throw, step / (AGES - 1)) for step in range(AGES)]


def main():
    down = THROWS * AGES // ACROSS
    sheet = np.zeros((down * TILE, ACROSS * TILE, 4), np.uint8)
    with ProcessPoolExecutor(THROWS) as pool:
        frames = [tile for tiles in pool.map(row, range(THROWS)) for tile in tiles]
    for index, tile in enumerate(frames):
        y, x = index // ACROSS * TILE, index % ACROSS * TILE
        sheet[y : y + TILE, x : x + TILE] = (np.clip(tile, 0, 1) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(sheet).save(OUT, optimize=True)
    print(OUT, sheet.shape, OUT.stat().st_size // 1024, "kB")


if __name__ == "__main__":
    main()
