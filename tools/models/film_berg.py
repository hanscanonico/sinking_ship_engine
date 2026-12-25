"""The film's iceberg as a solid: horns of ice cleaved flat, joined, scooped and worn, given a skin;
and the shards broken off it.

Metres; the waterline at z 0, its long way along X, the side she scrapes looking ahead (-Y).
"""

import math

import numpy as np
import openvdb

SEED = 45
HIGH = 27.0
# How near its pivot its struck side comes.
SIDE = 14.5
CELL = 0.24
# Its horns are first found in cells this many times as wide, and worked finely near them only.
COARSE = 4
NEAR = 4.2
# Under this it has no skin: the sea hides it.
FOOT = -4.5
LOW, MOST = np.array([-42.0, -24.0, -8.0]), np.array([42.0, 28.0, 33.0])

# A horn's foot, its peak, the faces round it (which way each looks, how far it lies back, both in
# degrees, metres from the foot) and those its peak is cut by (which way, how far they look up).
HORNS = (
    (
        (-8.0, -3.0),
        (-9.0, -6.5, 27.0),
        ((-95, 3, 10.5), (-42, 11, 11.0), (12, 8, 10.0), (64, 20, 12.0), (120, 26, 13.0))
        + ((176, 6, 11.0), (-140, 9, 11.0)),
        ((58, 38), (-152, 54), (-18, 50), (128, 34)),
    ),
    (
        (-2.0, 13.0),
        (-1.0, 15.0, 17.0),
        ((92, 7, 9.0), (34, 15, 8.5), (-28, 20, 8.0), (-150, 16, 9.0), (150, 5, 9.0)),
        ((-98, 36), (22, 56), (142, 52)),
    ),
    (
        (10.0, -2.0),
        (7.5, -6.0, 19.5),
        ((-92, 4, 11.0), (-47, 9, 10.5), (6, 14, 11.0), (72, 24, 10.5), (122, 10, 10.0))
        + ((181, 5, 10.0),),
        ((18, 60), (84, 44), (-70, 72)),
    ),
    (
        (24.0, -1.0),
        (20.5, -5.5, 14.5),
        ((-90, 5, 9.5), (-38, 9, 10.0), (14, 12, 10.5), (74, 26, 9.5), (140, 8, 10.0)),
        ((8, 62), (92, 52), (-64, 74)),
    ),
    (
        (-22.0, 2.0),
        (-19.0, -5.0, 18.0),
        ((-94, 5, 12.5), (-150, 12, 11.0), (171, 17, 12.0), (110, 25, 11.0), (42, 6, 11.0)),
        ((178, 46), (108, 38), (-58, 62)),
    ),
    (
        (0.0, 1.0),
        (-5.0, 3.0, 11.0),
        ((-90, 4, 15.0), (-55, 14, 21.0), (-12, 20, 32.0), (28, 24, 29.0), (68, 24, 20.0))
        + ((112, 20, 19.0), (156, 22, 29.0), (196, 18, 32.0), (234, 14, 21.0)),
        ((14, 74), (98, 76), (190, 72), (-80, 80)),
    ),
)
# Metres from one of the blocks they have broken into to the next, and how far those stand out.
APART = 4.8
SHELL = 1.5
# Splits: which way each is cut across, how far it lies back, where along it, its width and depth.
SPLITS = ((-14, 12, -1.5, 0.34, 2.4), (164, -8, 15.0, 0.26, 1.8), (22, 18, -16.0, 0.30, 2.0))

# Of what breaks off it: how long, wide and thick a shard is, how many blocks and faces it has.
SHARDS = ((1.0, 0.74, 0.58, 2, 8), (1.1, 0.82, 0.30, 2, 7), (1.2, 0.46, 0.38, 1, 8))
SHARDS += ((0.95, 0.80, 0.66, 3, 8),)
CHIP = 0.02

EDGES = np.array(
    [
        (x, y, z)
        for x in (-1, 0, 1)
        for y in (-1, 0, 1)
        for z in (-1, 0, 1)
        if abs(x) + abs(y) + abs(z) == 2
    ],
    dtype=np.float32,
)


