"""What flip.py left in FOLDER made into what the game plays (ADR 0398): assets/film/water/NAME.pour.

    uv run --python 3.12 --with numpy --with scipy --with fast-simplification \\
        tools/film_water/pack.py NAME FOLDER [FACES]

Only what the shot's eye can see is kept, read out of the reel: a cut whose eye moves is packed again.
A frame is its corners (place, normal, speed, foam, how hollow it lies) and faces of three, deflated;
after them come the drops it throws, each with its birth, its way and its size. Of a sea only what
rises off it or foams is kept, each corner told how much of it shows. The client's `intro::torrent`
reads it.
"""

import json
import os
import struct
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from functools import cache

# Ten workers: OpenBLAS would hold over a gigabyte in each for threads they never use.
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
from bodies import AFLOAT, STEM, Going, shot_of, wading  # noqa: E402
from waters import WATERS  # noqa: E402

# How much further than the frame's edge is kept, and how far a face may turn from the eye.
MARGIN, TURNED = 1.18, -0.12
# m/s a byte of speed holds at most.
FASTEST = 16.0
MOST_SPEED = 127.0
# Metres a step of a drop's size is.
GRAIN = 1e-4
# Under this speed (m/s), and as near its level (m), water ahead of it is laid flat.
CALM, LEVEL = (0.10, 0.45), 0.07
# m/s from which water a shot `whitens` has that foam at least.
RUNS = (0.5, 1.6)
# Corners about each its speed is the mean of, so many times over.
EVENS, OVER = 40, 3
# Of what lies about a corner, the water's share from which it is a crest and by which it is one
# whole; and so for its speed (m/s) and its foam.
CREST, FLIES, FROTHS = (0.50, 0.36), (1.6, 4.2), (0.25, 0.7)
# Of a sea: metres it stands off its level and foam it bears from which it shows and by which it is
# whole, metres in from its sides by which it is, and metres it is laid over the game's own.
RISES, WHITENS, SIDES, LIFTS = (0.10, 0.40), (0.12, 0.5), 5.0, 0.06
# A sea's spray lies in its own shade: metres a side of what it is weighed in, how many of them are
# looked through, what a square metre of drops in one takes of the light, and what of it is left to
# those in no light, to those under the open sky and to those the shot's key reaches.
WEIGHED, THROUGH, TAKES, LEFT = 1.0, 12, 0.55, (0.26, 0.30, 0.44)
# Its drops finer than the finest line the client draws (`HAIR` a metre off, at `SEA_FINE` of their
# size; over `CLOTS` they are clots) it draws as thin: under this share of one, fewer stand for all.
HAIR, SEA_FINE, CLOTS, STANDS = 0.0011, 0.4, 0.05, 0.7
# A shot that `frays` its foam has it broken finer than its cells: metres its lumps are wide and
# the share of that they stand out, seconds till they are other lumps, and the foam (0 to 1) from
# which and the speed (m/s) at which they are whole.
LUMPS, ANEW, FRAYS, WHIPS = ((1.7, 0.34), (0.75, 0.36)), 1.5, (0.22, 0.6), (0.4, 3.0)
GRAVITY = 9.81
# A coat of it on who wades breaks off them, or it is a statue of them: metres off their post it is
# one whole and not at all, how far out of it its face looks, and metres over their feet from which.
# And the drops it goes in: so many a square metre of it a frame, and at most.
COATS, OUTWARD, OVER_FEET, SHEDS = (0.36, 0.60), (0.10, 0.50), (0.80, 1.15), (900, 800)
# A lone blob of fewer faces than this is spray: its skin thinned with the rest's, it is a cube.
LONE = 130


class Shot:
    """The eye that sees it at a second of its own, in the water's own space."""

    def __init__(self, told, second):
        self.told, self.starts = shot_of(told, second)
        # A shot told on her of a sea told in the sea's metres.
        self.off = np.array(AFLOAT if told.get("sea") and self.told.get("on") == "her" else 0.0)

    def sees(self, second):
        return self.starts + second < self.told["seconds"]

    def at(self, second):
        """Its place, what it looks at and its degrees, as the client's `Shot::camera` moves it."""
        through = min(max((self.starts + second) / self.told["seconds"], 0.0), 1.0)
        first, last = self.told.get("ease", (0.0, 0.0))
        even = 1.0 / (1.0 - (first + last) * 0.5)
        if through < first:
            share = even * through * through / (2.0 * first)
        elif through > 1.0 - last:
            share = 1.0 - even * (1.0 - through) ** 2 / (2.0 * last)
        else:
            share = even * (through - first * 0.5)

        def along(points):
            points = np.array(points, float)
            if len(points) < 2:
                return points[0]
            place = min(max(share, 0.0), 1.0) * (len(points) - 1)
            at = min(int(place), len(points) - 2)
            t, b, c = place - at, points[at], points[at + 1]
            a = points[at - 1] if at else b * 2.0 - c
            d = points[at + 2] if at + 2 < len(points) else c * 2.0 - b
            bend = (a * 2.0 - b * 5.0 + c * 4.0 - d) * t**2 + (b * 3.0 - a - c * 3.0 + d) * t**3
            return 0.5 * (b * 2.0 + (c - a) * t + bend)

        low, high = self.told["fov"]
        eye, look = along(self.told["eye"]) + self.off, along(self.told["look"]) + self.off
        return eye, look, low + (high - low) * share


