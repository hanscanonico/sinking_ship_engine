#!/usr/bin/env python3
"""Break the film's ice, the skin of its iceberg close to -> assets/textures/broken_ice/.

    python tools/break_ice.py [PREVIEW]

A tile of ACROSS metres: scars within scars, each a shallow scoop met with the next in a ridge, some
rippled as a shell breaks; cups the sea has melted; cracks; frost over what has lain open. The
pictures are drawn from that one height, and PREVIEW is written with them lit from low aside.
Nothing is fetched: the ice is this file. Needs numpy and Pillow; run by hand, its pictures are in
Git LFS.
"""

import os
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(os.path.dirname(HERE), "assets", "textures", "broken_ice")

SIZE = 2048
ACROSS = 6.0
SEED = 12
# Steeper than this a normal map draws nothing but noise.
STEEPEST = 1.6

# Linear, times the paint's own white.
FROST = np.array([1.0, 1.0, 1.0])
BARE = np.array([0.66, 0.82, 0.92])
CRACK = np.array([0.24, 0.47, 0.62])


def lattice(count, seed):
    return np.random.default_rng(SEED * 1000 + seed).random((*count, 6), dtype=np.float32)


def nearest(at, count, seed):
    """Of a scatter of points, `count` a tile each way: how far the nearest and the next are, the
    way from the nearest in cells, and its six draws."""
    draws = lattice(count, seed)
    x, y = at[0] * count[0], at[1] * count[1]
    cx, cy = np.floor(x).astype(np.int32), np.floor(y).astype(np.int32)
    first = np.full(x.shape, 9.0, np.float32)
    second = first.copy()
    way = np.zeros((2, *x.shape), np.float32)
    whose = np.zeros((2, *x.shape), np.int32)
    for i in (-1, 0, 1):
        for j in (-1, 0, 1):
            kx, ky = (cx + i) % count[0], (cy + j) % count[1]
            dx = x - (cx + i) - draws[kx, ky, 0]
            dy = y - (cy + j) - draws[kx, ky, 1]
            far = np.sqrt(dx * dx + dy * dy)
            near = far < first
            second = np.where(near, first, np.minimum(second, far))
            first = np.where(near, far, first)
            for into, new in ((way[0], dx), (way[1], dy), (whose[0], kx), (whose[1], ky)):
                into[near] = new[near]
    return first, second, way, draws[whose[0], whose[1]]


def smooth(at, count, seed):
    """Noise over the tile, -1 to 1, `count` lattice points each way."""
    table = np.random.default_rng(SEED * 1000 + 500 + seed).random((count, count), dtype=np.float32)
    x, y = at[0] * count, at[1] * count
    cx, cy = np.floor(x).astype(np.int32), np.floor(y).astype(np.int32)
    fx, fy = x - cx, y - cy
    fx, fy = fx * fx * fx * (fx * (fx * 6 - 15) + 10), fy * fy * fy * (fy * (fy * 6 - 15) + 10)
    x0, x1, y0, y1 = cx % count, (cx + 1) % count, cy % count, (cy + 1) % count
    low = table[x0, y0] * (1 - fx) + table[x1, y0] * fx
    high = table[x0, y1] * (1 - fx) + table[x1, y1] * fx
    return (low * (1 - fy) + high * fy) * 2 - 1


def rough(at, count, octaves, seed, falls=0.5):
    out, share = 0.0, 1.0
    for octave in range(octaves):
        out = out + share * smooth(at, count * 2**octave, seed + octave)
        share *= falls
    return out