def noise(at, seed):
    """Perlin's, about -0.7 to 0.7."""
    cell = np.floor(at)
    inside = (at - cell).astype(np.float32)
    cell = cell.astype(np.int64)
    share = inside * inside * inside * (inside * (inside * 6.0 - 15.0) + 10.0)
    out = np.zeros(at.shape[:-1], dtype=np.float32)
    for corner in np.ndindex(2, 2, 2):
        mixed = np.full(at.shape[:-1], seed * 2654435761 & 0xFFFFFFFF, dtype=np.int64)
        weight = np.ones(at.shape[:-1], dtype=np.float32)
        for axis, prime in enumerate((73856093, 19349663, 83492791)):
            mixed ^= (cell[..., axis] + corner[axis]) * prime
            weight *= share[..., axis] if corner[axis] else 1.0 - share[..., axis]
        mixed = ((mixed ^ (mixed >> 13)) * 1274126177) & 0xFFFFFFFF
        leans = EDGES[(mixed ^ (mixed >> 16)) % len(EDGES)]
        out += weight * ((inside - np.array(corner, dtype=np.float32)) * leans).sum(-1)
    return out


def fractal(at, size, octaves, seed):
    out, share = 0.0, 1.0
    for octave in range(octaves):
        out = out + share * noise(at / size * 2.03**octave, seed + octave * 17)
        share *= 0.5
    return out


def scoops(at, size, slope, seed):
    """Metres broken out of its face: bowls leaning each its own way, met in ridges, `slope * size`
    or so in the middle of each and nothing on the highest ridge."""
    at = at / size
    cell = np.floor(at)
    inside = (at - cell).astype(np.float32)
    cell = cell.astype(np.int64)
    low = np.full(at.shape[:-1], 9.0, dtype=np.float32)
    for beside in np.ndindex(3, 3, 3):
        mixed = np.full(at.shape[:-1], seed * 2654435761 & 0xFFFFFFFF, dtype=np.int64)
        for axis, prime in enumerate((73856093, 19349663, 83492791)):
            mixed ^= (cell[..., axis] + beside[axis] - 1) * prime
        one = np.zeros(at.shape[:-1], dtype=np.float32)
        for index, turn in enumerate((1274126177, 2246822519, 3266489917, 668265263)):
            drawn = ((mixed ^ (mixed >> 15)) * turn) & 0xFFFFFFFF
            share = (((drawn ^ (drawn >> 13)) & 0xFFFF) / 65535.0).astype(np.float32)
            if index == 3:
                one += share * 0.35
                continue
            off = inside[..., index] - (beside[index] - 1) - 0.15 - 0.7 * share
            lean = (((drawn >> 16) & 0xFFFF) / 65535.0).astype(np.float32) * 1.7 - 0.85
            one += off * off + off * lean
        low = np.minimum(low, one)
    return np.maximum(1.0 - low, 0.0) * (size * slope)


def looks(around, rises):
    """The way a face looks, from degrees."""
    around, rises = math.radians(around), math.radians(rises)
    flat = math.cos(rises)
    way = (math.cos(around) * flat, math.sin(around) * flat, math.sin(rises))
    return np.array(way, dtype=np.float32)


def horn(at, foot, peak, sides, heads):
    """Metres out of it."""
    foot = np.array((*foot, 0.0), dtype=np.float32)
    peak = np.array(peak, dtype=np.float32)
    away = np.full(at.shape[:-1], -99.0, dtype=np.float32)
    for around, back, reach in sides:
        away = np.maximum(away, (at - foot) @ looks(around, back) - reach)
    for around, rises in heads:
        away = np.maximum(away, (at - peak) @ looks(around, rises))
    return away


def joined(a, b, soft):
    share = np.clip(0.5 + 0.5 * (b - a) / soft, 0.0, 1.0)
    return b + (a - b) * share - soft * share * (1.0 - share)


def horns(at):
    solid = np.full(at.shape[:-1], 99.0, dtype=np.float32)
    for foot, peak, sides, heads in HORNS:
        solid = np.minimum(solid, horn(at, foot, peak, sides, heads))
    return solid


