"""Hair in locks over a head's own (ADR 0400): each a strip the shader parts into hairs.

A head of hair is a shell, and close to it is a cap. Here locks are laid over it the way it is
combed: from the skin a little before its line, so that has no edge, over it to where they are put
up or run out. A lock's u is its own number and how far across it, its v how far from its root;
drawing it cuts that into hairs (figure_detail.wgsl's `strands_parted`).
"""

import math
import os

import bmesh
import bpy
import numpy as np
from film_wear import Belt, four
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from rework import BAND_GAP, HAIR_PRESSED, Head, Skin, there

# After a style's name, and their slot.
LOCKS = "Locks"
# After a style's name, before that: as the sea left it. Only these two are ever in it.
SOAKED = "Soaked"
IN_THE_SEA = ("slender", "person")
# A face's own brows, over those painted on it.
BROWS = "BrowLocks"
MOUSTACHE = "MoustacheLocks"
# Each man's own: metres from under his nose to its end, how thin it is kept, and how long grown.
MOUSTACHES = {
    "person": (0.0290, 0.16, 0.72),
    "slight": (0.0330, 0.06, 0.86),
    "stout": (0.0385, -0.06, 1.20),
}
# What its hanks are told round: a head's middle, seen from above.
AXIS = np.array([0.0, -0.050, 0.0])
# Metres a lock stands off what it lies on, at the least.
CLOSE = 0.0004
PICTURES = os.path.join(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
    "assets/textures/figure_%s/base_color.png",
)
# Metres under which a lock would be a chip, and is left out.
SHORTEST = 0.009
# Metres a sheet stands off the skin at the least.
OVER_SKIN = 0.0009
# Metres round a hole in a sheet, up to which it is no edge of it.
PINHOLE = 0.1
# From this v on the hairs of a lock have begun to run out: a thin one is only that end of it.
THIN = 0.62
# Over its v: hair too short for water to draw together.
SHORT = 2.0
# Metres one the water holds to a face stands off it: nearer, a side of it goes under and breaks it.
OVER_BROW = (0.0008, 0.0016)
# Hers, whose brow lifts by most of that as she grieves.
OVER_HERS = (0.0020, 0.0034)
# The share of a lock's hairs that a strip of a hairline has.
FEW = 0.28
# Metres in from an ear's outline a lock may still end, behind its rim; and under its top, whiskers.
EAR_RIM = 0.0035
WHISKERS_TO = 0.046
# Hair wound up for the night comes out in waves: metres from one to the next, how high, how far aside (rad).
WAVES, WAVED, SWAYED = 0.036, 0.0015, 0.32


def unit(rows):
    return rows / np.maximum(np.linalg.norm(rows, axis=-1, keepdims=True), 1e-9)


def level(rows, normals):
    """What of each lies along the surface there."""
    return unit(rows - normals * np.sum(rows * normals, axis=-1, keepdims=True))


def turned(rows, about, angles):
    c, s = np.cos(angles)[:, None], np.sin(angles)[:, None]
    along = np.sum(rows * about, axis=-1, keepdims=True)
    return rows * c + np.cross(about, rows) * s + about * along * (1.0 - c)