class Eye:
    """One shot's; and beside it those of the others the water is seen in at that second."""

    def __init__(self, told, second):
        self.frame(*Shot(told, second).at(second))
        self.others = []
        for name in told.get("also", ()):
            shot = Shot(dict(told, shot=name, starts=0.0, then=()), second)
            if shot.sees(second):
                other = Eye.__new__(Eye)
                other.frame(*shot.at(second))
                other.others = []
                self.others.append(other)

    def frame(self, at, look, fov):
        self.at = at
        self.ahead = (look - self.at) / np.linalg.norm(look - self.at)
        right = np.cross(self.ahead, [0.0, 1.0, 0.0])
        self.right = right / np.linalg.norm(right)
        self.up = np.cross(self.right, self.ahead)
        self.tall = np.tan(np.radians(fov) / 2.0) * MARGIN
        self.wide = self.tall * 16.0 / 9.0

    def frames(self, places, by):
        """Which lie in its frame, or `by` metres out of it, or in another's."""
        seen = self.sees(places, by)
        for other in self.others:
            seen = seen | other.sees(places, by)
        return seen

    def faces_it(self, a, turned):
        """Which faces, by a corner of each and its way out, do not turn from it nor from another."""
        toward = np.sum(turned * (self.at - a), 1)
        long = np.linalg.norm(turned, axis=1) * np.linalg.norm(self.at - a, axis=1)
        faces = toward / np.maximum(long, 1e-12) > TURNED
        for other in self.others:
            faces = faces | other.faces_it(a, turned)
        return faces

    def past(self, places, solid):
        """Which it, or another, sees past what stands in the water."""
        clear = np.ones(len(places), bool)
        for share in np.linspace(0.05, 0.97, 24):
            near = np.maximum(np.linalg.norm(places - self.at, axis=1), 1e-3)
            # From the place toward the eye, no further than she is wide.
            at = places + (self.at - places) * (share * np.minimum(30.0 / near, 1.0))[:, None]
            clear &= solid.off_at(at) > -0.12
        for other in self.others:
            clear = clear | other.past(places, solid)
        return clear

    def sees(self, places, by):
        off = places - self.at
        deep = off @ self.ahead
        within = (deep > -0.2) & (np.abs(off @ self.up) < self.tall * np.maximum(deep, 0.0) + by)
        return within & (np.abs(off @ self.right) < self.wide * np.maximum(deep, 0.0) + by)

    def pressed(self, places):
        """Laid out as large as it looks, so that what is near keeps more faces than what is far."""
        off = places - self.at
        far = np.maximum(off @ self.ahead, -0.7) + 1.0
        return np.stack([off @ self.right / far, off @ self.up / far, np.log(far)], 1)

    def unpressed(self, laid):
        far = np.exp(laid[:, 2:3])
        aside = laid[:, :1] * far * self.right + laid[:, 1:2] * far * self.up
        return self.at + aside + (far - 1.0) * self.ahead


class Standing:
    """What stands in a sea that streams: metres off its face."""

    def __init__(self, told):
        self.volume, (self.place, _) = Going(told, STEM).volume, Going(told, STEM).at(0.0)

    def off_at(self, places):
        from scipy.ndimage import map_coordinates

        own = (places - self.place - self.volume.low) / self.volume.step
        return map_coordinates(self.volume.off, own.T, order=1, mode="nearest")


@cache
def standing(name):
    return Standing(WATERS[name])


def water_of(name, folder):
    with open(os.path.join(folder, "water.json")) as file:
        water = json.load(file)
    water["fastest"] = WATERS[name].get("told_to", FASTEST)
    return water