def step(low, high, x):
    t = np.clip((x - low) / (high - low), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def scars(at, count, slope, seed, shells=0.0):
    """Metres of what breaking has scooped out: each a shallow bowl leaning its own way, met with
    the next in a ridge; `shells` of them rippled about where they were struck. And how near a
    ridge, 0 on it."""
    draws = lattice(count, seed)
    cell = ACROSS / np.array(count, dtype=np.float32)
    wide = float(cell.mean())
    x, y = at[0] * count[0], at[1] * count[1]
    cx, cy = np.floor(x).astype(np.int32), np.floor(y).astype(np.int32)
    low = np.full(x.shape, 1e3, np.float32)
    next_low = low.copy()
    curve = 1.0 * slope / wide
    # Two cells off, as one that leans far may still be the lowest.
    for i in range(-2, 3):
        for j in range(-2, 3):
            of = draws[(cx + i) % count[0], (cy + j) % count[1]]
            dx = (x - (cx + i) - of[..., 0]) * cell[0]
            dy = (y - (cy + j) - of[..., 1]) * cell[1]
            far = dx * dx + dy * dy
            one = far * curve + slope * (
                dx * (of[..., 2] * 2 - 1) + dy * (of[..., 3] * 2 - 1) + of[..., 4] * wide * 0.45
            )
            if shells:
                turn = of[..., 5] * 40.0
                from_blow = np.hypot(dx - np.cos(turn) * wide * 0.7, dy - np.sin(turn) * wide * 0.7)
                wave = wide * (0.10 + 0.05 * of[..., 4])
                one = one + np.where(
                    of[..., 5] < shells,
                    np.sin(from_blow / wave * 2 * np.pi)
                    * wave
                    * 0.10
                    * slope
                    * np.exp(-from_blow / (wide * 0.5)),
                    0.0,
                )
            next_low = np.minimum(np.maximum(low, one), next_low)
            low = np.minimum(low, one)
    ridge = (next_low - low) / (slope * wide)
    return low.astype(np.float32), ridge.astype(np.float32)


def spread(field, texels):
    """Blurred over the tile's edges."""
    waves = np.fft.fftfreq(SIZE)
    fall = np.exp(-2.0 * (np.pi * waves * texels) ** 2)
    return np.fft.ifft2(np.fft.fft2(field) * fall[:, None] * fall[None, :]).real.astype(np.float32)


def broken():
    """Its height in metres, and shares: frosted, cracked."""
    line = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE
    flat = np.stack(np.meshgrid(line, line, indexing="ij"))
    bends = np.stack([rough(flat, 5, 5, 10), rough(flat, 5, 5, 20)])
    at = flat + bends * 0.012
    # Where it broke lately, and where the sea and the air have been at it since.
    fresh = step(-0.25, 0.25, rough(flat, 3, 4, 30))
    here = step(0.42, 0.62, 0.5 + 0.5 * rough(flat, 8, 3, 40))
    with ThreadPoolExecutor() as side_by_side:
        layers = [
            side_by_side.submit(scars, at + bends * more, count, slope, seed, shells)
            for more, count, slope, seed, shells in (
                (0.0, (5, 4), 0.42, 1, 0.2),
                (0.004, (14, 11), 0.40, 2, 0.35),
                (0.006, (41, 33), 0.42, 3, 0.3),
                (0.006, (131, 113), 0.45, 4, 0.0),
                (0.012, (17, 21), 0.30, 5, 0.0),
            )
        ]
        (great, great_ridge), (lesser, ridge), (chips, chip_ridge), (crumbs, _), (cups, _) = [
            layer.result() for layer in layers
        ]
    high = great + lesser * (0.25 + 0.75 * fresh) + chips * (0.12 + 0.88 * fresh * here)
    high = high + crumbs * fresh * here * 0.8
    # The open faces, eaten into cups a hand across.
    high = high + (1 - fresh) * 0.55 * cups
    high = high + 0.010 * rough(flat, 9, 4, 50)
    # Cracks: the greatest run right across, the lesser give out.
    ragged = (
        flat + bends * 0.03 + 0.0035 * np.stack([rough(flat, 48, 3, 62), rough(flat, 48, 3, 66)])
    )
    runs, next_run, _, _ = nearest(ragged, (3, 2), 7)
    gap = (next_run - runs) * ACROSS / 2.5
    wide = 0.004 + 0.010 * step(-0.3, 0.6, rough(flat, 7, 2, 64))
    cracked = np.exp(-((gap / wide) ** 2)) * step(-0.25, 0.25, rough(flat, 4, 2, 60))
    veins, next_vein, _, _ = nearest(ragged, (9, 8), 8)
    thin = (next_vein - veins) * ACROSS / 8.5
    cracked = np.maximum(
        cracked, 0.6 * np.exp(-((thin / 0.005) ** 2)) * step(0.25, 0.5, rough(flat, 6, 2, 70))
    )
    high = high - 0.012 * cracked
    # Frost lies where it is open, not on what has just broken nor in a corner; a ridge is white.
    hollow = high - spread(high, 40)
    frosted = step(-0.45, 0.35, rough(flat, 6, 6, 80, 0.62) + 9.0 * hollow - 0.5 * (fresh - 0.5))
    bruised = np.maximum(1 - step(0.0, 0.10, ridge), (1 - step(0.0, 0.05, great_ridge)))
    bruised = np.maximum(
        bruised * (0.35 + 0.65 * fresh), (1 - step(0.0, 0.14, chip_ridge)) * fresh * here
    )
    frosted = np.maximum(frosted, bruised * step(-0.6, 0.4, rough(flat, 40, 3, 85)))
    grain = 0.0014 * rough(flat, 192, 3, 90, 0.6) + 0.0007 * rough(flat, 768, 1, 95)
    high = high + grain * (0.15 + 0.85 * frosted)
    return high.astype(np.float32), frosted, cracked


def leaning(high):
    """Its slope along u and along v."""
    texel = ACROSS / SIZE
    return [(np.roll(high, -1, axis) - np.roll(high, 1, axis)) / (2.0 * texel) for axis in (0, 1)]


def srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def picture(name, rows):
    """`rows` are of u, then of v up from the tile's foot: a picture's are of v, from its head."""
    turned = np.flip(np.swapaxes(rows, 0, 1), 0)
    made = Image.fromarray((np.clip(turned, 0, 1) * 255 + 0.5).astype(np.uint8))
    made.save(os.path.join(OUT, name), optimize=True)
    return turned


def main():
    os.makedirs(OUT, exist_ok=True)
    high, frosted, cracked = broken()
    slopes = leaning(high)
    steep = np.hypot(*slopes)
    held = np.tanh(steep / STEEPEST) * STEEPEST / np.maximum(steep, 1e-6)
    up = np.stack([-slopes[0] * held, -slopes[1] * held, np.ones_like(high)], axis=-1)
    up /= np.linalg.norm(up, axis=-1, keepdims=True)
    hollows = [np.clip((spread(high, texels) - high) / deep, 0, 1) for texels, deep in HOLLOWS]
    open_to = np.clip(1.0 - 0.45 * hollows[0] - 0.45 * hollows[1] - 0.5 * cracked, 0, 1)
    colour = BARE + (FROST - BARE) * frosted[..., None]
    deep = np.maximum(cracked, 0.45 * hollows[1])[..., None]
    colour = colour + (CRACK - colour) * deep
    matt = 0.38 + 0.62 * frosted
    # A picture's second row is under its first: the green of a normal looks up its v.
    picture("normal.png", up * 0.5 + 0.5)
    picture("base_color.png", srgb(colour))
    picture("orm.png", np.stack([open_to, matt, np.zeros_like(high)], axis=-1))
    print(f"broken_ice: slopes {np.sqrt((steep**2).mean()):.2f}, frosted {frosted.mean():.2f}")
    if len(sys.argv) > 1:
        light = np.array([-0.80, 0.42, 0.43]) / np.linalg.norm([-0.80, 0.42, 0.43])
        lit = np.clip(up @ light, 0, 1)[..., None] * 1.5 + 0.10 * open_to[..., None]
        shown = np.flip(np.swapaxes(srgb(colour * lit), 0, 1), 0)
        Image.fromarray((shown * 255).astype(np.uint8)).save(sys.argv[1])


# Texels a hollow is found over, and the metres down that shut it.
HOLLOWS = ((30, 0.06), (7, 0.018))


if __name__ == "__main__":
    main()