def eased(low, high, at):
    share = np.clip((at - low) / (high - low), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


class Sheet:
    """A surface to lay locks over: the nearest place on it, and which way that faces, rounded off."""

    def __init__(self, points, tris, soft):
        self.points = np.array(points, dtype=np.float64)
        self.tris, self.soft = np.array(tris, dtype=np.int64), soft
        self.tree = BVHTree.FromPolygons([Vector(p) for p in self.points], self.tris.tolist())
        a, b, c = (self.points[self.tris[:, i]] for i in range(3))
        self.areas = np.cross(b - a, c - a)
        ways = np.zeros_like(self.points)
        for i in range(3):
            np.add.at(ways, self.tris[:, i], self.areas)
        self.ways = unit(ways)

    def weights(self, at):
        off = (
            np.sum(at**2, axis=1)[:, None] + np.sum(self.points**2, axis=1) - 2 * at @ self.points.T
        )
        return np.exp(-0.5 * (off - off.min(axis=1, keepdims=True)) / self.soft**2)

    def nearest(self, at):
        on = np.array([self.tree.find_nearest(Vector(p))[0] for p in at])
        return on, unit(self.weights(on) @ self.ways)

    def scattered(self, count, rng):
        """Places all over it, as many to any part of it as to another as large."""
        a, b, c = (self.points[self.tris[:, i]] for i in range(3))
        areas = np.linalg.norm(self.areas, axis=1)
        which = rng.choice(len(self.tris), count, p=areas / areas.sum())
        u, v = np.sqrt(rng.random(count))[:, None], rng.random(count)[:, None]
        return a[which] * (1 - u) + b[which] * (u * (1 - v)) + c[which] * (u * v)

    def edges(self):
        sides = np.concatenate([self.tris[:, [0, 1]], self.tris[:, [1, 2]], self.tris[:, [2, 0]]])
        sides, faces = np.unique(np.sort(sides, axis=1), axis=0, return_counts=True)
        return sides, faces == 1

    def loops(self):
        """Its open sides, the loop each is in, by one of its places, and how long that is (m)."""
        sides, open_ = self.edges()
        sides = sides[open_]
        loop = np.arange(len(self.points))
        while True:
            least = loop.copy()
            for a, b in (sides.T, sides.T[::-1]):
                np.minimum.at(least, a, loop[b])
            if (least == loop).all():
                break
            loop = least
        long = np.linalg.norm(self.points[sides[:, 0]] - self.points[sides[:, 1]], axis=1)
        loop = loop[sides[:, 0]]
        return sides, loop, np.bincount(loop, long, len(self.points))[loop]

    def rim(self):
        sides, _, long = self.loops()
        return self.points[sides[long > PINHOLE]]

    def closed(self):
        """With its pinholes filled, each to its middle."""
        points, tris = [self.points], [self.tris]
        sides, loop, long = self.loops()
        for of in np.unique(loop[long <= PINHOLE]):
            a, b = sides[loop == of].T
            middle = self.points[np.concatenate([a, b])].mean(axis=0)
            faces = np.cross(self.points[b] - self.points[a], middle - self.points[a])
            back = np.sum(faces * (self.ways[a] + self.ways[b]), axis=1) < 0.0
            a, b = np.where(back, b, a), np.where(back, a, b)
            tris.append(np.stack([a, b, np.full(len(a), sum(map(len, points)))], axis=1))
            points.append(middle[None])
        return Sheet(np.concatenate(points), np.concatenate(tris), self.soft)

    def without(self, gone):
        """Less those of its faces whose middles `gone` says."""
        tris = self.tris[~gone(self.points[self.tris].mean(axis=1))]
        used, tris = np.unique(tris, return_inverse=True)
        return Sheet(self.points[used], tris.reshape(-1, 3), self.soft)

    def over(self, other):
        """This one and what it lies on, as one: a lock goes on over the other past this one's rim."""
        points = np.concatenate([self.points, other.points])
        tris = np.concatenate([self.tris, other.tris + len(self.points)])
        return Sheet(points, tris, self.soft)

    def between(self, low, high):
        """0 at the first places, 1 at the second, and even between them all over the sheet."""
        sides, _ = self.edges()
        a, b = sides.T
        long = np.linalg.norm(self.points[a] - self.points[b], axis=1)
        pull = 1.0 / np.maximum(long, 1e-5)
        held = low | high
        share = np.where(high, 1.0, 0.0)
        size = len(self.points)

        def spread(x):
            flows = pull * (x[a] - x[b])
            out = np.bincount(a, flows, size) - np.bincount(b, flows, size)
            return np.where(held, 0.0, out)

        left = -spread(share)
        way, much = left.copy(), left @ left
        for _ in range(3000):
            if much < 1e-14:
                break
            on = spread(way)
            step = much / (way @ on)
            share, left = share + step * way, left - step * on
            much, before = left @ left, much
            way = left + (much / before) * way
        return share

    def climbing(self, share):
        """Which way over it a share of `between` grows, at each of its places."""
        a, b, c = (self.points[self.tris[:, i]] for i in range(3))
        whole = np.maximum(np.linalg.norm(self.areas, axis=1, keepdims=True), 1e-12)
        lies = sum(
            np.cross(self.areas, far) * share[self.tris[:, i]][:, None]
            for i, far in enumerate((c - b, a - c, b - a))
        )
        ways = np.zeros_like(self.points)
        for i in range(3):
            np.add.at(ways, self.tris[:, i], lies / whole)
        return unit(ways)


def outline(at):
    """The corners of what holds them all, against the clock."""
    at = sorted(map(tuple, at))
    halves = []
    for ordered in (at, at[::-1]):
        half = []
        for one in ordered:
            while (
                len(half) > 1
                and np.cross(np.subtract(half[-1], half[-2]), np.subtract(one, half[-1])) <= 0.0
            ):
                half.pop()
            half.append(one)
        halves += half[:-1]
    return np.array(halves)


class Ear:
    """A head's ears, seen from aside, as y and z: where they begin, their tops, their outline."""

    def __init__(self, middles, corners):
        self.front, self.top = middles[:, 1].min(), middles[:, 2].max()
        self.line = outline(corners[:, 1:])
        faces = np.arange(len(corners)).reshape(-1, 3).tolist()
        self.tree = BVHTree.FromPolygons([Vector(p) for p in corners], faces)

    def over(self, at, clears):
        """Places by it brought out over it, so far clear of it."""
        at = at.copy()
        near = (at[:, 1] > self.front - 0.02) & (at[:, 1] < self.front + 0.07)
        near &= (at[:, 2] < self.top + 0.01) & (at[:, 2] > self.top - 0.09)
        for one in np.flatnonzero(near):
            side = 1.0 if at[one, 0] > 0.0 else -1.0
            start = Vector((side * 0.16, at[one, 1], at[one, 2]))
            hit = self.tree.ray_cast(start, Vector((-side, 0.0, 0.0)), 0.12)[0]
            if hit is not None:
                at[one, 0] = side * max(abs(at[one, 0]), abs(hit.x) + clears)
        return at

    def met(self, at, half):
        """Where no lock `half` as wide may lie: on it, or before it and lower than whiskers go."""
        y, z = at[..., 1], at[..., 2]
        on = np.ones(y.shape, dtype=bool)
        for a, b in zip(self.line, np.roll(self.line, -1, axis=0)):
            way = unit(b - a)
            # Its rim hides a lock's end behind it, but nothing does before it.
            ahead = np.clip(-way[1], 0.0, 1.0)
            within = EAR_RIM * (1.0 - ahead) - half * ahead
            on &= way[0] * (z - a[1]) - way[1] * (y - a[0]) > within
        return on | (y < self.front + 0.010) & (z < self.top - WHISKERS_TO)

    def clear(self, line, normals, half):
        """Locks that would go on over it ended short of it, and which are long enough still."""
        met = self.met(line, half[:, None])
        count, rows = met.shape
        whole = ~met.any(axis=1)
        last = np.where(whole, rows - 1.0, np.maximum(met.argmax(axis=1) - 1.0, 0.0))
        at = np.linspace(0.0, 1.0, rows)[None] * last[:, None]
        low = np.minimum(at.astype(int), rows - 2)
        lock, share = np.arange(count)[:, None], (at - low)[..., None]
        line, normals = (
            of[lock, low] * (1.0 - share) + of[lock, low + 1] * share for of in (line, normals)
        )
        long = np.linalg.norm(np.diff(line, axis=1), axis=2).sum(axis=1)
        return line, unit(normals), whole | (long > SHORTEST)


class Locks:
    """Strips gathered into one mesh, none of them laid over `ear`."""

    def __init__(self, seed, ear=None):
        self.rng, self.ear = np.random.default_rng(seed), ear
        self.points, self.ways, self.uvs, self.faces = [], [], [], []
        self.turns = []
        self.count, self.corners = 0, 0

    def lay(
        self,
        line,
        normals,
        wide,
        share=(0.0, 1.0),
        rolls=0.25,
        taper=(0.75, 0.45),
        late=1.0,
        of=1.0,
    ):
        """`line` is locks x rows x 3, down the middle of each; `wide` metres across. Over 1, `late`
        spreads out where its hairs begin; under 1, `of` is the share of a lock's hairs each has."""
        count, rows, _ = line.shape
        kept = np.ones(count, dtype=bool)
        if self.ear is not None:
            half = 0.5 * np.broadcast_to(np.asarray(wide), (count,))
            line, normals, kept = self.ear.clear(line, normals, half)
        along = unit(np.gradient(line, axis=1))
        across = unit(np.cross(along, normals))
        up = unit(np.cross(across, along))
        roll = self.rng.normal(0.0, rolls, count)[:, None, None]
        side = across * np.cos(roll) + up * np.sin(roll)
        down = np.linspace(0.0, 1.0, rows)
        shape = np.interp(down, [0.0, 0.25, 0.7, 1.0], [taper[0], 1.0, 1.0, taper[1]])
        half = 0.5 * np.broadcast_to(np.asarray(wide), (count,))[:, None] * shape[None]
        # Its two edges face a little apart, as a lock is round.
        edges = [(line + side * (half * e)[..., None], up + side * (0.33 * e)) for e in (-1.0, 1.0)]
        self.points.append(np.stack([p for p, _ in edges], axis=2)[kept].reshape(-1, 3))
        self.ways.append(unit(np.stack([n for _, n in edges], axis=2)[kept].reshape(-1, 3)))
        first = self.count + np.arange(count) + 0.002
        if of < 1.0:
            first = first + self.rng.uniform(0.0, 0.996 - of, count)
        u = np.stack([first, first + min(of, 0.996)], axis=1)[:, None, :]
        v = (share[0] + (share[1] - share[0]) * down**late)[None, :, None]
        shape = (count, rows, 2)
        uv = np.stack([np.broadcast_to(u, shape), np.broadcast_to(v, shape)], axis=-1)
        self.uvs.append(uv[kept].reshape(-1, 2))
        laid = kept.sum()
        self.turns.append(np.zeros((laid * rows * 2, 2)))
        first = self.corners + 2 * (
            np.arange(laid)[:, None] * rows + np.arange(rows - 1)[None]
        ).reshape(-1)
        self.faces += np.stack([first, first + 1, first + 3, first + 2], axis=1).tolist()
        # One left out keeps its number: the others' hairs are drawn by theirs.
        self.count += count
        self.corners += laid * rows * 2

    def under(self, sheet, share, there=1.0, lined=None, about=None, sways=0.0):
        """The sheet they lie on: its v under nought, and grown along the way it is combed.

        `there` is how much of it is drawn at each place, 0 to 1, and `lined` of its inner side: a
        roll seen past where it is thin shows the inside of its far side, that no face is turned to.
        `about`, a place and a way, is the line its hairs run round and along: each keeps to its own
        turn about it, by which the shader draws them, but for how far each place `sways` off it.
        """
        turns = np.zeros((len(sheet.points), 2))
        if about is not None:
            turns = 0.5 + 0.5 * round_the_line(sheet.points + sways, *about)
        shown = sheet.tris
        if self.ear is not None:
            shown = shown[~self.ear.met(sheet.points[shown].mean(axis=1), 0.0)]
        for ways, tris, deep, drawn in (
            (sheet.ways, shown, 0.0006, there),
            (-sheet.ways, shown[:, ::-1], 0.0016, lined),
        ):
            if drawn is None:
                continue
            self.points.append(sheet.points - sheet.ways * deep)
            self.ways.append(ways)
            u = self.count + 0.5 * np.broadcast_to(drawn, (len(share),))
            self.uvs.append(np.stack([u, share - 2.0], axis=1))
            self.turns.append(turns)
            self.faces += (tris + self.corners).tolist()
            self.count += 1
            self.corners += len(sheet.points)

    def put(self, name, rig, borne=None):
        """In the place of the part of that name, borne by the head or, place by place, as told."""
        old = there(name)
        if old is not None:
            bpy.data.objects.remove(old, do_unlink=True)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([tuple(p) for p in np.concatenate(self.points)], [], self.faces)
        corners = np.empty(len(mesh.loops), dtype=np.int32)
        mesh.loops.foreach_get("vertex_index", corners)
        uvs = np.concatenate(self.uvs)[corners].astype(np.float32)
        mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", uvs.ravel())
        turns = np.concatenate(self.turns)[corners].astype(np.float32)
        if turns.any():
            mesh.uv_layers.new(name="Turns").data.foreach_set("uv", turns.ravel())
        mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
        mesh.normals_split_custom_set_from_vertices([tuple(w) for w in np.concatenate(self.ways)])
        mesh.materials.append(bpy.data.materials.get(LOCKS) or bpy.data.materials.new(LOCKS))
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        obj.parent = rig
        obj.modifiers.new("Armature", "ARMATURE").object = rig
        if borne is None:
            obj.vertex_groups.new(name="head").add(range(len(mesh.vertices)), 1.0, "REPLACE")
            return obj
        for vertex in mesh.vertices:
            for bone, weight in borne(vertex.co):
                into = obj.vertex_groups.get(bone) or obj.vertex_groups.new(name=bone)
                into.add([vertex.index], weight, "REPLACE")
        return obj


def round_the_line(points, start, way):
    """The cosine and sine of each place's turn about a line."""
    way = unit(np.asarray(way, dtype=np.float64))
    side = unit(np.cross(way, [1.0, 0.0, 0.0]))
    off = points - np.asarray(start)
    off = off - (off @ way)[:, None] * way
    return unit(np.stack([off @ side, off @ np.cross(way, side)], axis=1))


def walked(sheet, roots, toward, lengths, rows, rng, wander=0.12, stops=None):
    """Over a sheet from each root, the way `toward` says there: the line of each, and its normals."""
    at, last = roots.copy(), None
    drift = rng.normal(0.0, wander, len(roots))
    beat, turn = rng.uniform(0.6, 1.6, len(roots)), rng.uniform(0.0, 6.28, len(roots))
    step = np.broadcast_to(np.asarray(lengths, dtype=float), (len(roots),)) / (rows - 1)
    line, normals = [], []
    for row in range(rows):
        on, up = sheet.nearest(at)
        line.append(on)
        normals.append(up)
        way = level(toward(on), up)
        way = turned(way, up, drift * np.sin(turn + beat * 6.28 * row / (rows - 1)))
        if last is not None:
            way = level(0.55 * way + 0.45 * last, up)
        last = way
        far = step if stops is None else np.minimum(step, stops(on))
        at = on + way * far[:, None]
    return np.stack(line, axis=1), np.stack(normals, axis=1)


def cut_at(floor, sheet, roots, toward, lengths, rng):
    """How long each may be to end where `floor` says it is cut, one a little off another."""
    line, _ = walked(sheet, roots, toward, lengths, 24, np.random.default_rng(0), 0.0)
    past = line[..., 2] < floor(line.reshape(-1, 3)).reshape(line.shape[:2])
    ends = np.where(past.any(axis=1), past.argmax(axis=1), 24) / 24.0
    return lengths * np.minimum(ends * rng.uniform(0.7, 1.08, len(roots)), 1.0)


def lifted(line, normals, most, rng, root=0.0, tip=0.35):
    """Off what it lies on: least at its root, most midway, each lock by its own."""
    down = np.linspace(0.0, 1.0, line.shape[1])
    shape = np.interp(down, [0.0, 0.18, 0.6, 1.0], [root, 0.8, 1.0, tip])
    own = CLOSE + most * rng.random(len(line)) ** 1.5
    return line + normals * (own[:, None] * shape[None])[..., None]


def straying(rng, much):
    """How far a hairline strays from its even course, metres by place: `much` as a rule."""
    ways = unit(rng.normal(size=(6, 3))) * (6.28 / rng.uniform(0.012, 0.05, 6))[:, None]
    turns = rng.uniform(0.0, 6.28, 6)
    return lambda at: np.clip(np.sin(at @ ways.T + turns).sum(axis=1) / 3**0.5, -2, 2) * much


def off_the_line(sheet):
    """Metres from each of a sheet's places to its rim."""
    rim = sheet.rim()
    rim = np.concatenate([rim[:, 0], rim.mean(axis=1)])
    return np.sqrt(np.min(np.sum((sheet.points[:, None] - rim[None]) ** 2, axis=-1), axis=1))


def before_the_line(rim, count, toward, skin, out, rng, strays=None):
    """Places on the skin a little before a hairline, evenly along it."""
    a, b = rim[:, 0], rim[:, 1]
    long = np.linalg.norm(b - a, axis=1)
    upto = np.concatenate([[0.0], np.cumsum(long)])
    at = np.sort(rng.random(count)) * upto[-1]
    edge = np.clip(np.searchsorted(upto, at, side="right") - 1, 0, len(long) - 1)
    share = ((at - upto[edge]) / np.maximum(long[edge], 1e-9))[:, None]
    on = a[edge] * (1.0 - share) + b[edge] * share
    far = rng.uniform(*out, count) + (0.0 if strays is None else strays(on))
    on, _ = skin.nearest(on - unit(toward(on)) * far[:, None])
    return on


def fringe(locks, sheet, skin, rim, toward, count, out, long, strays, floor=None):
    """What makes a hairline: a few hairs to a strip, each strip narrow, sparser the further out.

    A lock's whole breadth begun at the line stands on it as a scallop.
    """
    rng = locks.rng
    share = rng.random(count) ** 1.7
    roots = before_the_line(rim, count, toward, skin, (0.0, 0.0), rng, strays)
    inward = out[0] + (out[1] - out[0]) * share
    roots, _ = skin.nearest(roots - unit(toward(roots)) * inward[:, None])
    long = rng.uniform(*long, count)
    if floor is not None:
        long = cut_at(floor, sheet, roots, toward, long, rng)
    kept = long > SHORTEST
    line, normals = walked(sheet, roots[kept], toward, long[kept], 8, rng, 0.16)
    line = lifted(line, normals, 0.0010, rng)
    line, normals = rooted(line, normals, skin, 0.010)
    wide = 0.0013 * rng.uniform(0.6, 1.3, kept.sum())
    locks.lay(line, normals, wide, taper=(0.9, 0.5), late=1.5, of=FEW)


def rooted(line, normals, skin, far):
    """Each lock's first `far` metres brought over from the skin it grows out of onto the hair."""
    gone = np.zeros(len(line))
    for row in range(line.shape[1]):
        if row:
            gone = gone + np.linalg.norm(line[:, row] - line[:, row - 1], axis=1)
        share = (1.0 - eased(0.0, far, gone))[:, None]
        if share.max() <= 0.0:
            break
        on, up = skin.nearest(line[:, row])
        line[:, row] = line[:, row] * (1.0 - share) + (on + up * CLOSE) * share
        normals[:, row] = unit(normals[:, row] * (1.0 - share) + up * share)
    return line, normals


def shells(style, picture, cuts, rounds):
    """What a style's shell is made of, the largest first: cut along its picture's line, rounded."""
    mesh = bmesh.new()
    mesh.from_mesh(there(style).data)
    layer = mesh.loops.layers.uv.verify()
    drawn = bpy.data.images.load(PICTURES % picture, check_existing=True)
    wide, high = drawn.size
    alpha = np.empty(wide * high * 4, dtype=np.float32)
    drawn.pixels.foreach_get(alpha)
    alpha = alpha.reshape(high, wide, 4)[..., 3]
    if cuts:
        bmesh.ops.subdivide_edges(mesh, edges=mesh.edges[:], cuts=cuts, use_grid_fill=True)

    def shows(face):
        uvs = [loop[layer].uv for loop in face.loops]
        u, v = (sum(uv[i] for uv in uvs) / len(uvs) for i in range(2))
        return alpha[int(v * high) % high, int(u * wide) % wide] > 0.5

    bmesh.ops.remove_doubles(mesh, verts=mesh.verts[:], dist=2e-5)
    largest = max(together(mesh.verts), key=len)
    bare = {face for vert in largest for face in vert.link_faces if not shows(face)}
    bmesh.ops.delete(mesh, geom=list(bare), context="FACES")
    # Where a knot was closed over all its edges meet: filled in as flat as what is round it.
    poles = [vert.co.copy() for vert in mesh.verts if len(vert.link_edges) > 12]
    bmesh.ops.triangulate(mesh, faces=mesh.faces[:])
    out = []
    for piece in together(mesh.verts):
        index = {vert: at for at, vert in enumerate(piece)}
        tris = [[index[v] for v in f.verts] for f in {f for v in piece for f in v.link_faces}]
        if len(tris) > 40:
            whole = Sheet([tuple(v.co) for v in piece], tris, 0.007).closed()
            out.append(rounded(whole.points, whole.tris, rounds, poles))
    mesh.free()
    return sorted(out, key=lambda sheet: len(sheet.points), reverse=True)


def together(verts):
    left, out = set(verts), []
    while left:
        piece, ends = [], [left.pop()]
        while ends:
            vert = ends.pop()
            piece.append(vert)
            beside = {edge.other_vert(vert) for edge in vert.link_edges} & left
            left -= beside
            ends += beside
        out.append(piece)
    return out


def rounded(points, tris, rounds, poles):
    """Its bumps and its ragged line drawn even: a rim along itself, the rest over all beside it."""
    sides, open_ = Sheet(points, tris, 0.007).edges()
    size = len(points)
    on_rim = np.zeros(size, dtype=bool)
    on_rim[sides[open_].ravel()] = True
    for of, still in ((sides[open_], ~on_rim), (sides, on_rim)):
        a, b = of.T
        many = np.maximum(np.bincount(a, minlength=size) + np.bincount(b, minlength=size), 1)
        for step in range(2 * rounds):
            mean = np.stack(
                [
                    np.bincount(a, points[b, i], size) + np.bincount(b, points[a, i], size)
                    for i in range(3)
                ],
                axis=1,
            )
            # Taubin's: out again after each time in, or it would shrink.
            much = 0.5 if step % 2 == 0 else -0.51
            moved = points + much * (mean / many[:, None] - points)
            points = np.where(still[:, None], points, moved)
    for pole in poles:
        round_it = np.linalg.norm(points - np.array(pole), axis=1) < 0.036
        if not round_it.any() or round_it.all():
            continue
        a, b = sides.T
        for _ in range(400):
            mean = np.stack(
                [
                    np.bincount(a, points[b, i], size) + np.bincount(b, points[a, i], size)
                    for i in range(3)
                ],
                axis=1,
            )
            points = np.where((round_it & ~on_rim)[:, None], mean / many[:, None], points)
    return Sheet(points, tris, 0.007)


def settled(sheet, skin, far):
    """Its rim brought down onto the skin, and what is within `far` metres of it by less and less."""
    sides, open_ = sheet.edges()
    rim = sheet.points[np.unique(sides[open_])]
    off = np.sqrt(np.min(np.sum((sheet.points[:, None] - rim[None]) ** 2, axis=-1), axis=1))
    share = (1.0 - eased(0.0, far, off))[:, None]
    on, up = skin.nearest(sheet.points)
    points = sheet.points * (1.0 - share) + (on + up * OVER_SKIN) * share
    # And nowhere under the skin, that would show through as pale specks.
    high = np.sum((points - on) * up, axis=1)
    least = OVER_SKIN * (1.0 + eased(0.0, 0.010, off))
    points += up * np.maximum(least - high, 0.0)[:, None]
    return Sheet(points, sheet.tris, sheet.soft)


def skin_of():
    """The head alone, and no ear: what a lock is rooted in; and its ears."""
    body = there("Body").data
    slots = [material.name for material in body.materials]
    used, points, faces = {}, [], []
    for face in body.polygons:
        if not slots[face.material_index].startswith("Skin") or face.center.z < 1.40:
            continue
        for vert in face.vertices:
            if vert not in used:
                used[vert] = len(points)
                points.append(tuple(body.vertices[vert].co))
        ring = [used[vert] for vert in face.vertices]
        faces += [[ring[0], ring[i], ring[i + 1]] for i in range(1, len(ring) - 1)]
    middles = np.array(points)[np.array(faces)].mean(axis=1)
    aside, high = np.abs(middles[:, 0]), middles[:, 2]
    skull = aside[(high > 1.605) & (high < 1.63)].max()
    out = (aside > skull + 0.004) & (high > 1.52) & (high < 1.62)
    ear = middles[out]
    low, top = ear.min(axis=0) - 0.004, ear.max(axis=0) + 0.004
    of_ear = (aside > 0.045) & np.all((middles > low) & (middles < top), axis=1, where=[0, 1, 1])
    skin = Sheet(points, [face for face, ear in zip(faces, of_ear) if not ear], 0.006)
    return skin, Ear(ear, np.array(points)[np.array(faces)[out]].reshape(-1, 3))


def sodden(sheet, skin, keeps):
    """Its water weighs it down: nearer the skull, `keeps` of the way off it."""
    on, _ = skin.nearest(sheet.points)
    return Sheet(on + (sheet.points - on) * keeps, sheet.tris, sheet.soft)


def in_hanks(sheet, roots, rng, wide, deep):
    """What water has drawn together: of one height along a hair's whole length, by where that grows, and
    a furrow between one hank and the next. `wide` across, `deep` between, metres."""
    tone = np.zeros(len(sheet.points))
    for share, much in ((1.0, 1.0), (0.42, 0.5)):
        long = wide * share * rng.uniform(1.3, 2.6, 6)
        ways = unit(rng.normal(size=(6, 3))) * (2.0 * math.pi / long)[:, None]
        tone += much * np.sin(roots @ ways.T + rng.uniform(0.0, 6.28, 6)).sum(axis=1) / 6**0.5
    ridge = np.abs(np.sin(1.7 * tone)) ** 0.55
    lies = sheet.points + sheet.ways * (deep * (ridge - 0.75))[:, None]
    return Sheet(lies, sheet.tris, sheet.soft)


def upstream(sheet, toward, grown, steps=70, step=0.004):
    """Where the hair over each of a sheet's places grows out: back along its way till `grown` says so."""
    at = sheet.points.copy()
    done = grown(at)
    for _ in range(steps):
        on, up = sheet.nearest(at)
        at = np.where(done[:, None], at, on - level(toward(on), up) * step)
        done |= grown(at)
        if done.all():
            break
    return at


def clinging(
    locks, sheet, through, many, wide=0.0030, spread=0.0026, points=2, rows=22, over=OVER_BROW
):
    """Locks the water holds to the skin as one: broad nearly to its end, that parts into a few points.

    `through` is its way: degrees round a head from the brow to its left, and how high (m).
    """
    rng = locks.rng
    at = np.linspace(0.0, len(through) - 1.0, rows)
    through = np.array(through, dtype=float)
    ends = np.concatenate(
        [2 * through[:1] - through[1:2], through, 2 * through[-1:] - through[-2:-1]]
    )
    first = np.minimum(at.astype(int), len(through) - 2)
    t = (at - first)[:, None]
    a, b, c, d = (ends[first + i] for i in range(4))
    turn, high = (
        b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a)))
    ).T
    turn = np.radians(turn)
    outward = np.stack([np.sin(turn), -np.cos(turn), np.zeros(rows)], axis=1)
    line, far = [], None
    for way, z, before in zip(outward, high, np.concatenate([high[:1], high[:-1]])):
        hit = None
        while hit is None:
            hit = sheet.tree.ray_cast(Vector(AXIS + way * 0.4 + [0.0, 0.0, z]), Vector(-way))[0]
            # Told higher than her head is there: it stood up from her crown as a tuft.
            z -= 0.001 if hit is None else 0.0
        reach = np.hypot(*(np.array(hit) - AXIS)[:2])
        # Where the face falls away under it, it comes down onto that again.
        far = reach if far is None else max(reach, far - 0.95 * abs(before - z))
        line.append(AXIS + way * far + [0.0, 0.0, z])
    line = np.array(line)
    for _ in range(2):
        line[1:-1] = (line[:-2] + 2.0 * line[1:-1] + line[2:]) / 4.0
    normals = unit(0.4 * outward + 0.6 * sheet.nearest(line)[1])
    across = unit(np.cross(unit(np.gradient(line, axis=0)), normals))
    along = np.linspace(0.0, 1.0, rows)
    # Nothing hangs quite straight: a slow bend, its own.
    sways = rng.uniform(0.0008, 0.0022) * np.sin(
        rng.uniform(0.0, 6.28) + rng.uniform(4.0, 8.0) * along
    )
    gathers = np.interp(along, [0.0, 0.25, 0.7, 1.0], [1.0, 0.78, 0.50, 0.22])
    of = rng.integers(points, size=many)
    apart = (of - (points - 1) / 2.0) * spread * rng.uniform(0.7, 1.5)
    aside = rng.normal(0.0, spread, many)[:, None] * gathers
    aside = aside + apart[:, None] * eased(0.45, 1.0, along) + sways
    out = 0.0005 + rng.random(many)[:, None] * 0.0017 * gathers
    strips = line[None] + across[None] * aside[..., None] + normals[None] * out[..., None]
    most = rng.uniform(0.70, 1.0, points)[of] * rng.uniform(0.86, 1.0, many)
    strips = np.stack(
        [
            np.stack([np.interp(along * end, along, strip[:, i]) for i in range(3)], axis=1)
            for end, strip in zip(most, strips)
        ]
    )
    ways = np.broadcast_to(normals[None], strips.shape)
    for strip, clear in zip(strips, rng.uniform(*over, many)):
        for row, place in enumerate(map(Vector, strip)):
            where, up, _, _ = sheet.tree.find_nearest(place)
            strip[row] = place + up * max(clear - (place - where).dot(up), 0.0)
    # Whole nearly to its end, where a lock's hairs run out one by one.
    wide = wide * rng.uniform(0.7, 1.25, many)
    locks.lay(strips, ways, wide, (0.0, 0.72), taper=(0.9, 0.35), rolls=0.08)