def lone(places, faces):
    """Which faces are of blobs that small, joined to nothing else."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components

    from_, to = faces[:, [0, 1]].ravel(), faces[:, [1, 2]].ravel()
    joins = coo_matrix((np.ones(len(from_), bool), (from_, to)), (len(places), len(places)))
    of = connected_components(joins, directed=False)[1][faces[:, 0]]
    return np.bincount(of)[of] < LONE


@cache
def waders(name):
    return wading(WATERS[name])


def coats(name, places, normals, second):
    """How far each corner is of a coat on who wades there, 0 to 1."""
    coat = np.zeros(len(places), np.float32)
    for walk in waders(name):
        if not walk.begins <= second < walk.ends:
            continue
        off = places - walk.at(second).astype(np.float32)
        up = off[:, 1].copy()
        off[:, 1] -= np.clip(up, 0.0, walk.high)
        far = np.maximum(np.linalg.norm(off, axis=1), 1e-6)
        near = 1.0 - eased(far - walk.round, COATS)
        outward = eased(np.sum(off * normals, 1) / far, OUTWARD)
        coat = np.maximum(coat, near * outward * eased(up, OVER_FEET))
    return coat


def shed(skin, coat, index, water):
    """What such a coat goes in: drops thrown off who it was on."""
    places, faces, normals, speeds, _ = skin
    if len(faces) == 0:
        return []
    a, b, c = (places[faces[:, k]] for k in range(3))
    odds = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1) * coat[faces].mean(1)
    rng = np.random.default_rng(1915 + index)
    count = min(rng.poisson(SHEDS[0] * odds.sum()), SHEDS[1])
    if count == 0:
        return []
    at, out, goes = picked(rng, faces, odds, count, places, normals, speeds)
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    goes = goes * rng.uniform(0.6, 1.1, (count, 1)) + out * (2.4 * rng.random((count, 1)) ** 2)
    goes += rng.normal(0.0, 0.5, (count, 3))
    size = 0.004 + 0.020 * rng.random(count) ** 3
    return [told_of(rng, index, water, at, goes, size, np.ones(count))]


def frame_of(name, folder, index, faces_most):
    import fast_simplification
    from scipy.spatial import cKDTree

    told = WATERS[name]
    water = water_of(name, folder)
    till, spitting = told.get("spits", (0.0, {}))
    spits = index / water["fps"] < till
    if spits:
        told = {**told, **spitting}
    eye = Eye(told, index / water["fps"])
    streams = np.array(told.get("streams", (0.0, 0.0, 0.0)), np.float32)
    with np.load(os.path.join(folder, f"{index:04d}.npz")) as frame:
        places, faces, normals, speeds, torn = (
            frame[k] for k in ("corners", "faces", "normals", "goes", "drops")
        )
        shares = np.stack([frame["foam"], frame["hollow"]], 1)
    if STEM in told.get("moves", ()):
        seen = eye.past(places, standing(name))
        faces = faces[seen[faces].any(1)]
        torn = torn[eye.past(torn[:, :3], standing(name))]
    # The solver leaves a body's wake bare: a black hole in all that is white about it.
    runs = eased(np.linalg.norm(speeds - streams, axis=1), RUNS) * told.get("whitens", 0.0) * 255.0
    if "laced" in told:
        begins, by, least = told["laced"]
        runs = np.maximum(runs, eased(index / water["fps"], (begins, by)) * least * 255.0)
    shares[:, 0] = np.maximum(shares[:, 0], runs.astype(np.uint8))
    if "rests" in told:
        # What a hull has left behind it lay as white as what it beats, in one strip as long as its way.
        still = eased(np.linalg.norm(speeds - streams, axis=1), told["rests"])
        shares[:, 0] = (shares[:, 0] * still).astype(np.uint8)
    apart = lone(places, faces)
    blobs, faces = faces[apart & eye.frames(places, 0.25)[faces].any(1)], faces[~apart]
    drops = crested(told, (places, blobs, normals / 127.0, speeds, shares / 255.0), index, water)
    if waders(name) and not told.get("sea"):
        coat = coats(name, places, normals / 127.0, index / water["fps"])
        drops += shed((places, faces, normals / 127.0, speeds, None), coat, index, water)
        shares = np.concatenate([shares, ((1.0 - coat) * 255.0).astype(np.uint8)[:, None]], 1)
    if told.get("sea"):
        shares, faces = shown(told, places, shares, faces, water)
        places = places + np.float32([0.0, LIFTS, 0.0])
        if "highest" in told:
            places[:, 1] = pressed_under(places[:, 1], told["highest"])
        if "airs" in told:
            gone = in_the_air(told, places, speeds, index / water["fps"])
            flung = faces[(gone > 0.1)[faces].any(1)]
            drops += shredded(told, (places, flung, normals / 127.0, speeds, gone), index, water)
            shares[:, -1] = (shares[:, -1] * (1.0 - gone)).astype(shares.dtype)
            faces = faces[(gone < 0.98)[faces].any(1)]
    if told.get("frays") and len(faces):
        faces = faces[eye.frames(places, 1.0)[faces].any(1)]
        skin = halved(places, faces, speeds, shares)
        torn_up = frayed(told["frays"], *skin, index / water["fps"], streams)
        places, faces, normals, speeds, shares = torn_up
    drops += thrown(told, torn, eye, index, water)
    faces = faces[eye.frames(places, 0.25)[faces].any(1)]
    skin = (places, faces, normals / 127.0, speeds, shares / 255.0)
    drops += crested(told, skin, index, water) + frothed(told, skin, eye, index, water)
    a, b, c = (places[faces[:, k]] for k in range(3))
    turned = np.cross(b - a, c - a)
    if np.sum(turned * normals[faces[:, 0]].astype(float)) < 0.0:
        faces, turned = faces[:, ::-1], -turned
    faces = faces[eye.faces_it(a, turned)]
    if spits or len(np.unique(faces)) <= EVENS:
        return b"", 0, 0, drops
    used, faces = np.unique(faces, return_inverse=True)
    faces = faces.reshape(-1, 3).astype(np.int32)
    places, normals = places[used].astype(float), normals[used] / 127.0
    speeds, shares = speeds[used].astype(float), shares[used] / 255.0

    # What stands still ahead of it is level: the solver's own jitter would shimmer in its mirror.
    level = told.get("level")
    if level is not None:
        moves = (np.linalg.norm(speeds, axis=1) - CALM[0]) / (CALM[1] - CALM[0])
        stands = np.abs(places[:, 1] - level) / LEVEL - 0.5
        rough = np.clip(np.maximum(moves, stands), 0.0, 1.0)[:, None]
        places[:, 1:2] = level + (places[:, 1:2] - level) * rough
        normals = np.array([0.0, 1.0, 0.0]) + (normals - [0.0, 1.0, 0.0]) * rough
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)

    thin = places
    if len(faces) > faces_most:
        laid, faces = fast_simplification.simplify(
            eye.pressed(places).astype(np.float32), faces, target_count=faces_most, agg=3
        )
        thin = eye.unpressed(laid.astype(float))
    # Its speeds evener than its shape: its foam's picture is carried by them, and would shear.
    tree = cKDTree(places)
    if len(faces) and (np.linalg.norm(speeds, axis=1) > CALM[1]).any():
        _, about = tree.query(places, k=EVENS)
        for _ in range(OVER - 1):
            speeds = speeds[about].mean(1)
    _, nearest = tree.query(thin, k=EVENS)
    turn = normals[nearest[:, :4]].mean(1)
    turn /= np.maximum(np.linalg.norm(turn, axis=1, keepdims=True), 1e-9)
    shares = shares[nearest[:, :4]].mean(1)
    # Thinned, a face in a fold may come out turned about: drawn from its front alone, it is a hole.
    a, b, c = (thin[faces[:, k]] for k in range(3))
    about = np.sum(np.cross(b - a, c - a) * turn[faces].sum(1), 1) < 0.0
    faces[about] = faces[about][:, ::-1]
    made = packed(water, thin, turn, speeds[nearest].mean(1), shares, faces)
    return made, len(thin), len(faces), drops


def pressed_under(up, highest):
    """Heights over the sea, the more pressed the higher they are: froth that high falls in on itself."""
    return np.where(up > 0.0, highest * np.tanh(up / highest), up).astype(np.float32)


def noise(at, seed):
    """Perlin's, about -0.7 to 0.7."""
    cell = np.floor(at)
    inside = (at - cell).astype(np.float32)
    cell = cell.astype(np.int64)
    share = inside * inside * inside * (inside * (inside * 6.0 - 15.0) + 10.0)
    out = np.zeros(len(at), np.float32)
    for corner in np.ndindex(2, 2, 2):
        mixed = np.full(len(at), seed * 2654435761 & 0xFFFFFFFF, np.int64)
        weight = np.ones(len(at), np.float32)
        for axis, prime in enumerate((73856093, 19349663, 83492791)):
            mixed ^= (cell[:, axis] + corner[axis]) * prime
            weight *= share[:, axis] if corner[axis] else 1.0 - share[:, axis]
        mixed = ((mixed ^ (mixed >> 13)) * 1274126177) & 0xFFFFFFFF
        mixed ^= mixed >> 16
        # Along one of a cube's twelve edges.
        first, second = np.where(mixed & 1, 1.0, -1.0), np.where(mixed & 2, 1.0, -1.0)
        axis = (mixed >> 2) % 3
        off = inside - np.array(corner, np.float32)
        out += weight * (
            first * np.where(axis == 0, off[:, 1], off[:, 0])
            + second * np.where(axis == 2, off[:, 1], off[:, 2])
        )
    return out


