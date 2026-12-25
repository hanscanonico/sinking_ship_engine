"""The lashes in the picture of brows and lashes, painted anew: single fine hairs, no clumps.

    python tools/figures/film_lashes.py

The port's were clumped and thick, and at a film's distance drew spikes round an eye. Each card
keeps its place, so that the figures' own faces of it need no change; the brows are left as they are,
but for their outer ends: drawn out to a pencil's line, they fade sooner. Run again it changes nothing.
"""

import os

import numpy as np
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PICTURE = os.path.join(ROOT, "assets", "textures", "figure_brows", "base_color.png")

# Texels, of a picture 1024 across: where the lashes begin, right of the brows.
LASHES_FROM = 500
# Texels where a brow's outer end begins to fade and is gone: the upper brow's to the right, the
# lower's to the left; and the row between the two.
FADES, BETWEEN = ((385, 452), (115, 48)), 300
# How much finer it is drawn before it is brought down.
FINER = 6
# A card's roots and its tips, from the inner corner of the eye to the outer.
UPPER = (
    (
        (545, 104),
        (580, 104),
        (620, 89),
        (660, 82),
        (700, 84),
        (735, 98),
        (765, 119),
        (790, 147),
        (812, 161),
    ),
    (
        (538, 78),
        (568, 58),
        (608, 37),
        (650, 25),
        (694, 21),
        (742, 24),
        (795, 38),
        (845, 64),
        (884, 98),
    ),
)
LOWER = (
    (
        (707, 300),
        (745, 311),
        (775, 325),
        (825, 331),
        (870, 327),
        (910, 315),
        (935, 299),
        (950, 281),
    ),
    (
        (694, 337),
        (737, 362),
        (783, 377),
        (832, 384),
        (884, 384),
        (922, 374),
        (957, 352),
        (992, 326),
    ),
)
# Each card: its curves, how far down and across it lies from them, how many hairs, what share of the
# way to its tips they go, and how wide one is at its root, in texels.
CARDS = (
    (UPPER, (0, 0), 118, 0.86, 1.25),
    (UPPER, (0, 142), 118, 0.86, 1.25),
    (LOWER, (0, 0), 62, 0.60, 0.80),
    (LOWER, (17, 107), 62, 0.60, 0.80),
)


def along(curve, share):
    at = np.linspace(0.0, 1.0, len(curve))
    return np.stack([np.interp(share, at, np.array(curve)[:, i]) for i in range(2)], axis=-1)


def hairs(rng, card):
    (roots, tips), shift, count, reach, wide = card
    # Evenly, each a little off its place, and some of them leaning together.
    share = np.clip((np.arange(count) + rng.uniform(-0.45, 0.45, count)) / (count - 1), 0.0, 1.0)
    leans = np.interp(
        np.arange(count),
        np.arange(0, count + 6, 6),
        rng.normal(0.0, 0.010, count // 6 + 2)[: len(np.arange(0, count + 6, 6))],
    )
    begins = along(roots, share) + shift
    ends = along(tips, np.clip(share + leans + rng.normal(0.0, 0.007, count), 0.0, 1.0)) + shift
    ends = begins + (ends - begins) * (reach * rng.uniform(0.62, 1.0, count))[:, None]
    for start, end in zip(begins, ends):
        way = end - start
        # Bowed as a lash is, away from the middle of the eye.
        aside = np.array([-way[1], way[0]]) * 0.07 * np.sign(start[0] - end[0] + 1e-3)
        steps = np.linspace(0.0, 1.0, 14)[:, None]
        line = start + way * steps + aside * 4.0 * steps * (1.0 - steps)
        yield line, wide * rng.uniform(0.75, 1.15), rng.uniform(0.72, 1.0)


def painted():
    image = Image.open(PICTURE).convert("RGBA")
    wide, high = image.size
    rng = np.random.default_rng(1912)
    cover = np.zeros((high * FINER, wide * FINER), dtype=np.float32)
    for card in CARDS:
        for line, thick, dark in hairs(rng, card):
            one = Image.new("L", (wide * FINER, high * FINER))
            draw = ImageDraw.Draw(one)
            box = None
            for k in range(len(line) - 1):
                half = 0.5 * thick * FINER * (1.0 - (k / (len(line) - 1)) ** 1.6)
                a, b = line[k] * FINER, line[k + 1] * FINER
                draw.line([tuple(a), tuple(b)], fill=255, width=max(round(2.0 * half), 1))
            box = one.getbbox()
            if box is None:
                continue
            part = np.asarray(one.crop(box), dtype=np.float32) / 255.0 * dark
            of = cover[box[1] : box[3], box[0] : box[2]]
            np.maximum(of, part, out=of)
    small = cover.reshape(high, FINER, wide, FINER).mean(axis=(1, 3))
    at = np.asarray(image).copy()
    right = np.s_[:, LASHES_FROM:]
    at[right][..., :3] = 0
    at[..., 3][right] = np.round(255.0 * np.clip(small[right], 0.0, 1.0))
    for rows, (begins, gone) in zip((np.s_[:BETWEEN], np.s_[BETWEEN:]), FADES):
        share = np.clip((np.arange(LASHES_FROM) - gone) / (begins - gone), 0.0, 1.0)
        most = np.round(255.0 * share * share * (3.0 - 2.0 * share)).astype(np.uint8)
        brow = at[rows][:, :LASHES_FROM, 3]
        np.minimum(brow, most, out=brow)
    return Image.fromarray(at)


if __name__ == "__main__":
    painted().save(PICTURE, optimize=True)
    print("lashes: %s" % PICTURE)