# A woman's hair come down: where it parts and how far back, metres to the side and from her brow; the
# heights it leaves her head and, from there down, goes with her trunk; and how long it is.
PARTING, PARTED = 0.013, (-0.085, 0.030)
LEAVES, HANGS, LONG = 1.560, (1.525, 1.425), (0.42, 0.56)
# Metres it stands off what she wears, and the least and the most a strip of it does off her neck:
# that is told by her own skin, from how low to how high and how far to each side.
OVER_CLOTH, OVER_NECK = 0.0045, (0.0025, 0.0060)
NECK = (1.30, 1.525, 0.16)
# And off a belt's blocks and a collar, that stand out of her clothes' smooth outline: metres, and from how low.
OVER_BLOCKS, BLOCKS = (0.0022, 0.0050), 1.500
# A collar stands about her neck's axis (y), so far from it at most, between these heights and a little over.
COLLAR = (1.375, 1.450, 1.476, -0.017, 0.090)
# Metres of a lock rooted along her line that may lie on bare brow: longer, it is a scratch across it.
BROW_BARE = 0.014
# Deeper in than this a strip is under what she wears, not through it; how far in it is kept, and how low.
WITHIN, INSIDE, ENDS = 0.006, 0.008, 1.436
# What lies this near her neck goes with it whole, and what is this far off it not at all.
LIES = (0.009, 0.024)