def seracs():
    """The blocks its horns have broken into, side by side, each as tall as its horn is there: a
    foot, a peak, its faces and its heads, as a horn's."""
    rng = np.random.default_rng(SEED)
    line = np.arange(0.5, HIGH + 1.0, 0.5, dtype=np.float32)

    def tall(x, y):
        up = np.stack([np.full_like(line, x), np.full_like(line, y), line], axis=-1)
        within = line[horns(up) < 0.0]
        return float(within.max()) if len(within) else 0.0

    out = []
    for x in np.arange(-36.0, 38.0, APART):
        for y in np.arange(-16.0, 22.0, APART):
            x_here, y_here = (
                x + rng.uniform(-0.42, 0.42) * APART,
                y + rng.uniform(-0.42, 0.42) * APART,
            )
            top = tall(x_here, y_here)
            if top < 1.0:
                continue
            falls = np.array(
                [
                    tall(x_here - 2.5, y_here) - tall(x_here + 2.5, y_here),
                    tall(x_here, y_here - 2.5) - tall(x_here, y_here + 2.5),
                ]
            )
            down = (
                math.degrees(math.atan2(falls[1], falls[0])) if falls.any() else rng.uniform(0, 360)
            )
            count = int(rng.integers(5, 8))
            first = rng.uniform(0, 360)
            sides = [
                (
                    first + 360 / count * (k + rng.uniform(-0.3, 0.3)),
                    rng.choice((-3, 1, 4, 8, 15)),
                    rng.uniform(0.52, 0.86) * APART,
                )
                for k in range(count)
            ]
            heads = [
                (down + rng.uniform(-45, 45), rng.uniform(34, 66)),
                (rng.uniform(0, 360), rng.uniform(52, 80)),
            ]
            peak = (x_here, y_here, top * rng.uniform(0.86, 1.05) + 0.4)
            out.append(((x_here, y_here), peak, sides, heads))
    return out


def cleaved(at, blocks):
    """Its horns, a little bent, broken into blocks; and its splits."""
    bent = at + 0.8 * np.stack([fractal(at, 15.0, 2, SEED + 3 + k) for k in range(3)], axis=-1)
    solid = horns(bent) + SHELL
    for foot, peak, sides, heads in blocks:
        solid = joined(solid, horn(bent, foot, peak, sides, heads), 0.18)
    for around, back, along, wide, deep in SPLITS:
        across = np.abs(bent @ looks(around, back) - along)
        solid = np.maximum(solid, np.minimum(wide - across, solid + deep))
    return solid


def worn(at, solid):
    """What has broken, melted and worn off it."""
    x, y, z = at[..., 0], at[..., 1], at[..., 2]
    # Taller than they are wide; some faces are left as they were cleaved.
    tall = (at + 0.4 * np.stack([noise(at / 5.0, SEED + 80 + k) for k in range(3)], axis=-1)) * (
        np.array([1.0, 1.0, 0.62], dtype=np.float32)
    )
    broken = np.clip(0.5 + 1.6 * fractal(at, 9.0, 2, SEED + 90), 0.08, 1.0)
    solid = solid + broken * (
        scoops(tall, 3.1, 0.22, SEED + 19) + scoops(at, 1.25, 0.26, SEED + 37)
    )
    # Layers, tipped as it has rolled; runnels down it; the notch the sea has cut round it.
    lies = np.stack([x * 0.05, y * 0.05, z + 0.30 * x + 0.14 * y], axis=-1)
    solid = solid + 0.10 * fractal(lies, 1.5, 2, SEED + 41)
    runs = at * np.array([1.0, 1.0, 0.12], dtype=np.float32)
    solid = solid + 0.16 * np.abs(fractal(runs, 2.2, 2, SEED + 61))
    notch = (z - 0.6 - 1.0 * noise(at / 9.0, SEED + 71)) / 1.0
    return solid + 0.9 * np.exp(-(notch**2))