def halved(places, faces, speeds, shares):
    """The same skin of faces a quarter as large, and no corner of none."""
    used, faces = np.unique(faces, return_inverse=True)
    faces = faces.reshape(-1, 3)
    places, speeds, shares = places[used], speeds[used], shares[used]
    sides = np.sort(faces[:, [[0, 1], [1, 2], [2, 0]]].reshape(-1, 2), axis=1)
    sides, of = np.unique(sides, axis=0, return_inverse=True)
    a, b, c = (of.reshape(-1, 3) + len(places)).T
    x, y, z = faces.T
    faces = np.concatenate([np.stack(f, 1) for f in ((x, a, c), (y, b, a), (z, c, b), (a, b, c))])

    def with_middles(told):
        told = told.astype(np.float32)
        return np.concatenate([told, told[sides].mean(1)])

    return with_middles(places), faces, with_middles(speeds), with_middles(shares)


def facing(places, faces):
    """Each corner's normal, by the faces about it."""
    a, b, c = (places[faces[:, k]] for k in range(3))
    turned = np.cross(b - a, c - a)
    normals = np.stack(
        [
            sum(np.bincount(faces[:, k], turned[:, axis], len(places)) for k in range(3))
            for axis in range(3)
        ],
        1,
    )
    return normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)