def off_the_parting(at, drawn=1.0):
    """The way hair falls from its parting: aside and back over the temples, by `drawn` of that, and
    straight down behind."""
    side = np.tanh((at[:, 0] - PARTING) / 0.008)
    behind = eased(0.000, 0.060, at[:, 1])
    ahead = eased(-0.030, -0.080, at[:, 1])
    low = eased(1.620, 1.575, at[:, 2])
    back = drawn * (0.42 + 0.55 * ahead) * (1.0 - 0.75 * low) + 0.35 * behind * (1.0 - low)
    return unit(np.stack([side * (1.0 - 0.9 * behind), back, np.full(len(at), -0.85)], axis=1))


class Hull:
    """What she wears as one smooth body about her breast: how far out it reaches, every way.

    On the cloth itself, a hank that slid past a strap's edge was turned back on itself by it.
    """

    def __init__(self, tree, middle=(0.0, 0.0, 1.22), steps=(90, 180)):
        self.middle, self.steps = np.array(middle), steps
        down = np.linspace(0.0, math.pi, steps[0] + 1)
        about = np.arange(steps[1]) * 2.0 * math.pi / steps[1]
        self.far = np.zeros((steps[0] + 1, steps[1]))
        for i, high in enumerate(down):
            for j, turn in enumerate(about):
                way = np.array(
                    [np.sin(high) * np.cos(turn), np.sin(high) * np.sin(turn), np.cos(high)]
                )
                # From within an arm's root: those are out to her sides as she rests.
                hit = tree.ray_cast(Vector(self.middle + way * 0.30), Vector(-way), 0.30)[0]
                self.far[i, j] = 0.0 if hit is None else np.linalg.norm(np.array(hit) - middle)
        for _ in range(6):
            of = np.pad(self.far, ((1, 1), (0, 0)), "edge")
            mean = (of[:-2] + of[2:] + np.roll(self.far, 1, 1) + np.roll(self.far, -1, 1)) / 4.0
            self.far = np.maximum(self.far, 0.5 * self.far + 0.5 * mean)

    def over(self, at):
        """Metres each place stands off it."""
        off = at - self.middle
        out = np.maximum(np.linalg.norm(off, axis=1), 1e-6)
        i = np.arccos(np.clip(off[:, 2] / out, -1.0, 1.0)) / math.pi * self.steps[0]
        j = (np.arctan2(off[:, 1], off[:, 0]) / (2.0 * math.pi) % 1.0) * self.steps[1]
        a, b = np.minimum(i.astype(int), self.steps[0] - 1), j.astype(int) % self.steps[1]
        s, u, c = i - a, j - np.floor(j), (b + 1) % self.steps[1]
        far = self.far
        return out - (
            (far[a, b] * (1 - u) + far[a, c] * u) * (1 - s)
            + (far[a + 1, b] * (1 - u) + far[a + 1, c] * u) * s
        )

    def outward(self, at, by=0.006):
        slopes = [self.over(at + by * axis) - self.over(at - by * axis) for axis in np.eye(3)]
        return unit(np.stack(slopes, axis=1))


def hanging(head, worn, ear, roots, ahead, drawn, lengths, rows=30):
    """From roots on her head, over it, off it and down over what she wears: lines and their normals.

    `ahead` is how far each is drawn before her shoulder, 1, or behind it, -1; `drawn` how far back over
    her temple it goes on its way.
    """
    step, many = 0.007, len(roots)
    at, gone, off = roots.copy(), np.zeros(many), np.zeros(many, dtype=bool)
    on, up = head.nearest(at)
    at, last = on, level(off_the_parting(on, drawn), up)
    lines, normals = [at], [up]
    aside = np.sign(roots[:, 0] - PARTING)
    under = np.zeros((many, 3))
    for _ in range(int(lengths.max() / step) + 1):
        on, up = head.nearest(at)
        off |= at[:, 2] < LEAVES
        over = level(0.5 * level(off_the_parting(on, drawn), up) + 0.5 * last, up)
        falls = np.stack([0.16 * aside, -0.62 * ahead, np.full(many, -1.0)], axis=1)
        # Past her shoulder it only falls; on top of one it slides off, before her or behind.
        flat = eased(0.25, 0.70, under[:, 2])
        falls[:, :2] *= np.maximum(eased(1.36, 1.44, at[:, 2]), flat)[:, None]
        falls = unit(falls)
        lies = np.any(under != 0.0, axis=1)[:, None]
        falls = np.where(lies, level(falls, under), falls)
        gives = np.where(lies, 0.45, 0.26)
        way = np.where(off[:, None], unit((1.0 - gives) * last + gives * falls), over)
        to = at + way * step
        out, under = np.where(off[:, None], 0.0, up), np.zeros((many, 3))
        for one in np.flatnonzero(off):
            place = Vector(to[one])
            where, normal, _, far = head.tree.find_nearest(place, 0.12)
            # That skin is cut off at 1.40: a hank going by was drawn back up to its edge.
            if where is None or where.z < 1.42:
                continue
            if (place - where).dot(normal) < 0.0035:
                to[one] = where + normal * 0.0035
            out[one] = np.array(normal) / max(far, 0.004)
        to = ear.over(to, 0.0030)
        stands, outward = worn.over(to), worn.outward(to)
        sunk = off & (stands < OVER_CLOTH)
        to[sunk] += (outward * (OVER_CLOTH - stands)[:, None])[sunk]
        under[sunk] = outward[sunk]
        out[off] += (outward / np.maximum(stands, 0.004)[:, None])[off]
        still = gone >= lengths
        to[still] = at[still]
        last, gone = np.where(still[:, None], last, unit(to - at + way * 1e-5)), gone + step
        at = to
        lines.append(at)
        normals.append(unit(out))
    lines, normals = np.stack(lines, axis=1), np.stack(normals, axis=1)
    for _ in range(5):
        lines[:, 1:-1] = (lines[:, :-2] + 2.0 * lines[:, 1:-1] + lines[:, 2:]) / 4.0
    for _ in range(14):
        normals[:, 1:-1] = (normals[:, :-2] + 2.0 * normals[:, 1:-1] + normals[:, 2:]) / 4.0
    even = np.empty((many, rows, 3)), np.empty((many, rows, 3))
    for one in range(many):
        far = np.concatenate(
            [[0.0], np.cumsum(np.linalg.norm(np.diff(lines[one], axis=0), axis=1))]
        )
        to = np.linspace(0.0, far[-1], rows)
        for of, into in ((lines, even[0]), (normals, even[1])):
            into[one] = np.stack([np.interp(to, far, of[one][:, i]) for i in range(3)], axis=1)
    return even[0], unit(even[1])


def off_her_neck(neck, strips, rng):
    """Strips laid over the root of her neck: hung clear of her clothes alone, they went through it."""
    least = rng.uniform(*OVER_NECK, len(strips))
    for strip, clear in zip(strips, least):
        for at in np.flatnonzero((strip[:, 2] > NECK[0]) & (strip[:, 2] < NECK[1])):
            place = Vector(strip[at])
            where, normal, _, _ = neck.find_nearest(place, 0.03)
            # At its cut edge a place beside it would be drawn onto it.
            if where is not None and where.z > NECK[0] + 0.02:
                strip[at] = place + normal * max(clear - (place - where).dot(normal), 0.0)
    return strips


def collar_of(worn):
    """The outer side of what stands about her neck."""
    low, _, _, axis, far = COLLAR
    faces = []
    for face in worn.data.polygons:
        off = Vector((face.center.x, face.center.y - axis, 0.0))
        if face.center.z > low and off.length < far and off.normalized().dot(face.normal) > 0.3:
            faces.append(list(face.vertices))
    return BVHTree.FromPolygons([vertex.co.copy() for vertex in worn.data.vertices], faces)


def off_her_collar(collar, strips, ways, rng):
    """Strips that go into her stiff collar brought out over it, and laid flat on it.

    One that came down inside it stays there, and ends there.
    """
    low, whole, none, _, _ = COLLAR
    ways = np.array(ways)
    for strip, way, clear in zip(strips, ways, rng.uniform(*OVER_BLOCKS, len(strips))):
        rows, lies, stands = np.flatnonzero((strip[:, 2] > low) & (strip[:, 2] < none)), [], []
        for at in rows:
            where, normal, _, _ = collar.find_nearest(Vector(strip[at]), 0.03)
            lies.append(np.zeros(3) if where is None else np.array(normal))
            stands.append(1.0 if where is None else (Vector(strip[at]) - where).dot(normal))
        if not lies:
            continue
        share = eased(none, whole, strip[rows, 2])[:, None]
        if min(stands) < -WITHIN:
            strip[rows] -= (
                np.array(lies) * np.maximum(np.array(stands) + INSIDE, 0.0)[:, None] * share
            )
            # Its end came out through the collar as she turned: it has none lower than its edge.
            under = np.flatnonzero(strip[:, 2] < ENDS)
            if len(under):
                kept = np.linspace(0.0, max(under[0], 2), len(strip))
                every = np.arange(len(strip))
                strip[:] = np.stack([np.interp(kept, every, strip[:, k]) for k in range(3)], axis=1)
            continue
        short = np.maximum(clear - np.array(stands), 0.0)[:, None]
        strip[rows] += np.array(lies) * short * share
        near = eased(0.020, 0.006, np.array(stands))[:, None] * share
        way[rows] = unit(way[rows] * (1.0 - near) + np.array(lies) * near)
    return strips, ways