def between(coarse, fine):
    """A field on `coarse` axes read along `fine` ones."""
    for axis, (was, now) in enumerate(zip(*(coarse[1], fine))):
        place = np.clip((now - was[0]) / (was[1] - was[0]), 0, len(was) - 1.001)
        first = place.astype(int)
        share = (
            (place - first).astype(np.float32).reshape([-1 if k == axis else 1 for k in range(3)])
        )
        field = coarse[0]
        field = np.take(field, first, axis) * (1 - share) + np.take(field, first + 1, axis) * share
        coarse = (field, coarse[1])
    return coarse[0]


def eased(solid):
    """Its ridges rounded over a cell or two: a sharp one that leans across the cells is a stair."""
    for axis in (0, 1, 2, 0, 1, 2):
        field = np.moveaxis(solid, axis, 0)
        field[1:-1] = 0.25 * (field[:-2] + field[2:]) + 0.5 * field[1:-1]
    return solid


def grid(cell):
    counts = np.ceil((MOST - LOW) / cell).astype(int) + 1
    return [LOW[k] + cell * np.arange(counts[k]) for k in range(3)]


def sculpt():
    """Its corners and its triangles or quads."""
    rough, fine = grid(CELL * COARSE), grid(CELL)
    at = np.stack(np.meshgrid(*rough, indexing="ij"), axis=-1).astype(np.float32)
    blocks = seracs()
    solid = between((cleaved(at, blocks), rough), fine)
    near = np.nonzero((solid < 1.0) & (solid > -NEAR))
    at = np.stack([fine[k][near[k]] for k in range(3)], axis=-1).astype(np.float32)
    solid[near] = worn(at, cleaved(at, blocks))
    solid = eased(np.clip(solid, -3.0, 3.0).astype(np.float32))

    skin = openvdb.FloatGrid(background=3.0)
    skin.copyFromArray(solid)
    points, triangles, quads = skin.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    points = points * CELL + LOW
    faces = [tuple(int(i) for i in face) for face in triangles] + [
        tuple(int(i) for i in face) for face in quads
    ]
    points *= np.array([1.0, 1.0, HIGH / points[:, 2].max()])
    points[:, 1] += -SIDE - points[:, 1].min()
    return points, faces


def shard(index):
    """A lump broken off it, about its middle: its corners and its triangles or quads."""
    seed = SEED + 700 + 31 * index
    rng = np.random.default_rng(seed)
    *size, blocks, faces = SHARDS[index]
    half = np.array(size, dtype=np.float32) * 0.5
    line = [np.arange(-reach - 4 * CHIP, reach + 5 * CHIP, CHIP) for reach in half]
    at = np.stack(np.meshgrid(*line, indexing="ij"), axis=-1).astype(np.float32)
    bent = at + 0.06 * np.stack([fractal(at, 0.7, 2, seed + k) for k in range(3)], axis=-1)
    solid = np.full(at.shape[:-1], 99.0, dtype=np.float32)
    for _ in range(blocks):
        share = 1.0 if blocks == 1 else rng.uniform(0.62, 0.82)
        middle = half * (1.0 - share) * rng.uniform(-1.0, 1.0, 3)
        away = np.full(at.shape[:-1], -99.0, dtype=np.float32)
        for face in range(faces):
            way = rng.normal(size=3)
            if face < 6:
                # Each side of it is cut once, so none runs on.
                way = 0.35 * way / np.linalg.norm(way)
                way[face % 3] += 1.0 if face < 3 else -1.0
            way = (way / np.linalg.norm(way)).astype(np.float32)
            reach = np.linalg.norm(way * half) * share * rng.uniform(0.66, 0.98)
            away = np.maximum(away, (bent - middle) @ way - reach)
        solid = joined(solid, away, 0.01)
    solid = solid + scoops(at, 0.40, 0.20, seed + 11) + scoops(at, 0.16, 0.18, seed + 13)
    skin = openvdb.FloatGrid(background=0.3)
    skin.copyFromArray(np.clip(solid, -0.3, 0.3).astype(np.float32))
    points, triangles, quads = skin.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    points = points * CHIP + np.array([axis[0] for axis in line])
    points = points - (points.min(axis=0) + points.max(axis=0)) / 2
    faces = [tuple(int(i) for i in face) for face in (*triangles, *quads)]
    return points / np.ptp(points, axis=0).max(), faces
