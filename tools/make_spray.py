"""The film's thrown water as a ship throws it: assets/textures/spray/clots.png (ADR 0505).

    uv run --with numpy --with scipy --with pillow tools/make_spray.py

Drops flung up as one, by the ten thousand: the heavy fly on, the fine are stopped by the air and
hang behind as mist, and what the throw was uneven by opens into fingers and holes. Four throws, each
at sixteen ages from left to right and on down; its grey is the light that reaches it from above.
"""

from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

OUT = Path(__file__).parent.parent / "assets" / "textures" / "spray" / "clots.png"
THROWS, AGES, ACROSS = 4, 16, 8
TILE, FINER = 128, 3
DROPS = 90_000
# Of its life, how old a throw is at the first: younger, it is a pebble.
YOUNGEST = 0.17
# Lives in which the air stops the finest and the heaviest.
STOPS = (0.05, 4.0)
# How far a throw spreads beside how far it flies, and how uneven it is.
SPREADS, UNEVEN = 0.50, 0.95


def uneven(at, dice):
    """A smooth wind of many scales: neighbours fly alike."""
    out = np.zeros_like(at)
    for _ in range(150):
        wave = 2.2 * 24.0 ** dice.uniform()
        way = dice.normal(size=2)
        way *= wave / np.linalg.norm(way)
        aside = np.array([-way[1], way[0]]) / wave
        phase = at @ way + dice.uniform(0, 2 * np.pi)
        out += aside * (np.sin(phase) * wave**-0.38)[:, None]
    return out / out.std()


def thrown(dice):
    """Each drop's place as it leaves, its way and its weight."""
    turn, far = dice.uniform(0, 2 * np.pi, DROPS), np.sqrt(dice.uniform(0, 1, DROPS))
    at = np.stack([np.cos(turn) * far, 0.6 * np.sin(turn) * far], 1)
    goes = at * SPREADS + UNEVEN * 0.42 * uneven(at, dice)
    goes[:, 1] += 0.35 * uneven(at * 0.5 + 9.0, dice)[:, 1]
    goes += dice.normal(scale=1.0, size=goes.shape) * dice.gamma(1.2, 0.055, DROPS)[:, None]
    heavy = dice.uniform(0, 1, DROPS)
    stops = STOPS[0] * (STOPS[1] / STOPS[0]) ** heavy
    return at * 0.42, goes, stops, heavy


def seen(at, goes, stops, heavy, age):
    """The picture, white and cover, of a throw so far into its life."""
    # Seen from what flies on: the fine fall behind it.
    ahead = 1.5
    flown = stops * (1.0 - np.exp(-age / stops))
    place = at + goes * flown[:, None] * 1.35
    place[:, 1] -= ahead * (age - flown) * (1.0 - 0.45 * age)
    place[:, 1] += 0.42 * ahead * age * 0.55
    wide = 0.62 + 0.75 * age
    side = TILE * FINER
    x, y = ((place / wide * 0.5 + 0.5) * side).T
    bins = [np.arange(side + 1)] * 2

    def laid(which, weight):
        grid, _, _ = np.histogram2d(side - y[which], x[which], bins=bins, weights=weight[which])
        return grid

    fine, some = heavy < 0.45, (heavy >= 0.45) & (heavy < 0.93)
    mist = gaussian_filter(laid(fine, 0.8 + 0 * heavy), FINER * (2.6 + 4.5 * age))
    drops = gaussian_filter(laid(some, 0.6 + heavy), FINER * 0.55)
    great = gaussian_filter(laid(heavy >= 0.93, 7.0 * heavy), FINER * 0.8)
    thick = (mist + drops + great) * side * side / DROPS / wide**2 * 0.16
    thick *= 1.0 - 0.72 * age
    cover = 1.0 - np.exp(-thick * 1.15)
    # What lies over a drop keeps the light from it.
    soft = gaussian_filter(thick, FINER * 2.0)
    over = np.cumsum(soft, 0) / side
    lies = gaussian_filter(thick, FINER * 1.4)
    leans = -np.gradient(lies, axis=0) / (0.02 + lies) * FINER
    white = (0.58 + 0.42 * np.exp(-3.0 * over)) * (1.0 + 0.5 * np.clip(leans, -0.4, 0.4))
    line = np.linspace(-1, 1, side)
    round_ = np.hypot(*np.meshgrid(line, line))
    cover *= np.clip((1.0 - round_) / 0.16, 0, 1)
    small = lambda of: of.reshape(TILE, FINER, TILE, FINER).mean((1, 3))  # noqa: E731
    held = small(cover)
    return small(white * cover) / np.maximum(held, 1e-4), held


def main():
    down = THROWS * AGES // ACROSS
    sheet = np.zeros((down * TILE, ACROSS * TILE, 4), np.uint8)
    for throw in range(THROWS):
        drops = thrown(np.random.default_rng(1912 + throw))
        for step in range(AGES):
            white, cover = seen(*drops, YOUNGEST + (1.0 - YOUNGEST) * step / AGES)
            index = throw * AGES + step
            y, x = index // ACROSS * TILE, index % ACROSS * TILE
            grey = np.where(cover > 1e-3, np.clip(white, 0, 1), 0.8)
            tile = np.stack([grey, grey, grey, np.clip(cover, 0, 1)], 2)
            sheet[y : y + TILE, x : x + TILE] = (tile * 255 + 0.5).astype(np.uint8)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(sheet).save(OUT, optimize=True)
    print(OUT, sheet.shape, OUT.stat().st_size // 1024, "kB")


if __name__ == "__main__":
    main()