def off_her_clothes(cloth, strips, ways, rng):
    """Strips brought out of whatever they went into: a hank is hung clear of a smooth outline alone."""
    least = rng.uniform(*OVER_BLOCKS, len(strips))
    for strip, way, clear in zip(strips, ways, least):
        short = np.zeros(len(strip))
        for at in np.flatnonzero(strip[:, 2] < BLOCKS):
            place, out = Vector(strip[at]), Vector(way[at])
            where = cloth.ray_cast(place + out * 0.035, -out, 0.070)[0]
            if where is not None:
                short[at] = max(clear - (place - where).dot(out), 0.0)
        if short.max() > clear + 2.0 * WITHIN:
            continue
        # Its next places rise with it: over an edge it bends, and is not broken there.
        beside = np.maximum(np.append(short[1:], 0.0), np.append(0.0, short[:-1]))
        strip += way * np.maximum(short, 0.6 * beside)[:, None]
    return strips


def off_her_brow(line, sheet):
    """By lock its own number, or its nearest neighbour's if it leaves her hair to run over her brow."""
    count, rows = line.shape[:2]
    on, _ = sheet.nearest(line.reshape(-1, 3))
    off = np.linalg.norm(line.reshape(-1, 3) - on, axis=1).reshape(count, rows) > 0.005
    bare = off & (line[..., 1] < -0.05) & (line[..., 2] > 1.58)
    steps = np.linalg.norm(np.diff(line, axis=1), axis=2)
    stays = np.flatnonzero(np.sum(steps * bare[:, 1:], axis=1) < BROW_BARE)
    return stays[np.argmin(np.abs(np.arange(count)[:, None] - stays), axis=1)]


def let_down(rig, skin, ear):
    """Hers as the sea left it: its pins gone, parted by its own weight, in hanks over her shoulders."""
    locks = Locks(1912)
    rng = locks.rng
    sheet = settled(sodden(shells("Pompadour", "hair_up", 1, 14)[0], skin, 0.30), skin, 0.024)
    grows = upstream(sheet, off_the_parting, lambda at: np.abs(at[:, 0] - PARTING) < 0.005)
    sheet = settled(in_hanks(sheet, grows, rng, 0.0085, 0.0034), skin, 0.010)
    sheet.soft = 0.0032
    both = sheet.over(skin)
    # Its collar stands further off her neck than the plain one's.
    belted = there("BlouseBelted") or there("Blouse")
    garments = [belted, there("Lifebelt")]
    points, faces = [], []
    for garment in garments:
        first = len(points)
        points += [vertex.co.copy() for vertex in garment.data.vertices]
        faces += [[first + i for i in face.vertices] for face in garment.data.polygons]
    cloth = BVHTree.FromPolygons(points, faces)
    worn, apart = Hull(cloth), np.random.default_rng(1913)
    collar = collar_of(belted)
    body = there("Body").data
    neck = [
        list(face.vertices)
        for face in body.polygons
        if NECK[0] < face.center.z < NECK[1] and abs(face.center.x) < NECK[2]
    ]
    neck = BVHTree.FromPolygons([vertex.co.copy() for vertex in body.vertices], neck)
    rim, strays = sheet.rim(), straying(rng, 0.0016)
    on, up = skin.nearest(sheet.points)
    stands = eased(0.0007, 0.0017, np.sum((sheet.points - on) * up, axis=1))
    inward = eased(-0.002, 0.0030, off_the_line(sheet) + strays(sheet.points))
    high = sheet.points[:, 2]
    axis = (np.array([0.0, 0.0, 1.60]), np.array([0.0, 0.0, 1.0]))
    locks.under(
        sheet, (high.max() - high) / np.ptp(high), np.maximum(inward, stands), stands, about=axis
    )
    # What makes its line, thin where it begins, then broader over the whole of her head.
    fringe(
        locks, sheet, skin, rim, off_the_parting, 2300, (-0.0030, 0.0110), (0.035, 0.085), strays
    )

    # What grows at her nape went on down her neck into her collar, and came through it as she turned.
    def stops(at):
        return np.maximum(at[:, 2] - COLLAR[1] - 0.004, 0.0)

    for count, out, wide, most, late in (
        (560, (-0.0070, 0.0010), 0.0038, 0.0009, 2.0),
        (320, (-0.0090, 0.0010), 0.0070, 0.0014, 1.5),
    ):
        roots = before_the_line(rim, count, off_the_parting, skin, out, rng, strays)
        line, normals = walked(
            both, roots, off_the_parting, rng.uniform(0.07, 0.15, count), 12, rng, 0.10, stops
        )
        line, normals = rooted(lifted(line, normals, most, rng), normals, skin, 0.012)
        stays = off_her_brow(line, sheet)
        locks.lay(line[stays], normals[stays], wide * rng.uniform(0.7, 1.2, count), late=late)
    for count, most, wide in ((820, 0.0018, 0.0085), (420, 0.0026, 0.0045)):
        roots = sheet.scattered(count, rng)
        line, normals = walked(
            sheet, roots, off_the_parting, rng.uniform(0.06, 0.13, count), 11, rng, 0.12
        )
        locks.lay(
            lifted(line, normals, most, rng, 0.2), normals, wide * rng.uniform(0.7, 1.2, count)
        )
    # The hanks: from along the parting, the crown behind it, the temples and behind the ears.
    roots, ahead, drawn = [], [], []
    for side, before in ((1.0, (0, 1, 2, 5, 6, 7, 8)), (-1.0, (0, 1, 2, 6, 7, 8))):
        starts = [(PARTING + side * 0.006, y, 1.72) for y in np.linspace(*PARTED, 6)]
        starts += [(side * x, y, z) for x, y, z in ((0.075, -0.050, 1.655), (0.085, -0.020, 1.640))]
        starts += [(side * x, y, z) for x, y, z in ((0.080, 0.035, 1.600), (0.060, 0.075, 1.600))]
        starts += [(side * x, y, z) for x, y, z in ((0.035, 0.090, 1.660), (0.018, 0.100, 1.610))]
        starts += [(side * 0.045, 0.060, 1.700)]
        roots += starts
        ahead += [1.0 if at in before else -0.45 for at in range(len(starts))]
        # Over her temples some fall straight, before her ears and over them.
        drawn += [
            {0: 0.05, 1: 0.35, 2: 0.65, 6: 0.0, 7: 0.25}.get(at, 1.0) for at in range(len(starts))
        ]
    roots, ahead, drawn = both.nearest(np.array(roots))[0], np.array(ahead), np.array(drawn)
    lengths = rng.uniform(*LONG, len(roots))
    lines, normals = hanging(both, worn, ear, roots, ahead, drawn, lengths)
    along = np.linspace(0.0, 1.0, lines.shape[1])
    for line, up in zip(lines, normals):
        many = int(rng.integers(22, 34))
        across = unit(np.cross(unit(np.gradient(line, axis=0)), up))
        # It dries, and was pinned up all day: a slow wave, wider toward its end.
        beat, start, much = rng.uniform(3.2, 5.2), rng.uniform(0.0, 6.28), rng.uniform(0.003, 0.008)
        line = (
            line
            + across * (much * along**0.7 * np.sin(start + 2.0 * math.pi * beat * along))[:, None]
        )
        gathers = np.interp(along, (0.0, 0.25, 0.5, 0.85, 1.0), (1.0, 0.95, 0.60, 0.42, 0.14))
        aside = rng.normal(0.0, 0.0088, many)[:, None] * gathers
        out = 0.0010 + rng.random(many)[:, None] * 0.0052 * np.interp(
            along, (0.0, 0.3, 0.55, 1.0), (0.2, 0.4, 1.0, 0.5)
        )
        strips = line[None] + across[None] * aside[..., None] + up[None] * out[..., None]
        ends = rng.uniform(0.70, 1.0, many)
        strips = np.stack(
            [
                np.stack([np.interp(along * end, along, strip[:, i]) for i in range(3)], axis=1)
                for end, strip in zip(ends, strips)
            ]
        )
        strips = off_her_neck(neck, strips, rng)
        ways = np.broadcast_to(up[None], strips.shape)
        strips = off_her_clothes(cloth, strips, ways, apart)
        strips, ways = off_her_collar(collar, strips, ways, apart)
        wide = 0.0062 * rng.uniform(0.7, 1.25, many)
        locks.lay(strips, ways, wide, (0.0, 0.66), taper=(0.9, 0.3), rolls=0.45)
    # A few drawn out thin, in her hair as far as her temples: over her brow but one, or it is scratched.
    for through, many, points in (
        (
            (
                (9, 1.718),
                (26, 1.704),
                (44, 1.676),
                (57, 1.638),
                (62, 1.594),
                (60, 1.550),
                (51, 1.510),
            ),
            12,
            3,
        ),
        (
            (
                (-5, 1.718),
                (-24, 1.704),
                (-44, 1.676),
                (-59, 1.638),
                (-65, 1.592),
                (-66, 1.545),
                (-59, 1.500),
            ),
            14,
            3,
        ),
        (((-1, 1.716), (-7, 1.690), (-14, 1.667), (-26, 1.640), (-31, 1.612), (-27, 1.588)), 9, 2),
    ):
        clinging(locks, both, through, many, points=points, over=OVER_HERS)
    count = 620
    roots = before_the_line(rim, count, off_the_parting, skin, (-0.002, 0.0085), rng, strays)
    line, normals = walked(
        skin, roots, off_the_parting, rng.uniform(0.008, 0.022, count), 6, rng, 0.4
    )
    line = lifted(line, normals, 0.0014, rng, 0.0, 1.0)
    wide = 0.0008 * rng.uniform(0.6, 1.3, count)
    locks.lay(line, normals, wide, (SHORT + 0.2, SHORT + 1.0), of=FEW * 0.7)
    # Along the parting, where only those rooted there cover what they lie on.
    count = 640
    beside = rng.choice((-1.0, 1.0), count) * rng.uniform(0.0004, 0.0060, count)
    roots = np.stack(
        [PARTING + beside, rng.uniform(PARTED[0] - 0.045, 0.085, count), np.full(count, 1.72)], 1
    )
    line, normals = walked(
        sheet, sheet.nearest(roots)[0], off_the_parting, rng.uniform(0.05, 0.11, count), 11, rng
    )
    line = lifted(line, normals, 0.0022, rng, 0.25)
    locks.lay(line, normals, 0.0065 * rng.uniform(0.7, 1.2, count))
    singly(locks, sheet, skin, rim, off_the_parting, 460, (0.020, 0.050), strays)
    trunk, nape, stiff = Belt(["Blouse"]), Skin(["Body"]), Skin([belted.name])

    def borne(place):
        nods = float(eased(HANGS[1], HANGS[0], place.z))
        if nods >= 1.0:
            return [("head", 1.0)]
        told = {"head": nods * nods, "neck_01": 2.0 * nods * (1.0 - nods)}
        for bone, weight in trunk.at(place):
            told[bone] = told.get(bone, 0.0) + weight * (1.0 - nods) ** 2
        # On its own way it went into her neck as she turned her head, and out again at her collar.
        far = neck.find_nearest(place, LIES[1])[3]
        lies = 0.0 if far is None else 1.0 - float(eased(*LIES, far))
        if lies > 0.0:
            told = {bone: weight * (1.0 - lies) for bone, weight in told.items()}
            for bone, weight in nape.at(place):
                told[bone] = told.get(bone, 0.0) + weight * lies
        # So does what lies on her collar with that: it is stiff, and goes neither way.
        where, out, _, far = collar.find_nearest(place, LIES[1])
        if where is not None and (place - where).dot(out) > 0.0:
            lies = 1.0 - float(eased(*LIES, far))
            told = {bone: weight * (1.0 - lies) for bone, weight in told.items()}
            for bone, weight in stiff.at(where):
                told[bone] = told.get(bone, 0.0) + weight * lies
        return four(told)

    return locks.put("Pompadour" + SOAKED + LOCKS, rig, borne)