def frayed(much, places, faces, speeds, shares, second, streams):
    """Its foam torn into ridges that go along with it, and are others after a while."""
    normals = facing(places, faces)
    if np.mean(normals[:, 1]) < 0.0:
        normals = -normals
    foam = eased(shares[:, 0] / 255.0, FRAYS)
    whips = 0.35 + 0.65 * eased(np.linalg.norm(speeds - streams, axis=1), WHIPS)
    outward = normals + np.float32([0.0, 0.7, 0.0])
    stands, pits = np.zeros(len(places), np.float32), np.zeros(len(places), np.float32)
    for octave, (wide, high) in enumerate(LUMPS):
        ridge, weighs = np.zeros(len(places), np.float32), 0.0
        for half in (0.0, 0.5):
            round_, share = divmod(second / ANEW + half, 1.0)
            weight = 1.0 - abs(2.0 * share - 1.0)
            # Where it was in the middle of its round, or is to be.
            was = (places - speeds * ((share - 0.5) * ANEW)) / wide
            found = noise(was, int(round_) * 2 + int(half * 2) + octave * 7919 + 1)
            ridge += weight * np.clip(1.0 - np.abs(found) / 0.34, 0.0, 1.0) ** 1.5
            weighs += weight * weight
        ridge = (ridge - 0.42) / np.sqrt(weighs) + 0.42
        stands += wide * high * (ridge - 0.42)
        pits += 0.5 * (0.42 - ridge)
    places = places + outward * (much * stands * foam * whips)[:, None]
    shares = shares.copy()
    shares[:, 1] = np.clip(shares[:, 1] + 95.0 * pits * foam, 0.0, 255.0)
    normals = facing(places, faces)
    if np.mean(normals[:, 1]) < 0.0:
        normals = -normals
    return places, faces, np.round(normals * 127.0), speeds, shares


def shown(told, places, shares, faces, water):
    """Of a sea, how much of each corner shows: with it their shares, and the faces that do at all."""
    low, high = np.array(water["low"]), np.array(water["high"])
    aside = np.minimum(places - low, high - places)[:, [0, 2]].min(1)
    rises = eased(places[:, 1], told.get("stands", RISES))
    whitens = eased(shares[:, 0] / 255.0, WHITENS)
    shows = np.maximum(rises, whitens * eased(places[:, 1], told.get("lies", (-0.4, -0.1))))
    shows *= eased(aside, (0.5, SIDES))
    shares = np.concatenate([shares, (shows * 255.0)[:, None]], 1)
    return shares, faces[(shows > 0.02)[faces].any(1)]


def in_the_air(told, places, speeds, second):
    """Of each corner how far it is spray: thrown over `airs` metres its skin is rags, then nothing."""
    low, high = told["airs"][:2]
    # The rags go with the water they are of.
    was = places - speeds * (0.6 * second)
    torn = 1.5 * noise(was / 2.6, 31) + 0.8 * noise(was / 0.9, 47)
    return eased(places[:, 1] + 0.30 * (high - low) * torn, (low, high))


def shredded(told, skin, index, water):
    """The drops that water is thrown so high is, in place of the skin it had."""
    places, faces, normals, speeds, gone = skin
    if len(faces) == 0:
        return []
    a_metre, most = told["airs"][2:]
    a, b, c = (places[faces[:, k]] for k in range(3))
    odds = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1) * gone[faces].mean(1)
    rng = np.random.default_rng(1915 + index)
    count = min(rng.poisson(a_metre * odds.sum()), most)
    if count == 0:
        return []
    at, out, goes = picked(rng, faces, odds, count, places, normals, speeds)
    grows = told.get("grows", 1.0)
    # From all through it, and going its own way a little.
    at = at - out * (0.16 * grows * rng.random((count, 1)))
    goes = goes * (1.0 + 0.16 * rng.normal(0.0, 1.0, (count, 1)))
    goes += rng.normal(0.0, 1.0, (count, 3)) * (0.25 + 0.65 * rng.random((count, 1))) * grows**0.5
    size = grows * (0.005 + 0.021 * rng.random(count) ** 3)
    return [told_of(rng, index, water, at, goes, size, np.ones(count))]