def pompadour(rig, skin, ear):
    """Up off her brow all round to the knot on her crown, that wound round itself."""
    locks = Locks(1912)
    rng = locks.rng
    sheet, coil = shells("Pompadour", "hair_up", 1, 14)[:2]
    middle = coil.points.mean(axis=0)
    seat = np.array([middle[0], middle[1], coil.points[:, 2].min()])
    waves = Waves(seat, rng)
    sheet = settled(waves.raised(gathered(sheet, seat, rng)), skin, 0.022)
    sides, open_ = sheet.edges()
    brow, crown = np.zeros((2, len(sheet.points)), dtype=bool)
    brow[sides[open_].ravel()] = True
    off = np.linalg.norm(sheet.points - seat, axis=1)
    crown[off < max(0.026, off.min() + 0.012)] = True
    share = sheet.between(brow & ~crown, crown)
    combed = sheet.climbing(share)
    strays = straying(rng, 0.0016)
    # Whole but where it lies on her skin by the line: seen past, a roll thin at its foot is a hole.
    on, up = skin.nearest(sheet.points)
    stands = eased(0.0007, 0.0017, np.sum((sheet.points - on) * up, axis=1))
    inward = eased(-0.002, 0.0030, off_the_line(sheet) + strays(sheet.points))
    there = np.maximum(np.maximum(inward, stands), eased(0.050, 0.030, off))
    deep = np.array([0.0, sheet.points[:, 1].mean(), 1.60])
    locks.under(sheet, share, there, stands, (deep, seat - deep), waves.aside(sheet, combed))
    locks.under(coil, np.zeros(len(coil.points)))

    def up_to_it(at):
        near = sheet.weights(at)
        return waves.swayed(unit(near @ combed), unit(near @ sheet.ways), at)

    def stops(at):
        return np.maximum(np.linalg.norm(at - seat, axis=1) - 0.022, 0.0)

    rim = sheet.rim()
    # Those that make its line, from the skin: thin where they begin, broader the further in.
    fringe(locks, sheet, skin, rim, up_to_it, 2100, (-0.0030, 0.0110), (0.035, 0.085), strays)
    for count, out, wide, most, late in (
        (560, (-0.0070, 0.0010), 0.0038, 0.0010, 2.0),
        (340, (-0.0090, 0.0010), 0.0075, 0.0018, 1.5),
        (210, (-0.0120, -0.0030), 0.0100, 0.0030, 1.3),
    ):
        roots = before_the_line(rim, count, up_to_it, skin, out, rng, strays)
        line, normals = walked(
            sheet, roots, up_to_it, rng.uniform(0.09, 0.20, count), 13, rng, 0.10, stops
        )
        line = lifted(line, normals, most, rng)
        line, normals = rooted(line, normals, skin, 0.012)
        locks.lay(line, normals, wide * rng.uniform(0.7, 1.2, count), late=late)
    # All over it, some standing a little off.
    for count, most, wide in ((640, 0.0022, 0.011), (90, 0.0050, 0.006)):
        roots = sheet.scattered(count, rng)
        line, normals = walked(
            sheet, roots, up_to_it, rng.uniform(0.06, 0.15, count), 11, rng, 0.16, stops
        )
        locks.lay(
            lifted(line, normals, most, rng, 0.2), normals, wide * rng.uniform(0.7, 1.2, count)
        )
    # The knot: round and round, those on its top drawn in to its middle.
    count = 190

    def round_it(at):
        off = at - middle
        round_ = np.stack([-off[:, 1], off[:, 0], np.zeros(len(at))], axis=1)
        return unit(round_) + 0.18 * unit(-off * [1.0, 1.0, 0.0]) + np.array([0.0, 0.0, 0.10])

    roots = coil.scattered(count, rng)
    line, normals = walked(coil, roots, round_it, rng.uniform(0.06, 0.12, count), 13, rng, 0.10)
    locks.lay(
        lifted(line, normals, 0.0022, rng, 0.2), normals, 0.009 * rng.uniform(0.7, 1.2, count)
    )
    # What would not go up: short and thin along the line, and a wisp at the nape and before each ear.
    for count, out, long, wide, lift in (
        (1300, (-0.003, 0.0085), (0.010, 0.030), 0.0009, 0.0018),
        (190, (0.000, 0.0100), (0.022, 0.050), 0.0012, 0.0075),
    ):
        roots = before_the_line(rim, count, up_to_it, skin, out, rng, strays)
        line, normals = walked(skin, roots, up_to_it, rng.uniform(*long, count), 6, rng, 0.45)
        line = lifted(line, normals, lift, rng, 0.0, 1.0)
        wide = wide * rng.uniform(0.6, 1.3, count)
        locks.lay(line, normals, wide, (SHORT + 0.2, SHORT + 1.0), of=FEW * 0.7)
    for of, count in ((sheet, 760), (coil, 130)):
        loose(locks, of, up_to_it if of is sheet else round_it, count, arched=0.7)
    singly(locks, sheet, skin, rim, up_to_it, 620, (0.018, 0.046), strays)
    hangs = rim.mean(axis=1)
    nape = (hangs[:, 1] > 0.02) & (hangs[:, 2] < 1.55)
    ears = (hangs[:, 1] < 0.0) & (hangs[:, 1] > -0.05) & (hangs[:, 2] < 1.62)
    for where, count, long in ((nape, 90, (0.012, 0.032)), (ears, 40, (0.012, 0.030))):
        if not where.any():
            continue

        def falls(at):
            return np.stack([at[:, 0] * 1.5, 0.25 * np.sign(at[:, 1]), np.full(len(at), -1.0)], 1)

        roots = before_the_line(rim[where], count, falls, skin, (-0.003, 0.0), rng)
        line, normals = walked(skin, roots, falls, rng.uniform(*long, count), 8, rng, 0.7)
        line = lifted(line, normals, 0.0030, rng, 0.0, 1.0)
        wide = 0.0014 * rng.uniform(0.6, 1.2, count)
        locks.lay(line, normals, wide, (0.30, 1.0), of=FEW * 0.7)
    tendrils(locks, skin, hangs, ear)
    return locks.put("Pompadour" + LOCKS, rig)


class Waves:
    """Hair that was wound up for the night: in waves that run round the head, out from its knot."""

    def __init__(self, seat, rng):
        self.seat, self.late = seat, rng.uniform(0.0, 6.28, 3)

    def at(self, places):
        """How far through its wave each place is, and how much of one there is there."""
        off = places - self.seat
        far, turn = np.linalg.norm(off, axis=1), np.arctan2(off[:, 0], -off[:, 1])
        late = sum(
            much * np.sin(many * turn + own)
            for much, many, own in zip((0.9, 0.6, 0.3), (2.0, 5.0, 11.0), self.late)
        )
        return 6.28 * far / WAVES + late, eased(0.028, 0.055, far)

    def raised(self, sheet):
        phase, share = self.at(sheet.points)
        share = share * eased(0.0, 0.022, off_the_line(sheet))
        high = WAVED * share * np.sin(phase)
        return Sheet(sheet.points + sheet.ways * high[:, None], sheet.tris, sheet.soft)

    def swayed(self, ways, up, places):
        phase, share = self.at(places)
        return turned(ways, up, SWAYED * share * np.cos(phase))

    def aside(self, sheet, combed):
        """From each of its places to where the hairs there would run if they ran straight."""
        phase, share = self.at(sheet.points)
        far = SWAYED * WAVES / 6.28 * share * np.sin(phase)
        return unit(np.cross(sheet.ways, combed)) * far[:, None]


def tendrils(locks, skin, hangs, ear):
    """What has come down before her ears and at her nape: a thin lock each, loosely curled."""
    rng, rows = locks.rng, 22
    down = np.linspace(0.0, 1.0, rows)
    places = []
    for side in (-1.0, 1.0):
        by = hangs[(hangs[:, 0] * side > 0.0) & (hangs[:, 2] < ear.top + 0.03)]
        for before, long, curls, many in ((0.024, 0.074, 1.7, 26), (0.031, 0.050, 1.2, 12)):
            root = by[np.argmin(np.abs(by[:, 1] - (ear.front - before)))]
            places.append((root, (0.10 * side, 0.10, -1.0), long, curls, many))
    nape = hangs[(hangs[:, 1] > 0.0) & (hangs[:, 2] < ear.top - 0.04)]
    for aside in (-0.92, -0.6, -0.22, 0.3, 0.66, 0.95):
        root = nape[np.argmin(np.abs(nape[:, 0] - aside * np.abs(nape[:, 0]).max()))]
        long = rng.uniform(0.026, 0.044)
        places.append((root, (0.5 * aside, 0.12, -1.0), long, rng.uniform(0.8, 1.3), 12))
    for root, leans, long, curls, many in places:
        start, out = skin.nearest(root[None])
        falls = unit(np.array([leans]))
        aside = unit(np.cross(falls, out))
        out = unit(np.cross(aside, falls))
        turn = rng.uniform(0.0, 6.28) + 6.28 * curls * down**0.85
        wide = 0.0052 * down**0.7 * (1.0 - 0.3 * down)
        middle = start + falls * (long * down)[:, None]
        middle += aside * (wide * np.sin(turn))[:, None]
        middle += out * (CLOSE + wide * (0.9 + 0.7 * np.cos(turn)))[:, None]
        # Open at its root, drawn together and then loose again at its end.
        opens = np.interp(down, [0.0, 0.25, 0.7, 1.0], [0.0030, 0.0014, 0.0012, 0.0024])
        own = rng.normal(0.0, 1.0, (2, many, 1, 1))
        line = middle[None] + (own[0] * aside + own[1] * out * 0.6) * opens[None, :, None]
        ends = rng.uniform(0.72, 1.0, many)[:, None] * down[None]
        line = np.stack(
            [[np.interp(at, down, one[:, k]) for k in range(3)] for at, one in zip(ends, line)]
        ).transpose(0, 2, 1)
        # Clear of her cheek all the way.
        flat = line.reshape(-1, 3)
        on, up = skin.nearest(flat)
        high = np.sum((flat - on) * up, axis=1)
        flat = flat + up * np.maximum(2.0 * CLOSE - high, 0.0)[:, None]
        locks.lay(
            flat.reshape(many, rows, 3),
            up.reshape(many, rows, 3),
            0.0015 * rng.uniform(0.7, 1.3, many),
            (0.02, 1.0),
            rolls=0.8,
            taper=(0.9, 0.6),
            of=5.0 / 18.0,
        )


def gathered(sheet, seat, rng):
    """In sections that run up to the knot, as hair is taken up: no one smooth roll."""
    off = sheet.points - seat
    turn = np.arctan2(off[:, 0], -off[:, 1])
    deep = np.zeros(len(turn))
    for many, much in ((9, 0.0011), (17, 0.0013), (31, 0.0009)):
        deep += much * np.sin(many * turn + rng.uniform(0.0, 6.28))
    # Full over the roll, none where they are held.
    share = eased(0.030, 0.060, np.linalg.norm(off, axis=1))
    return Sheet(sheet.points + sheet.ways * (deep * share)[:, None], sheet.tris, sheet.soft)


def singly(locks, sheet, skin, rim, toward, count, long, strays, out=(-0.0025, 0.0070)):
    """Two or three hairs together that begin before the line and go in under the rest.

    Hairs thinner than a pixel only darken the skin there, in a band: a wig's edge.
    """
    rng = locks.rng
    share = rng.random(count) ** 1.5
    roots = before_the_line(rim, count, toward, skin, (0.0, 0.0), rng, strays)
    before = out[0] + (out[1] - out[0]) * share
    roots, _ = skin.nearest(roots - unit(toward(roots)) * before[:, None])
    line, normals = walked(sheet, roots, toward, rng.uniform(*long, count), 9, rng, 0.30)
    line = lifted(line, normals, 0.0016, rng)
    line, normals = rooted(line, normals, skin, 0.010)
    wide = 0.0016 * rng.uniform(0.7, 1.3, count)
    locks.lay(line, normals, wide, (0.10, 0.86), rolls=0.8, taper=(0.8, 0.6), of=2.0 / 18.0)


def loose(locks, sheet, toward, count, stands=1.0, arched=0.0):
    """Single hairs that have worked loose: along with the rest, then out of it and round.

    `arched` is the share of them held at both ends: out of the rest midway and in again.
    """
    rng, rows = locks.rng, 12
    roots = sheet.scattered(count, rng)
    line, normals = walked(sheet, roots, toward, rng.uniform(0.030, 0.085, count), rows, rng, 0.5)
    down = np.linspace(0.0, 1.0, rows)[None, :, None]
    along = unit(np.gradient(line, axis=1))
    aside = unit(np.cross(along, normals))
    held = (np.arange(count) < arched * count)[:, None, None]
    rises = np.where(held, 0.55 * np.sin(math.pi * down) ** 1.3, down**1.7)
    out = stands * rng.uniform(0.0020, 0.0135, count)[:, None, None] * rises
    beat, start = rng.uniform(3.0, 8.0, (2, count))
    curl = np.sin(start[:, None, None] + beat[:, None, None] * down) * down
    line = (
        line
        + normals * (CLOSE + out)
        + aside * curl * rng.uniform(0.001, 0.006, count)[:, None, None]
    )
    locks.lay(line, normals, 0.0021, (0.12, 0.93), rolls=1.2, taper=(1.0, 0.7), of=2.0 / 18.0)


def over_his_brow(locks, both):
    """What has come forward out of a man's combed-back hair: most of it to one side, no two alike."""
    for through, many, wide, points in (
        (((-18, 1.700), (-4, 1.682), (13, 1.660), (27, 1.634), (34, 1.609)), 17, 0.0036, 3),
        (((-6, 1.700), (8, 1.680), (25, 1.655), (41, 1.627), (50, 1.598)), 14, 0.0034, 3),
        (((8, 1.700), (24, 1.676), (42, 1.646), (57, 1.612)), 11, 0.0032, 2),
        (((-24, 1.698), (-16, 1.678), (-3, 1.656), (7, 1.636)), 6, 0.0026, 2),
        (((-38, 1.697), (-44, 1.676), (-46, 1.652), (-41, 1.630)), 7, 0.0028, 2),
        (((-60, 1.688), (-64, 1.660), (-65, 1.628), (-60, 1.600)), 9, 0.0030, 2),
        (((-10, 1.698), (2, 1.672), (9, 1.645), (8, 1.622)), 2, 0.0018, 1),
        (((-30, 1.696), (-31, 1.668), (-25, 1.640)), 2, 0.0018, 1),
        (((20, 1.698), (30, 1.664), (33, 1.630), (28, 1.600)), 2, 0.0018, 1),
    ):
        clinging(locks, both, through, many, wide, 0.72 * wide, points)


def combed_back(rig, skin, ear, style, picture, soaked=False):
    """A man's: oiled, back from his brow and round behind; down before the ears and at the nape."""
    locks = Locks(1912 + len(style), ear)
    rng = locks.rng
    sheet = settled(short_of(shells(style, picture, 2 if soaked else 1, 6)[0], ear), skin, 0.022)
    deep = np.array([0.0, sheet.points[:, 1].mean(), 1.60])
    about = (deep, np.array([0.0, 0.21, 1.50]) - deep)
    if soaked:
        sheet = settled(sodden(sheet, skin, 0.62), skin, 0.018)
        # Combed back, a hair keeps its turn about the line it is combed along.
        grows = np.pad(0.080 * round_the_line(sheet.points, *about), ((0, 0), (0, 1)))
        sheet = settled(in_hanks(sheet, grows, rng, 0.0080, 0.0030), skin, 0.010)
        sheet.soft = 0.0032
    both = sheet.over(skin)

    def back(at):
        behind = np.array([0.0, 0.21, 1.50]) - at
        whisker = eased(1.630, 1.595, at[:, 2]) * eased(0.012, -0.012, at[:, 1])
        down = np.stack([at[:, 0] * 0.0, np.full(len(at), 0.25), np.full(len(at), -1.0)], 1)
        nape = eased(1.60, 1.56, at[:, 2]) * eased(0.0, 0.02, at[:, 1])
        share = np.maximum(whisker, nape)[:, None]
        return unit(behind) * (1.0 - share) + unit(down) * share

    rim, strays = sheet.rim(), straying(rng, 0.0016)
    nape = rim[rim[..., 1].min(axis=1) > 0.0][..., 2].min() - 0.006

    def floor(at):
        """Where he is cut: at his ears' middle before them, and behind at the nape."""
        return ear.top - 0.030 + (nape - ear.top + 0.030) * eased(-0.015, 0.005, at[:, 1])

    print("hair: %s cut at %.3f by the ears and %.3f behind" % (style, ear.top - 0.030, nape))
    behind = sheet.points[:, 1]
    # Next to nothing under them at the line: there each hair stands on the skin alone.
    inward = off_the_line(sheet) + strays(sheet.points)
    combed = (behind - behind.min()) / np.ptp(behind)
    locks.under(sheet, combed, eased(0.002, 0.014, inward), about=about)
    ahead = rim[rim[..., 1].max(axis=1) < -0.012]
    fringe(locks, both, skin, ahead, back, 1500, (-0.0050, 0.0075), (0.030, 0.070), strays, floor)
    for count, out, wide, most, long, late in (
        (420, (-0.0090, 0.0000), 0.0040, 0.0009, (0.035, 0.08), 2.0),
        (180, (-0.0120, -0.0040), 0.0085, 0.0018, (0.06, 0.11), 1.4),
    ):
        roots = before_the_line(rim, count, back, skin, out, rng, strays)
        long = cut_at(floor, both, roots, back, rng.uniform(*long, count), rng)
        kept = long > SHORTEST
        line, normals = walked(both, roots[kept], back, long[kept], 10, rng, 0.08)
        line = lifted(line, normals, most, rng)
        line, normals = rooted(line, normals, skin, 0.009)
        locks.lay(line, normals, wide * rng.uniform(0.7, 1.2, kept.sum()), late=late)
    # Over the whole of it, a second time finer: seen from above, no bare sheet between them.
    for count, most, wide, long in (
        (420, 0.0016, 0.009, (0.04, 0.085)),
        (620, 0.0012, 0.0055, (0.03, 0.07)),
    ):
        roots = sheet.scattered(count, rng)
        line, normals = walked(sheet, roots, back, rng.uniform(*long, count), 7, rng, 0.10)
        line = lifted(line, normals, most, rng, 0.2)
        locks.lay(line, normals, wide * rng.uniform(0.7, 1.2, count))
    # Short and thin along the line, over the skin: out past it where they grow down.
    for count, out, long in (
        (1100, (-0.004, 0.005), (0.009, 0.020)),
        (900, (0.001, 0.0095), (0.005, 0.011)),
    ):
        roots = before_the_line(rim, count, back, skin, out, rng, strays)
        line, normals = walked(skin, roots, back, rng.uniform(*long, count), 4, rng, 0.35)
        line = lifted(line, normals, 0.0009, rng, 0.3, 1.0)
        wide = 0.0013 * rng.uniform(0.6, 1.3, count)
        locks.lay(line, normals, wide, (SHORT + 0.2, SHORT + 1.0), of=FEW)
    if not soaked:
        loose(locks, sheet, back, 260, stands=0.5)
    whiskers(locks, skin, ear)
    if soaked:
        over_his_brow(locks, both)
    return locks.put(style + (SOAKED if soaked else "") + LOCKS, rig)


def short_of(sheet, ear):
    """Its line drawn back aslant from the temples to the ears; under their tops whiskers take over."""

    def gone(at):
        ahead, over = ear.front - at[:, 1], at[:, 2] - ear.top
        aslant = (ahead > 0.021 + 0.75 * np.maximum(over, 0.0)) & (over < 0.055)
        return aslant | (ahead > -0.004) & (over < 0.004)

    return sheet.without(gone)


def whiskers(locks, skin, ear, press=lambda line: line):
    """Short hairs before each ear, fewer and fewer down to its middle."""
    rng = locks.rng

    def falls(at):
        return np.tile(np.array([0.0, 0.14, -1.0]), (len(at), 1))

    for count, low, high, share in ((1500, 0.0, 0.55, 0.15), (700, 0.35, 1.0, 0.30)):
        down = low + (high - low) * rng.random(count)
        side = np.where(rng.random(count) < 0.5, -1.0, 1.0)
        ahead = 0.004 + rng.random(count) * (0.026 - 0.016 * eased(0.1, 0.7, down))
        roots = np.stack([side * 0.085, ear.front - ahead, ear.top + 0.014 - 0.046 * down], axis=1)
        roots, _ = skin.nearest(roots)
        line, normals = walked(skin, roots, falls, rng.uniform(0.007, 0.014, count), 4, rng, 0.35)
        line = lifted(line, normals, 0.0012 * (1.0 - low), rng, 0.2, 1.0)
        short = (SHORT + share, SHORT + 1.0)
        locks.lay(press(line), normals, 0.0014 * rng.uniform(0.6, 1.3, count), short, of=FEW)


def painted_brows(count, rng):
    """Places on the brows, as many where their picture has more hair; and each brow's course."""
    body = bpy.data.objects["Body"]
    mesh = body.data
    slot = next(i for i, m in enumerate(mesh.materials) if m and m.name.split(".")[0] == "Brows")
    mesh.calc_loop_triangles()
    faces = highest([face for face in mesh.loop_triangles if face.material_index == slot], mesh, 2)
    turn = np.array(body.matrix_world)
    corners = np.array([[mesh.vertices[v].co for v in face.vertices] for face in faces])
    corners = corners @ turn[:3, :3].T + turn[:3, 3]
    uvs = np.array([[mesh.uv_layers.active.data[loop].uv for loop in face.loops] for face in faces])
    picture = shown_alpha("brows")
    areas = np.linalg.norm(
        np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1
    )
    which = rng.choice(len(faces), count * 40, p=areas / areas.sum())
    u, v = np.sqrt(rng.random(len(which)))[:, None], rng.random(len(which))[:, None]
    of = [1 - u, u * (1 - v), u * v]
    at = sum(corners[which, i] * of[i] for i in range(3))
    uv = sum(uvs[which, i] * of[i] for i in range(3)) % 1.0
    high, wide = picture.shape
    seen = picture[(uv[:, 1] * (high - 1)).astype(int), (uv[:, 0] * (wide - 1)).astype(int)]
    return at[rng.random(len(at)) < seen]