def eased(value, span):
    share = np.clip((value - span[0]) / (span[1] - span[0]), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


def thrown(told, torn, eye, index, water):
    """The drops of a frame that are drawn: those in it, the near ones first."""
    torn = torn[eye.frames(torn[:, :3], 0.6) & (np.linalg.norm(torn[:, 3:], axis=1) > 0.8)]
    grows = told.get("grows", 1.0)
    most = told.get("drops_most", 500)
    rng = np.random.default_rng(1912 + index)
    if len(torn) > most:
        odds = 1.0 / np.maximum(np.linalg.norm(torn[:, :3] - eye.at, axis=1), 0.6) ** 1.5
        torn = torn[rng.choice(len(torn), most, replace=False, p=odds / odds.sum())]
    if len(torn) == 0:
        return []
    size = grows * (0.006 + 0.022 * rng.random(len(torn)) ** 3)
    return [told_of(rng, index, water, torn[:, :3], torn[:, 3:], size, np.ones(len(torn)))]


def told_of(rng, index, water, at, goes, size, light):
    """Of each thrown: its birth within the frame, its place, its way, its size and how lit it is."""
    born = (index - rng.random(len(at))) / water["fps"]
    return np.concatenate([born[:, None], at, goes, size[:, None], light[:, None]], 1).astype(
        np.float32
    )


def picked(rng, faces, odds, count, *parts):
    """So many places on a skin, by its faces' odds, and what each part of it is there."""
    of = faces[rng.choice(len(faces), count, p=odds / odds.sum())]
    mix = rng.dirichlet((1.0, 1.0, 1.0), count)[..., None]
    return [(part[of] * mix).sum(1) for part in parts]


def frothed(told, skin, eye, index, water):
    """Its froth as soft lumps riding it, as large and as many wherever it is seen; sizes are below nought."""
    places, faces, normals, speeds, shares = skin
    most = told.get("froths", 900)
    if len(faces) == 0 or most == 0:
        return []
    a, b, c = (places[faces[:, k]] for k in range(3))
    turned = np.cross(b - a, c - a)
    far = np.maximum(np.linalg.norm(places - eye.at, axis=1), 0.8)
    seen = np.abs(np.sum(turned * (eye.at - a), 1)) / far[faces[:, 0]] ** 3
    white, hollow = shares.T[:2]
    fast = np.linalg.norm(speeds - np.float32(told.get("streams", (0.0, 0.0, 0.0))), axis=1)
    froths = eased(white, (0.35, 0.8)) * eased(fast, (0.6, 2.0))
    odds = seen * froths[faces].mean(1) * eye.frames(a, 0.3)
    odds *= eased(far[faces[:, 0]], told.get("froths_from", (0.0, 1e-3)))
    if odds.sum() <= 0.0:
        return []
    rng = np.random.default_rng(1914 + index)
    count = min(int(told.get("froths_dense", 1100) * odds.sum()), most)
    if count == 0:
        return []
    at, out, goes, deep = picked(rng, faces, odds, count, places, normals, speeds, hollow[:, None])
    off = np.linalg.norm(at - eye.at, axis=1)
    # As wide as told far off, and finer near the lens, where a lump that large is a ball of wool.
    far = told.get("froths_far", 0.024)
    least = told.get("froths_least", 0.035)
    wide = np.minimum(told.get("froths_wide", np.inf), least + far * off)
    size = wide * (0.7 + 0.9 * rng.random(count) ** 2)
    at = at + out * (size * (0.35 * rng.random(count) - 0.12))[:, None]
    light = 1.0 - 0.62 * eased(deep[:, 0], (0.42, 0.76))
    return [told_of(rng, index, water, at, goes, -size, light)]


def crested(told, skin, index, water):
    """What its crests throw that is finer than its cells: drops, and clots of them (over 5 cm)."""
    places, faces, normals, speeds, shares = skin
    if len(faces) == 0:
        return []
    a, b, c = (places[faces[:, k]] for k in range(3))
    area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
    # Large waters break alike at speeds that go by their size's root.
    grows = told.get("grows", 1.0)
    quicker = grows**0.5
    fast = (
        np.linalg.norm(speeds - np.float32(told.get("streams", (0.0, 0.0, 0.0))), axis=1) / quicker
    )
    white, hollow = shares.T[:2]
    lively = eased(hollow, CREST) * eased(fast, FLIES) * eased(white, FROTHS)
    odds = area * lively[faces].mean(1)
    rng = np.random.default_rng(1913 + index)
    made = []
    for kind, (a_second, most) in enumerate(
        (told.get("sprays", (900, 700)), told.get("clots", (60, 50)))
    ):
        count = min(rng.poisson(a_second * odds.sum()), most)
        if count == 0:
            continue
        at, out, goes = picked(rng, faces, odds, count, places, normals, speeds)
        out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
        share = rng.random((count, 1))
        flung = 0.2 + (1.6 - 0.7 * kind) * rng.random((count, 1)) ** 2
        goes = goes * (1.0 + 0.35 * share) + out * (flung * quicker)
        goes += rng.normal(0.0, (0.45 - 0.2 * kind) * quicker, (count, 3))
        if kind:
            size = 0.07 + 0.22 * rng.random(count) ** 2
        else:
            size = 0.005 + 0.024 * rng.random(count) ** 3
        size *= grows
        made.append(told_of(rng, index, water, at, goes, size, np.ones(count)))
    return made


def leaning(turn):
    """A normal as its place on an octahedron, two bytes."""
    x, y, z = (turn / np.maximum(np.abs(turn).sum(1, keepdims=True), 1e-9)).T
    folds = y < 0.0
    fx = np.where(folds, (1.0 - np.abs(z)) * np.where(x < 0.0, -1.0, 1.0), x)
    fz = np.where(folds, (1.0 - np.abs(x)) * np.where(z < 0.0, -1.0, 1.0), z)
    return np.round(np.stack([fx, fz], 1) * 127.0).astype(np.int8)


def bytes_of(column, wide):
    """Each less the one before, its sign last, low bytes and then high: corners lie by neighbours."""
    kind, sign, whole = (np.int16, 15, 0xFFFF) if wide else (np.int8, 7, 0xFF)
    step = np.diff(column.astype(np.int64), prepend=0).astype(kind).astype(np.int64)
    step = ((step << 1) ^ (step >> sign)) & whole
    low = (step & 255).astype(np.uint8).tobytes()
    return low + (step >> 8).astype(np.uint8).tobytes() if wide else low


def fanned(faces, corners, keeps=24):
    """The faces in fans, each about a corner lately met (Tipsify), so most of their corners are near."""
    flat = faces.ravel()
    of = (np.argsort(flat, kind="stable") // 3).tolist()
    ends = np.concatenate([[0], np.cumsum(np.bincount(flat, minlength=corners))]).tolist()
    left = np.diff(ends).tolist()
    told = faces.tolist()
    done, met = bytearray(len(told)), [-keeps - 1] * corners
    order, lately, clock, start = [], [], 0, 0
    about = told[0][0]
    while about >= 0:
        near = []
        for face in of[ends[about] : ends[about + 1]]:
            if done[face]:
                continue
            done[face] = 1
            order.append(face)
            for corner in told[face]:
                near.append(corner)
                left[corner] -= 1
                if clock - met[corner] > keeps:
                    met[corner] = clock
                    clock += 1
        lately += near
        best, about = -1, -1
        for corner in near:
            if left[corner] > 0:
                age = clock - met[corner]
                worth = age if age + 2 * left[corner] <= keeps else 0
                if worth > best:
                    best, about = worth, corner
        while about < 0 and lately:
            corner = lately.pop()
            if left[corner] > 0:
                about = corner
        while about < 0 and start < corners:
            if left[start] > 0:
                about = start
            start += 1
    return faces[order]


def packed(water, places, turn, goes, shares, faces):
    order = fanned(faces, len(places)).ravel()
    first = np.full(len(places), -1, np.int64)
    seen, at = np.unique(order, return_index=True)
    keep = seen[np.argsort(at)]
    first[keep] = np.arange(len(keep))
    faces = first[order]
    low, high = np.array(water["low"]) - 0.25, np.array(water["high"]) + 0.25
    place = np.round(np.clip((places[keep] - low) / (high - low), 0.0, 1.0) * 65535.0)
    turn = leaning(turn[keep])
    goes = np.round(np.clip(goes[keep] / water["fastest"], -1.0, 1.0) * MOST_SPEED)
    shares = np.round(np.clip(shares[keep], 0.0, 1.0) * 255.0)
    out = [struct.pack("<II", len(keep), len(faces) // 3)]
    out += [bytes_of(place[:, k], True) for k in range(3)]
    out += [bytes_of(turn[:, k], False) for k in range(2)]
    out += [bytes_of(goes[:, k], False) for k in range(3)]
    out += [bytes_of(share, False) for share in shares.T]
    # A corner not met before is nought, one met so many corners back is that many.
    met = np.maximum.accumulate(np.concatenate([[0], faces + 1]))[:-1]
    back = np.where(faces >= met, 0, met - faces).astype(np.uint32)
    small = back < 255
    out.append(np.where(small, back, 255).astype(np.uint8).tobytes())
    out.append(back[~small].astype("<u2").tobytes())
    return zlib.compress(b"".join(out), 9)


def scattered(water, drops):
    """All the drops, column by column: the frame each comes in and how much before it, and the rest."""
    low, high = np.array(water["low"]) - 0.25, np.array(water["high"]) + 0.25
    late = drops[:, 0].astype(float) * water["fps"]
    # One born on a frame's own instant may round into the next.
    order = np.argsort(np.ceil(late), kind="stable")
    drops, late = drops[order], late[order]
    frame = np.ceil(late)
    place = np.round(np.clip((drops[:, 1:4] - low) / (high - low), 0.0, 1.0) * 65535.0)
    goes = np.round(np.clip(drops[:, 4:7] / water["fastest"], -1.0, 1.0) * MOST_SPEED)
    out = [bytes_of(frame, True), bytes_of(np.round((frame - late) * 255.0), False)]
    out += [bytes_of(place[:, k], True) for k in range(3)]
    out += [bytes_of(goes[:, k], False) for k in range(3)]
    out += [bytes_of(np.round(drops[:, 7] / GRAIN), True)]
    out += [bytes_of(np.round(np.clip(drops[:, 8], 0.0, 1.0) * 255.0), False)]
    return zlib.compress(b"".join(out), 9)


def flown(drops, second):
    """Where drops are at a second: each falls from where it was thrown."""
    gone = second - drops[:, 0:1].astype(float)
    falls = np.where(drops[:, 7:8] > 0.0, 0.5 * GRAVITY * gone * gone, 0.0)
    return drops[:, 1:4] + drops[:, 4:7] * gone - falls * [0.0, 1.0, 0.0]


def lasting(drops):
    """Seconds each of a sea's is in the air."""
    up = drops[:, 5].astype(float)
    lasts = (up + np.sqrt(up * up + 2.0 * GRAVITY * np.maximum(drops[:, 2], 0.35))) / GRAVITY
    return np.where(drops[:, 7] > 0.0, np.minimum(lasts, 3.2), 0.5)


def shaded(told, water, drops):
    """Of a sea, each drop's share of the light, by all the spray about it half its way through."""
    low, high = np.array(water["low"]) - 2.0, np.array(water["high"]) + 14.0
    shape = np.ceil((high - low) / WEIGHED).astype(int)
    key = np.array(shot_of(told)[0]["looks"]["key"]["from"], float)
    ways = [np.array([0.0, 1.0, 0.0]), key / np.linalg.norm(key)]
    lasts = lasting(drops)
    middle = drops[:, 0] + 0.4 * lasts
    drops = drops.copy()
    for index in range(int(np.ceil(middle.max() * water["fps"])) + 1):
        second = index / water["fps"]
        now = np.abs(middle - second) <= 0.5 / water["fps"]
        if not now.any():
            continue
        alive = (drops[:, 0] <= second) & (drops[:, 0] + lasts > second)
        cells = np.floor((flown(drops[alive], second) - low) / WEIGHED).astype(int)
        held = ((cells >= 0) & (cells < shape)).all(1)
        weighs = np.zeros(shape)
        np.add.at(weighs, tuple(cells[held].T), drops[alive][held, 7] ** 2)
        at = (flown(drops[now], second) - low) / WEIGHED
        shares = []
        for way in ways:
            crossed = np.zeros(len(at))
            for step in range(1, THROUGH + 1):
                there = np.floor(at + way * step).astype(int)
                held = ((there >= 0) & (there < shape)).all(1)
                crossed[held] += weighs[tuple(there[held].T)]
            shares.append(np.exp(-TAKES * crossed))
        lit = LEFT[0] + LEFT[1] * shares[0] + LEFT[2] * shares[1]
        drops[now, 8] *= lit
    return drops


def thinned(told, water, drops):
    """Of a sea, the drops too fine to be seen one by one made fewer, and those left as much larger."""
    middle = drops[:, 0] + 0.4 * lasting(drops)
    at = flown(drops, middle[:, None])
    far = np.full(len(drops), np.inf)
    frames = np.round(middle * water["fps"]).astype(int)
    for index in np.unique(frames):
        now = frames == index
        eye = Eye(told, index / water["fps"])
        for one in (eye, *eye.others):
            far[now] = np.minimum(far[now], np.linalg.norm(at[now] - one.at, axis=1))
    whole = STANDS * HAIR * far / SEA_FINE
    fine = (drops[:, 7] > 0.0) & (drops[:, 7] < whole)
    left = np.random.default_rng(1916).random(len(drops)) * whole < drops[:, 7]
    drops = drops.copy()
    drops[fine, 7] = np.minimum(whole, 0.99 * CLOTS * told["grows"])[fine]
    return drops[~fine | left]


def main():
    name, folder = sys.argv[1:3]
    faces_most = int(sys.argv[3]) if len(sys.argv) > 3 else WATERS[name].get("faces", 24000)
    water = water_of(name, folder)
    water["frames"] = min(water["frames"], WATERS[name].get("frames", water["frames"]))
    told = zip(*((name, folder, k, faces_most) for k in range(water["frames"])))
    with ProcessPoolExecutor(10) as pool:
        made = list(pool.map(frame_of, *told))
    drops = [some for *_, thrown in made for some in thrown]
    drops = np.concatenate(drops) if drops else np.zeros((0, 9), np.float32)
    if WATERS[name].get("sea"):
        drops = thinned(WATERS[name], water, shaded(WATERS[name], water, drops))
    head = dict(fps=water["fps"], fastest=water["fastest"], frames=[len(f) for f, *_ in made])
    if WATERS[name].get("sea"):
        head.update(sea=True, grows=WATERS[name]["grows"])
    elif waders(name):
        head.update(shows=True)
    head.update(drops=len(drops), low=[float(v) - 0.25 for v in water["low"]])
    head["high"] = [float(v) + 0.25 for v in water["high"]]
    lies = []
    for k in range(water["frames"]):
        with np.load(os.path.join(folder, f"{k:04d}.npz")) as frame:
            lies.append(frame["floats"])
    # By thing and then by frame: its middle, and its turn (x y z w).
    head["floats"] = np.round(np.stack(lies, 1).astype(float), 4).tolist()
    head = json.dumps(head).encode()
    out = os.path.join(ROOT, "assets/film/water", f"{name}.pour")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    # The studio reads it again as soon as it changes, so it changes whole.
    with open(out + ".part", "wb") as file:
        file.write(b"POUR" + struct.pack("<I", len(head)) + head)
        for frame, *_ in made:
            file.write(frame)
        file.write(scattered(water, drops))
    os.replace(out + ".part", out)
    corners, faces = (np.array([m[k] for m in made]) for k in (1, 2))
    print(f"{name}: {len(made)} frames, {corners.mean():.0f} corners, {faces.mean():.0f} faces")
    print(
        f"{len(drops)} drops, {int((drops[:, 7] > 0.05).sum())} clots, {int((drops[:, 7] < 0).sum())} froth, {os.path.getsize(out) / 1e6:.1f} MB"
    )


if __name__ == "__main__":
    main()