def highest(faces, mesh, count):
    """Those of the `count` highest pieces they make: the brows, of what is painted as brows are."""
    piece = {vert: vert for face in faces for vert in face.vertices}

    def of(vert):
        while piece[vert] != vert:
            vert = piece[vert]
        return vert

    for face in faces:
        for vert in face.vertices[1:]:
            piece[of(vert)] = of(face.vertices[0])
    high = {}
    for vert in piece:
        high.setdefault(of(vert), []).append(mesh.vertices[vert].co.z)
    kept = sorted(high, key=lambda one: -np.mean(high[one]))[:count]
    return [face for face in faces if of(face.vertices[0]) in kept]


def shown_alpha(name):
    """A figure's picture's cover, its first row at the foot, as a uv has it."""
    image = bpy.data.images.load(PICTURES % name, check_existing=True)
    wide, high = image.size
    return np.array(image.pixels[:], dtype=np.float32).reshape(high, wide, 4)[..., 3]


def brows(rig, skin, woman):
    """Single hairs over the painted brows: up at their inner ends, then out along them, and down."""
    locks = Locks(1066)
    rng = locks.rng
    painted = painted_brows(4000, rng)
    many, long, spread, thin = (230, 0.0060, 0.0004, 0.72) if woman else (310, 0.0084, 0.0019, 0.74)
    # A man's end blunt: drawn out to the picture's own point, a last hair or two is a pencil's line.
    tail, last = (1.0, 0.3) if woman else (0.84, 0.75)
    for side in (-1.0, 1.0):
        of = painted[np.sign(painted[:, 0]) == side]
        ends = np.percentile(np.abs(of[:, 0]), (1.0, 99.0))
        along = np.clip((np.abs(of[:, 0]) - ends[0]) / np.ptp(ends), 0.0, 1.0)
        # Its middle's height by how far out, from what is painted there.
        steps = np.linspace(0.0, 1.0, 9)
        course = [of[np.abs(along - step) < 0.09, 2] for step in steps]
        middle = np.array([np.median(z) for z in course])
        half = np.array([max(np.ptp(np.percentile(z, (10, 90))) * 0.5, 0.0012) for z in course])
        roots = of[along <= tail]
        roots = roots[rng.permutation(len(roots))[:many]]
        share = np.clip((np.abs(roots[:, 0]) - ends[0]) / np.ptp(ends), 0.0, 1.0)
        thick = np.interp(share, (0.0, 0.2, 0.7, 1.0), (0.7, 1.0, 0.8, last))
        roots[:, 2] += rng.normal(0.0, spread, len(roots)) * thick
        roots, _ = skin.nearest(roots)
        aside = np.clip(
            (roots[:, 2] - np.interp(share, steps, middle)) / np.interp(share, steps, half), -1, 1
        )
        climbs = np.interp(share, (0.0, 0.12, 0.45, 1.0), (68.0, 42.0, 14.0, -16.0))
        climbs = np.radians(climbs - 20.0 * aside + rng.normal(0.0, 8.0, len(roots)))
        ways = np.stack([side * np.cos(climbs), np.full(len(roots), 0.25), np.sin(climbs)], axis=1)
        lengths = long * np.interp(share, (0.0, 0.2, 0.6, 1.0), (0.72, 1.0, 1.0, 0.62))
        lengths *= rng.uniform(0.75, 1.15, len(roots))
        line, normals = walked(skin, roots, lambda at, ways=ways: ways, lengths, 4, rng, 0.18)
        line = lifted(line, normals, 0.0008, rng, 0.1, 1.0)
        wide = 0.0011 * thin * rng.uniform(0.7, 1.2, len(roots))
        locks.lay(line, normals, wide, (SHORT + 0.12, SHORT + 1.0), of=0.28)
    return locks.put(BROWS, rig)


def moustache(rig, skin, figure):
    """A man's of 1912, clipped to his lip: down from under his nose, then out along it and down."""
    locks = Locks(1884)
    reach, thin, long = MOUSTACHES.get(figure, (0.0365, 0.0, 1.0))
    rng = locks.rng
    of = there("Moustache")
    turn = np.array(of.matrix_world)
    painted = np.array([v.co for v in of.data.vertices]) @ turn[:3, :3].T + turn[:3, 3]
    low, high = painted[:, 2].min(), painted[:, 2].max()
    ends, front = np.abs(painted[:, 0]).max(), painted[:, 1].min()
    for side in (-1.0, 1.0):
        count = 900
        along = rng.random(count) ** 0.85
        # From the groove under the nose out past the corner of the mouth, narrower and lower.
        top = np.interp(along, (0.0, 0.25, 0.6, 1.0), (0.88, 0.96, 0.80, 0.30))
        foot = np.interp(along, (0.0, 0.25, 0.6, 1.0), (0.46, 0.40, 0.26, 0.00)) + thin
        x = 0.0014 + reach * along
        # As far ahead as the painted one is there: from further off, a nose is the nearest skin.
        ahead = front + np.ptp(painted[:, 1]) * (x / ends) ** 2
        high_up = low + (high - low) * (foot + (top - foot) * rng.random(count))
        roots = np.stack([side * x, ahead, high_up], axis=1)
        roots, _ = skin.nearest(roots)
        falls = np.interp(along, (0.0, 0.15, 0.5, 1.0), (74.0, 58.0, 36.0, 30.0))
        falls = np.radians(falls + rng.normal(0.0, 9.0, count))
        ways = np.stack([side * np.cos(falls), np.full(count, 0.22), -np.sin(falls)], axis=1)
        lengths = np.interp(along, (0.0, 0.4, 1.0), (0.0085, 0.0125, 0.0115)) * long
        lengths *= rng.uniform(0.75, 1.15, count)
        line, normals = walked(skin, roots, lambda at, ways=ways: ways, lengths, 5, rng, 0.22)
        line = lifted(line, normals, 0.0030, rng, 0.1, 0.8)
        wide = 0.0013 * rng.uniform(0.7, 1.2, count)
        locks.lay(line, normals, wide, (SHORT + 0.10, SHORT + 1.0), rolls=0.5, of=FEW)
    return locks.put(MOUSTACHE, rig)


def below_a_hat(rig, skin, ear, style, picture):
    """What shows of a man's under a hat: cropped, down over his temples, whiskers and nape."""
    locks = Locks(1912 + len(style), ear)
    rng, head = locks.rng, Head()
    sheet = settled(short_of(shells(style, picture, 1, 6)[0], ear), skin, 0.022)

    def over(at):
        return at[..., 2] - np.vectorize(lambda y: head.foot(Vector((0.0, y, 0.0))))(
            at[..., 1] - head.middle.y
        )

    def pressed(at):
        """Kept inside the band, and by less and less below it."""
        off = at - np.array(head.middle)
        phi = np.arctan2(off[..., 0], -off[..., 1])
        far = np.hypot(off[..., 0], off[..., 1])
        most = np.vectorize(head.reach)(phi) + BAND_GAP - 0.0032
        most = most + 0.022 * eased(0.0, HAIR_PRESSED, -over(at))
        share = np.minimum(1.0, most / np.maximum(far, 1e-6))[..., None]
        return np.array(head.middle) + off * np.concatenate([share, share, share**0], axis=-1)

    def down(at):
        ahead = eased(0.0, -0.05, at[:, 1])[:, None]
        back = np.array([0.0, 1.0, -0.55]) * ahead + np.array([0.0, 0.35, -1.0]) * (1.0 - ahead)
        whisker = eased(1.625, 1.600, at[:, 2]) * eased(0.012, -0.012, at[:, 1])
        return back * (1.0 - whisker[:, None]) + np.array([0.0, 0.12, -1.0]) * whisker[:, None]

    rim, strays = sheet.rim(), straying(rng, 0.0016)
    line_of = rim[over(rim).max(axis=1) < -0.004]
    inward = off_the_line(sheet) + strays(sheet.points)
    inward = np.where(over(sheet.points) > -0.012, np.maximum(inward, 0.010), inward)
    high, both = sheet.points[:, 2], sheet.over(skin)
    locks.under(sheet, (high.max() - high) / np.ptp(high), eased(0.002, 0.012, inward))
    for count, out, wide, most, long, late in (
        (1500, (-0.0050, 0.0130), 0.0014, 0.0010, (0.012, 0.028), 1.5),
        (380, (-0.0080, 0.0060), 0.0040, 0.0016, (0.016, 0.032), 1.6),
    ):
        roots = before_the_line(line_of, count, down, skin, out, rng, strays)
        line, normals = walked(both, roots, down, rng.uniform(*long, count), 8, rng, 0.22)
        line = lifted(line, normals, most, rng)
        line, normals = rooted(line, normals, skin, 0.007)
        of = FEW if wide < 0.002 else 1.0
        locks.lay(pressed(line), normals, wide * rng.uniform(0.7, 1.2, count), late=late, of=of)
    count = 620
    roots = sheet.scattered(count, rng)
    line, normals = walked(sheet, roots, down, rng.uniform(0.016, 0.036, count), 7, rng, 0.25)
    line = pressed(lifted(line, normals, 0.0022, rng, 0.2, 0.7))
    locks.lay(line, normals, 0.0050 * rng.uniform(0.7, 1.2, count))
    for count, out, long in (
        (900, (-0.004, 0.005), (0.006, 0.014)),
        (800, (0.001, 0.0095), (0.004, 0.009)),
    ):
        roots = before_the_line(line_of, count, down, skin, out, rng, strays)
        line, normals = walked(skin, roots, down, rng.uniform(*long, count), 4, rng, 0.4)
        line = lifted(line, normals, 0.0010, rng, 0.3, 1.0)
        wide = 0.0013 * rng.uniform(0.6, 1.3, count)
        locks.lay(pressed(line), normals, wide, (SHORT + 0.2, SHORT + 1.0), of=FEW)
    whiskers(locks, skin, ear, pressed)
    return locks.put(style + LOCKS, rig)


def grow(rig, figure):
    skin, ear = skin_of()
    if there("Pompadour") is not None:
        made = [pompadour(rig, skin, ear)] + (
            [let_down(rig, skin, ear)] if figure in IN_THE_SEA else []
        )
    else:
        ways = (False, True) if figure in IN_THE_SEA else (False,)
        made = [combed_back(rig, skin, ear, "HairSlick", "hair_slick", soaked) for soaked in ways]
        made += [below_a_hat(rig, skin, ear, "HairSlickCapped", "hair_slick")]
    made.append(brows(rig, skin, there("Pompadour") is not None))
    if there("Moustache") is not None:
        made.append(moustache(rig, skin, figure))
    print("hair: " + ", ".join("%s %d" % (o.name, len(o.data.polygons)) for o in made if o))
