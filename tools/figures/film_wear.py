"""What only the film's people wear (ADR 0369): run by tools/figures/film.py on a figure of ours.

A bridge coat to the knee, double-breasted, its lapels folded back off the throat and its collar up,
over the jacket's own trousers; an officer's peaked cap; a seaman's knitted one; a muffler; and the cork
lifebelt every soul aboard was given, six blocks before and six behind. Modelled here over each
figure's own clothes, in Blender's axes: a figure faces -Y, +X is its left, Z up, metres.
"""

import math

import bmesh
import bpy
import numpy as np
from gltf_art import BUN_HAIR
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
from rework import (
    BAND_GAP,
    BAND_Z,
    UP,
    Head,
    Skin,
    crisp,
    faced,
    fan,
    inside_band,
    lay_uv,
    neck_axis,
    put,
    rings_joined,
    smoothstep,
    there,
    tree_of,
)

# Columns round the coat, and how many of them an armhole takes on either side of straight out.
AROUND = 64
ARM = 5
SIDE = AROUND // 4
# Metres up: the hem, the armpits, and rows between.
HEM = 0.41
ARMPIT = 1.235
RISES = 7
# Columns to either side of the throat that are neck, not shoulder.
NECK = 5
# Metres the coat stands off what it is worn over.
OFF = 0.012
# Metres its shoulders are off the skin at least.
CLEARS = 0.017
WRIST = 0.672
ELBOW = 0.429
# Metres out along an arm: where a coat's turned-back cuff begins; and on it, from there, an officer's
# three laces: how far the first lies, how far apart they are, how wide and how thick.
CUFF = 0.603
LACES, LACES_APART, LACE, THICK = 0.0138, 0.0131, 0.0064, 0.0007
# Its lapels, seen from before: where a front folds back by the neck and at its foot, a hand past
# the middle, and the lapel's own edge from there up to its point.
FOLDS, FOOT = (0.060, 1.458), (-0.075, 1.200)
LAPEL = (
    FOOT,
    (-0.045, 1.206),
    (0.000, 1.224),
    (0.050, 1.262),
    (0.078, 1.296),
    (0.104, 1.332),
    (0.125, 1.367),
    (0.143, 1.404),
)
# Metres of its shirt's cuff within a sleeve: longer, it comes through one that bends.
LINEN = 0.016
# A lifebelt: metres its canvas stands off the cloth, its cork off that, and its edge is turned in.
CANVAS, CORK, EDGE = 0.018, 0.034, 0.045
# Half how wide it is at its foot and, cut away for the arms, at its top before and behind; the
# heights that is done between. Further out the cloth goes with the arm, and came through it.
BELT_WIDE, BELT_TOP, BELT_ARMS = 0.162, (0.098, 0.110), (1.19, 1.33)
# Its blocks of cork, across and up; half how wide the gap for a neck is; and on its map, metres of
# canvas, where its back begins and where its hem and its tapes lie.
COLUMNS = ((-0.150, -0.008), (0.008, 0.150))
ROWS = ((1.035, 1.145), (1.157, 1.267), (1.279, 1.389))
NECK_HALF, BEHIND, HEMMED = 0.070, 2.0, -1.5
# How far a block of cork leans at most, over how high it is: over a bust it stood out like a shelf.
BOARD_LEANS = 0.10
# Metres in from its edge over which a garment under it comes to go as it goes, and to be pressed in;
# and what of a man's is starched.
GOES_WITH_IT, PRESSED_BY_IT = (-0.034, 0.010), (-0.014, 0.012)
# Metres off her neck's middle out of which a blouse is no more its collar, that the straps pressed
# through her neck.
HER_COLLAR = (0.104, 0.084)
# And what is starched: it goes with his neck right up to a strap.
HELD_BY_IT = (0.0, 0.010)
STARCHED = ("Front", "Open", "Tie", "Collar", "Waistcoat")
# Metres each lies under it, by how a garment's name ends: at one depth, linen came through a coat.
LIES_UNDER = {
    "Waistcoat": 0.0160,
    "Front": 0.0175,
    "Open": 0.0175,
    "Tie": 0.0155,
    "Collar": 0.0140,
}
# Metres a strap sinks into a shoulder, those are lower with the arms down than straight out; and those
# it goes further out over one than it left the panel, by the neck: a coat's collar bore it up like a
# bridge, and a woman's bowed neck came through it. Its other edge goes out by the last of them, and
# hangs over the shoulder's slope so far: stiff, it stood off that like a wing.
SINKS, CLEARS_COLLAR = 0.016, 0.018
CLEARS_OUTSIDE, HANGS_OVER = 0.002, 0.021
# Hers goes out so far by the neck and at its other edge, past the stand of a jacket's collar, whose
# fall is pressed flat in under it; metres it lies on her cloth, and its other edge hangs lower; and
# where along it, from a panel's top on, it goes with her shoulder as that cloth does. Stiff and sunk
# like a man's, her collar cut through it in rags, and her sleeve with every arm she bent.
HERS_GOES, HERS_LIES, HERS_HANGS, HERS_FREE = (0.025, 0.009), 0.0050, 0.0085, (0.03, 0.32)
# Metres within which two layers of her jacket are its cloth and its lining, not a collar over it.
LINED = 0.0045
# Metres within which two corners are one place: the two sides of a seam.
ONE_PLACE = 0.00003
# What a lifebelt is worn over: of each a second, for under one.
WORN_UNDER = tuple(
    outfit + piece
    for outfit in ("Suit", "Jacket", "Greatcoat", "Blouse")
    for piece in ("", "Front", "Open", "Tie", "Collar", "Waistcoat")
)
# What a starched collar has of the neck's turns, at its foot and at its top, metres it is thick, the
# heights over which what is fastened to it comes to go as it goes, and metres a waistcoat's left front
# goes past his middle.
STIFF, BAND, FASTENED, LAPS = (0.45, 0.64), 0.0021, (1.375, 1.425), 0.013
# Metres a muffler is kept off the inside of a turned-up collar, and those it may stand further out
# for every ring further on from that.
COLLAR_GAP, EASES = 0.0025, 0.0080
# Metres it is kept off his neck at the sides and behind, or a head turned came through it; and off
# his coat's inside.
NECK_ROOM, COAT_ROOM = 0.0050, 0.0012
# Metres a shirt's front bows out between places 4 mm apart, where nothing is close under it.
STARCH = 0.00003
# How low a waistcoat is made: one coat is buttoned over it, the other worn open.
BUTTONED_TO = {"Suit": 1.185, "Jacket": 0.938}
# Where its tape is drawn round it, in the seam between two rows of cork, and half how wide it is.
TIED, TAPE = 1.151, 0.0105
# Metres a woman's hair is put up off her scalp over the brow, at the sides and behind; those from
# the hairline its strands still lie on her skin for, thin there; and those it then swells over.
ROLL, PARTS, SWELL = (0.036, 0.036, 0.020), 0.014, 0.034
# Of that roll, what a hat leaves.
PRESSED = 0.8
# The bones that bear a lifebelt: stiff, it goes with no arm.
TRUNK = ("pelvis", "spine_01", "spine_02", "spine_03")


def material(name):
    return bpy.data.materials.get(name) or bpy.data.materials.new(name)


def way(phi):
    return Vector((math.sin(phi), -math.cos(phi), 0.0))


def shared(obj, vertex, among, shares):
    """What bones bear a vertex between them, borne by each of them as told."""
    groups = [obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name) for name in among]
    had = {group.group: group.weight for group in vertex.groups}
    whole = sum(had.get(group.index, 0.0) for group in groups)
    for group, share in zip(groups, shares):
        if group.index in had or share > 0.0:
            group.add([vertex.index], whole * share, "REPLACE")


def elbows(name, half=0.042):
    """A sleeve led from the upper arm's bone to the lower's by degrees over an elbow's length."""
    obj = there(name)
    if obj is None:
        return
    for vertex in obj.data.vertices:
        off = abs(vertex.co.x) - ELBOW
        if abs(off) < 2.0 * half:
            side = "l" if vertex.co.x > 0.0 else "r"
            low = smoothstep(-half, half, off)
            shared(obj, vertex, ("upperarm_" + side, "lowerarm_" + side), (1.0 - low, low))


def ends(obj):
    """A sleeve's end and the cuff in it go as one, more with the arm than with the hand."""
    for vertex in obj.data.vertices:
        x = abs(vertex.co.x)
        if x > WRIST - 0.09 and vertex.co.z > 1.2:
            side = "l" if vertex.co.x > 0.0 else "r"
            hand = 0.18 * smoothstep(WRIST - 0.05, WRIST, x)
            shared(obj, vertex, ("lowerarm_" + side, "hand_" + side), (1.0 - hand, hand))


def laced(obj):
    """An officer's rank round his cuffs; on a man with none, the coat's own dark binding.

    The cuff is parted at each lace's edges and bends as it does there: laid over a cuff left whole,
    a lace had the cloth come through it wherever the wrist was turned.
    """
    gilt = obj.data.materials.find("Gilt")
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    borne = mesh.verts.layers.deform.verify()
    for side in (-1, 1):
        for ring in range(3):
            edges = []
            for x in (CUFF + LACES + LACES_APART * ring, CUFF + LACES + LACES_APART * ring + LACE):
                cuff = [
                    face
                    for face in mesh.faces
                    if face.material_index == 0
                    and min(vert.co.x * side for vert in face.verts) < x
                    and max(vert.co.x * side for vert in face.verts) > x
                    and min(vert.co.x * side for vert in face.verts) > CUFF - 0.0005
                ]
                parts = {part for face in cuff for part in (*face.verts, *face.edges, face)}
                cut = bmesh.ops.bisect_plane(
                    mesh,
                    geom=list(parts),
                    dist=1e-6,
                    plane_co=(side * x, 0.0, 0.0),
                    plane_no=(1.0, 0.0, 0.0),
                )["geom_cut"]
                edges.append([part for part in cut if isinstance(part, bmesh.types.BMVert)])
            middle = sum((vert.co for vert in edges[0]), Vector()) / len(edges[0])

            def round_it(vert, middle=middle):
                return math.atan2(vert.co.y - middle.y, vert.co.z - middle.z)

            near, far = (sorted(row, key=round_it) for row in edges)
            rows = []
            for share, rise in ((0.0, -0.0002), (0.06, THICK), (0.94, THICK), (1.0, -0.0002)):
                row = []
                for one, two in zip(near, far, strict=True):
                    at = one.co.lerp(two.co, share)
                    out = Vector((0.0, at.y - middle.y, at.z - middle.z)).normalized()
                    vert = mesh.verts.new(at + out * rise)
                    for group, weight in (one if share < 0.5 else two)[borne].items():
                        vert[borne][group] = weight
                    row.append(vert)
                rows.append(row)
            faces = rings_joined(mesh, rows, gilt)
            faced(mesh, faces, Vector((side * CUFF, middle.y, middle.z)))
            for face in faces:
                face.smooth = True
            for row in rows[1:3]:
                for one, two in zip(row, row[1:] + row[:1]):
                    mesh.edges.get((one, two)).smooth = False
    mesh.to_mesh(obj.data)
    mesh.free()


# Metres along an arm from its wrist: from where a jacket's sleeve goes with the hand, to where by
# its whole share; and how far within the sleeve its shirt's cuff lies, and off the skin.
GOES_WITH_HAND, HAND_SHARE = (-0.050, 0.030), 0.42
CUFF_WITHIN, CUFF_OFF_SKIN = 0.0045, 0.0025


class Forearm:
    """The line of an arm from its elbow: how far past the wrist a point lies, and how far off it."""

    def __init__(self, rig, side):
        elbow, self.wrist = (
            rig.matrix_world @ rig.data.bones[bone + side].head_local
            for bone in ("lowerarm_", "hand_")
        )
        self.along = (self.wrist - elbow).normalized()

    def past(self, point):
        return (point - self.wrist).dot(self.along)

    def off(self, point):
        return point - self.wrist - self.along * self.past(point)

    def reach(self, tree, out, at):
        """How far out from the line cloth or skin stands, `at` past the wrist."""
        middle = self.wrist + self.along * at
        hit = first(tree, middle + out * 0.14, -out, 0.13)
        return None if hit is None else (hit - middle).dot(out)


def cuffed(rig, outfit):
    """A sleeve's end and the shirt's cuff in it borne as one, the cuff within the sleeve all round.

    The port's cuff went with the forearm alone and its sleeve half with the hand: they came through
    one another in a ragged line as soon as a wrist was bent.
    """
    coat, cuff = there(outfit), there(outfit + "Cuffs")
    if coat is None or cuff is None:
        return
    sleeve, skin = tree_of(outfit), tree_of("Body")
    beside = {vertex.index: [] for vertex in cuff.data.vertices}
    for edge in cuff.data.edges:
        a, b = edge.vertices
        beside[a].append(b)
        beside[b].append(a)
    for side, sign in (("l", 1.0), ("r", -1.0)):
        arm, pulls, free = Forearm(rig, side), {}, set()
        for vertex in cuff.data.vertices:
            if vertex.co.x * sign < 0.0:
                continue
            at, off = arm.past(vertex.co), arm.off(vertex.co)
            out, far = off.normalized(), off.length
            # Out of the sleeve it goes on as it left it.
            reached = (arm.reach(sleeve, out, at - 0.002 * step) for step in range(30))
            told = next((r for r in reached if r is not None), None)
            if told is None:
                continue
            pull = max(0.0, far - told + CUFF_WITHIN)
            if arm.reach(sleeve, out, at) is None:
                free.add(vertex.index)
                bare = far - (arm.reach(skin, out, at) or 0.0) - CUFF_OFF_SKIN
                pull = min(pull, max(0.0, bare))
            pulls[vertex.index] = pull
        # Each drawn in by itself, its free edge was scalloped.
        for _ in range(8):
            evened = {}
            for index in free:
                near = [pulls[other] for other in beside[index] if other in pulls]
                evened[index] = 0.5 * pulls[index] + 0.5 * sum(near) / max(len(near), 1)
            pulls.update(evened)
        for index, pull in pulls.items():
            vertex = cuff.data.vertices[index]
            vertex.co -= arm.off(vertex.co).normalized() * pull
        for obj in (coat, cuff):
            for vertex in obj.data.vertices:
                at = arm.past(vertex.co)
                if vertex.co.x * sign > 0.5 and vertex.co.z > 1.2 and at > GOES_WITH_HAND[0]:
                    hand = HAND_SHARE * smoothstep(*GOES_WITH_HAND, at)
                    shared(obj, vertex, ("lowerarm_" + side, "hand_" + side), (1.0 - hand, hand))


def sheet(mesh, layer, rows, uv, slot=0, closed=False):
    """Quads between rows of vertices, `uv` told by row and column; a closed row's last meets its first."""
    faces = []
    count = len(rows[0])
    for low in range(len(rows) - 1):
        for step in range(count if closed else count - 1):
            after = (step + 1) % count
            corners = (
                (rows[low][step], (low, step)),
                (rows[low][after], (low, step + 1)),
                (rows[low + 1][after], (low + 1, step + 1)),
                (rows[low + 1][step], (low + 1, step)),
            )
            verts = [vert for vert, _ in corners]
            if len(set(verts)) < 3:
                continue
            seen, kept = set(), []
            for vert, at in corners:
                if vert not in seen:
                    seen.add(vert)
                    kept.append((vert, at))
            face = mesh.faces.new([vert for vert, _ in kept])
            face.material_index = slot
            for loop, (_, at) in zip(face.loops, kept):
                loop[layer].uv = uv(*at)
            faces.append(face)
    return faces


def smoothed(field, across, along, closed):
    """A table of metres with its bumps taken out: so many passes of its neighbours' mean each way."""
    field = field.copy()
    for _ in range(across):
        if closed:
            field = (np.roll(field, 1, 1) + 2 * field + np.roll(field, -1, 1)) / 4
        else:
            field[:, 1:-1] = (field[:, :-2] + 2 * field[:, 1:-1] + field[:, 2:]) / 4
    for _ in range(along):
        field[1:-1] = (field[:-2] + 2 * field[1:-1] + field[2:]) / 4
    return field


def first(tree, origin, toward, far=0.8):
    hit = tree.ray_cast(origin, toward, far)
    return hit[0]


class Evened(Skin):
    """The mean about a place over the breast and the throat: a jacket's own lapels, whose edges go
    each its own way, are not to be felt through a coat's."""

    ABOUT = tuple(
        (far * math.cos(turn), far * math.sin(turn))
        for far, count in ((0.018, 6), (0.036, 10))
        for turn in (2.0 * math.pi * step / count for step in range(count))
    )

    def at(self, point):
        own = dict(super().at(point))
        breast = smoothstep(0.185, 0.140, abs(point.x)) * smoothstep(1.16, 1.24, point.z)
        if breast == 0.0:
            return list(own.items())
        mean = {}
        for x, z in [(0.0, 0.0), *self.ABOUT]:
            for group, weight in super().at(point + Vector((x, 0.0, z))):
                mean[group] = mean.get(group, 0.0) + weight / (len(self.ABOUT) + 1)
        told = {
            group: own.get(group, 0.0) * (1.0 - breast) + mean.get(group, 0.0) * breast
            for group in {*own, *mean}
        }
        # Four bones to a vertex, as the game reads it.
        kept = sorted(told.items(), key=lambda one: -one[1])[:4]
        whole = sum(weight for _, weight in kept)
        return [(group, weight / whole) for group, weight in kept]


def folds_at(z):
    """How far to its left the left front is folded back, so high; mirrored, the right one."""
    return FOLDS[0] + (FOOT[0] - FOLDS[0]) * (FOLDS[1] - z) / (FOLDS[1] - FOOT[1])


def along(line, share):
    """A place on a line of places, so much of its length on."""
    far = [0.0]
    for (x, z), (nx, nz) in zip(line, line[1:]):
        far.append(far[-1] + math.hypot(nx - x, nz - z))
    at = far[-1] * min(max(share, 0.0), 1.0)
    index = max(i for i, d in enumerate(far[:-1]) if d <= at)
    on = (at - far[index]) / (far[index + 1] - far[index])
    (x, z), (nx, nz) = line[index], line[index + 1]
    return x + (nx - x) * on, z + (nz - z) * on


class Coat:
    """The coat's own surface, which its flap, its pockets and its buttons are laid on."""

    MIDDLE = Vector((0.0, -0.022, 0.0))

    def __init__(self):
        self.under = tree_of("Jacket", "JacketWaistcoat", "JacketFront", "Suit")
        self.mesh = bmesh.new()
        self.layer = self.mesh.loops.layers.uv.verify()
        self.body()
        self.panels()
        self.sleeves()
        self.cleared()
        self.mesh.faces.ensure_lookup_table()
        bmesh.ops.recalc_face_normals(self.mesh, faces=self.mesh.faces)
        out = sum(
            face.normal.dot(face.calc_center_median() - Vector((0.0, -0.02, 1.1)))
            for face in self.mesh.faces
            if face.calc_center_median().z < 1.2
        )
        if out < 0.0:
            bmesh.ops.reverse_faces(self.mesh, faces=self.mesh.faces)
        self.mesh.normal_update()
        self.tree = BVHTree.FromBMesh(self.mesh)

    def phi(self, step):
        return 2.0 * math.pi * step / AROUND

    def body(self):
        """From the hem to the armpits."""
        self.heights = [
            HEM,
            0.47,
            0.54,
            0.61,
            0.68,
            0.75,
            0.82,
            0.89,
            0.96,
            1.03,
            1.10,
            1.17,
            ARMPIT,
        ]
        far = np.zeros((len(self.heights), AROUND))
        for row, z in enumerate(self.heights):
            for step in range(AROUND):
                # Its skirts hang from the hips: nothing under them shapes it.
                foot = self.MIDDLE + UP * max(z, 0.90)
                out = way(self.phi(step))
                hit = first(self.under, foot + out * 0.6, -out)
                far[row, step] = (hit - foot).length if hit is not None else 0.13
        far = smoothed(far, 4, 3, True)
        # Both sides alike, and the waist drawn in a little.
        far = (far + far[:, (-np.arange(AROUND)) % AROUND]) / 2
        self.rows = []
        for row, z in enumerate(self.heights):
            flare = max(0.90 - z, 0.0) / (0.90 - HEM)
            ring = []
            for step in range(AROUND):
                phi = self.phi(step)
                fold = 0.006 * flare * math.sin(phi * 9.0 + 0.8) * abs(math.sin(phi * 0.5)) ** 0.5
                reach = far[row, step] * (1.0 + 0.17 * flare) + OFF + fold
                ring.append(self.mesh.verts.new(self.MIDDLE + UP * z + way(phi) * reach))
            self.rows.append(ring)
        girth = 0.165
        sheet(
            self.mesh,
            self.layer,
            self.rows,
            lambda row, step: (self.phi(step) * girth, self.heights[row]),
            closed=True,
        )
        # The hem, turned up inside, since the game draws no back of a face.
        inner = [self.rows[0]]
        for rise, less in ((0.002, 0.006), (0.07, 0.008)):
            inner.append(
                [
                    self.mesh.verts.new(vert.co - way(self.phi(step)) * less + UP * rise)
                    for step, vert in enumerate(self.rows[0])
                ]
            )
        sheet(
            self.mesh,
            self.layer,
            inner,
            lambda row, step: (self.phi(step) * girth, HEM - 0.03 * row),
            closed=True,
        )

    def seam(self, share):
        """On the shoulder's own top, 0 at the arm and 1 at the neck."""
        x = 0.176 + (0.078 - 0.176) * share
        hit = first(self.under, Vector((x, -0.014, 1.9)), -UP, 1.0)
        z = 1.452 + 0.034 * share if hit is None else hit.z + OFF * 0.8
        return Vector((x, -0.014 + 0.004 * share, z))

    def panels(self):
        """Its two fronts and its back, from the armpits over the shoulders to the neck."""
        arm = SIDE - ARM
        self.front, self.back = {}, {}
        for side in (-1, 1):
            for step in range(arm + 1):
                if step >= NECK:
                    top = self.seam((arm - step) / (arm - NECK))
                    top.x *= side
                    self.front[side * step] = self.back[side * step] = self.mesh.verts.new(top)
        throat = {}
        for step in range(-NECK + 1, NECK):
            turn = step / NECK
            wide = 0.078 * math.sin(turn * math.pi / 2)
            deep = math.cos(turn * math.pi / 2)
            throat[step] = (
                Vector((wide, -0.010 - 0.074 * deep, 1.486 - 0.040 * deep)),
                Vector((wide, -0.010 + 0.054 * deep, 1.486 + 0.004 * deep)),
            )
        for front in (True, False):
            tops = self.front if front else self.back
            for step, (ahead, behind) in throat.items():
                tops[step] = self.mesh.verts.new(ahead if front else behind)
            steps = list(range(-arm, arm + 1))
            foot = [self.column(step, front) for step in steps]
            sign = -1.0 if front else 1.0
            deep = np.zeros((RISES + 1, len(steps)))
            wide, high = np.zeros_like(deep), np.zeros_like(deep)
            for at, step in enumerate(steps):
                low, top = foot[at].co, tops[step].co
                for rise in range(RISES + 1):
                    share = rise / RISES
                    # An armhole runs up before it runs in.
                    edge = abs(step) / arm
                    lean = share ** (1.0 + 1.2 * edge)
                    x = low.x + (top.x - low.x) * lean
                    z = low.z + (top.z - low.z) * share
                    wide[rise, at], high[rise, at] = x, z
                    hit = first(self.under, Vector((x, sign * 0.6, z)), Vector((0.0, -sign, 0.0)))
                    deep[rise, at] = (hit.y if hit is not None else top.y) + sign * OFF
                deep[0, at], deep[RISES, at] = low.y, top.y
            deep = smoothed(deep, 3, 2, False)
            rows = [foot]
            for rise in range(1, RISES):
                rows.append(
                    [
                        self.mesh.verts.new((wide[rise, at], deep[rise, at], high[rise, at]))
                        for at in range(len(steps))
                    ]
                )
            rows.append([tops[step] for step in steps])
            sheet(
                self.mesh,
                self.layer,
                rows,
                lambda row, at, high=high, steps=steps, front=front: (
                    self.phi(steps[at] if front else AROUND / 2 - steps[at]) * 0.165,
                    high[row, at],
                ),
            )
            if front:
                self.front_rows = rows
            else:
                self.back_rows = rows
        self.neckline = [self.front[step].co.copy() for step in range(-NECK, NECK + 1)]
        self.nape = [self.back[step].co.copy() for step in range(-NECK, NECK + 1)]

    def column(self, step, front):
        """The body's top row's vertex under a panel's column."""
        return self.rows[-1][(step if front else AROUND // 2 - step) % AROUND]

    def sleeves(self):
        self.ends = {}
        arm = SIDE - ARM
        for side in (-1, 1):
            edge = 2 * arm if side > 0 else 0
            loop = [self.front[side * arm]]
            loop += [self.front_rows[rise][edge] for rise in range(RISES - 1, 0, -1)]
            loop += [self.rows[-1][(side * step) % AROUND] for step in range(arm, SIDE + ARM + 1)]
            loop += [self.back_rows[rise][edge] for rise in range(1, RISES)]
            count = len(loop)
            # Rows a thumb apart where it bends: a hand apart, an elbow is a corner.
            along = [0.212, 0.25, 0.29, *np.arange(0.32, 0.55, 0.0125), 0.575, 0.60, CUFF, WRIST]
            foot = Vector((0.0, -0.022, 1.402))
            far = np.zeros((len(along), count))
            for row, x in enumerate(along):
                for at in range(count):
                    turn = 2.0 * math.pi * at / count
                    out = Vector((0.0, -math.sin(turn), math.cos(turn)))
                    middle = Vector((side * x, foot.y, foot.z))
                    hit = first(self.under, middle + out * 0.16, -out, 0.16)
                    far[row, at] = (hit - middle).length if hit is not None else 0.05
            # Narrower and narrower from the elbow: as wide at the wrist it is a pipe one looks into.
            low = np.interp(along, [0.42, 0.60], [0.045, 0.030])[:, None]
            high = np.interp(along, [0.21, 0.36, 0.60], [0.090, 0.076, 0.036])[:, None]
            far = np.clip(smoothed(far, 3, 2, True), low, high)
            rings = [loop]
            for row, x in enumerate(along):
                cuff = 0.0045 if x > 0.602 else 0.0
                bends = max(1.0 - abs(x - ELBOW) / 0.125, 0.0)
                ring = []
                for at in range(count):
                    turn = 2.0 * math.pi * at / count
                    # Cut wide, roomy behind the elbow, and creased aslant before it, where it bends.
                    ahead = 0.5 + 0.5 * math.sin(turn)
                    crease = math.sin(x * 118.0 + 1.6 * math.cos(turn) + 0.9 * math.sin(2.0 * turn))
                    ease = 0.010 + bends * (
                        0.0085 * (1.0 - ahead) ** 2 + (0.0012 + 0.0042 * ahead) * crease
                    )
                    out = Vector((0.0, -math.sin(turn), math.cos(turn)))
                    middle = Vector((side * x, foot.y, foot.z))
                    ring.append(self.mesh.verts.new(middle + out * (far[row, at] + ease + cuff)))
                rings.append(ring)
            heads = ([], [])
            for one, two in zip(loop, rings[1]):
                out = Vector((0.0, one.co.y - foot.y, one.co.z - foot.z)).normalized()
                top = smoothstep(0.05, 0.75, out.z)
                for head, share, rise in zip(heads, (0.16 - 0.14 * top, 0.34), (0.0044, 0.0058)):
                    at = one.co.lerp(two.co, share) + out * (rise * top)
                    head.append(self.mesh.verts.new(at))
            rings[1:1] = heads
            xs = [0.176, 0.178, 0.187, *along, WRIST - 0.003, WRIST - 0.07]
            last = rings[-1]
            for less, back in ((0.007, 0.002), (0.010, 0.07)):
                rings.append(
                    [
                        self.mesh.verts.new(
                            vert.co
                            - (vert.co - Vector((vert.co.x, foot.y, foot.z))).normalized() * less
                            - Vector((side * back, 0.0, 0.0))
                        )
                        for vert in last
                    ]
                )
            self.ends[side] = rings[-1]
            sheet(
                self.mesh,
                self.layer,
                rings,
                lambda row, at, xs=xs: (at / 24 * 0.36, xs[min(row, len(xs) - 1)]),
                closed=True,
            )

    def cuffs(self, slot):
        """A shirt's, a finger's breadth past the sleeve, and the sleeve closed round it within."""
        skin = there("Body").data.vertices
        around = 28
        deep = WRIST - LINEN
        for side in (-1, 1):
            near = [v.co for v in skin if abs(v.co.x * side - WRIST + 0.02) < 0.02 and v.co.z > 1.2]
            middle = sum(near, Vector()) / len(near)

            def ring(x, wide, side=side, middle=middle):
                made = []
                for at in range(around):
                    turn = 2.0 * math.pi * at / around
                    out = Vector((0.0, -math.sin(turn) * 1.12, math.cos(turn) * 0.94))
                    made.append(self.mesh.verts.new(Vector((side * x, *middle.yz)) + out * wide))
                return made

            past = WRIST + 0.010
            linen = (
                (deep, 0.0318),
                (past - 0.002, 0.0322),
                (past, 0.0312),
                (past - 0.018, 0.0295),
                (past - 0.020, 0.0150),
            )
            faces = sheet(
                self.mesh,
                self.layer,
                [ring(x, wide) for x, wide in linen],
                lambda row, at, linen=linen: (at / around * 0.22, linen[row][0]),
                slot,
                closed=True,
            )
            stop = [
                self.mesh.verts.new(
                    Vector((side * deep, *middle.yz))
                    + (Vector((0.0, *(vert.co - middle).yz))).normalized() * 0.030
                )
                for vert in self.ends[side]
            ]
            within = sheet(
                self.mesh,
                self.layer,
                [self.ends[side], stop],
                lambda row, at: (at * 0.015, row * 0.04),
                closed=True,
            )
            for face in faces[:around] + within:
                face.normal_update()
                out = face.calc_center_median() - Vector((side * deep, *middle.yz))
                if face in within:
                    out = Vector((side, 0.0, 0.0))
                if face.normal.dot(out) < 0.0:
                    face.normal_flip()
            for face in faces[around:]:
                face.normal_update()
                back = Vector((side * past, *middle.yz)) - face.calc_center_median()
                if face.normal.dot(Vector((side * 0.2, back.y, back.z))) < 0.0:
                    face.normal_flip()

    def cleared(self):
        """Its shoulders kept off the body in it, whose own skin comes through where an arm is up."""
        body = tree_of("Body")
        for vert in self.mesh.verts:
            top = smoothstep(1.375, 1.425, vert.co.z) * smoothstep(0.215, 0.180, abs(vert.co.x))
            if top > 0.0 and abs(vert.co.x) > 0.04 and vert.co.z < 1.52:
                at, normal, _, _ = body.find_nearest(vert.co)
                off = (vert.co - at).dot(normal)
                if off < CLEARS:
                    vert.co += normal * ((CLEARS - off) * top)

    def on(self, x, z, off=0.0):
        """On its front there, so far off it."""
        hit = self.tree.ray_cast(Vector((x, -0.6, z)), Vector((0.0, 1.0, 0.0)), 0.8)
        if hit[0] is None:
            return Vector((x, -0.12, z))
        return hit[0] + hit[1] * off

    def flap(self, lapels):
        """The left front laid over the right, its edge a hand to the right of the middle."""
        heights = [HEM + 0.001] + [0.45 + 0.05 * step for step in range(20)] + [1.425]
        if lapels:
            heights = [z for z in heights if z < 1.19] + [1.19, 1.215, 1.24, 1.27, 1.30, 1.335]
        rows = []
        for z in heights:
            wide = min(0.082, 0.082 if not lapels else -folds_at(z) - 0.004)
            if not lapels:
                wide -= 0.05 * smoothstep(1.30, 1.43, z)
            row = [self.on(-wide, z, 0.0)]
            for step in range(9):
                share = step / 8
                x = -wide + 0.004 + share * 0.13
                row.append(self.on(x, z, 0.0055 * (1.0 - share) ** 1.5 + 0.0003))
            rows.append([self.mesh.verts.new(at) for at in row])
        faces = sheet(
            self.mesh, self.layer, rows, lambda row, step: (0.4 + step * 0.016, heights[row])
        )
        faced(self.mesh, faces, Vector((0.0, 0.0, 1.0)))

    def pockets(self):
        for side in (-1, 1):
            rows = []
            for low in range(5):
                row = []
                for step in range(9):
                    share = step / 8
                    x = side * (0.092 + 0.085 * share)
                    z = 0.945 - 0.016 * low + 0.012 * share - (0.004 if step in (0, 8) else 0.0)
                    rim = low in (0, 4) or step in (0, 8)
                    row.append(self.mesh.verts.new(self.on(x, z, 0.0 if rim else 0.0055)))
                rows.append(row)
            faces = sheet(
                self.mesh, self.layer, rows, lambda row, step: (0.7 + step * 0.011, row * 0.016)
            )
            faced(self.mesh, faces, Vector((0.0, 0.0, 1.0)))

    def opened(self):
        """Its fronts cut away between where they fold back, a finger's breadth wider than that."""

        def within(face):
            at = face.calc_center_median()
            return at.y < -0.03 and at.z > 1.30 and abs(at.x) < folds_at(at.z) + 0.014

        cut = [face for face in self.mesh.faces if within(face)]
        bmesh.ops.delete(self.mesh, geom=cut, context="FACES")

    def lapels(self):
        """Each front folded back on the breast: the left one down over the edge of the right."""
        for side in (1, -1):
            if side > 0:
                fold = (FOOT, FOLDS)
                edge = LAPEL
            else:
                # It goes in under the left front, along that one's fold.
                low = next(
                    z for z in (1.24 + 0.001 * step for step in range(60)) if self.crosses(z)
                )
                cross = FOLDS[1] - (FOLDS[1] - FOOT[1]) * FOLDS[0] / (FOLDS[0] - FOOT[0])
                foot = (-folds_at(low), low)
                fold = (foot, (0.010, cross), FOLDS)
                edge = (foot, *[place for place in LAPEL if place[1] > low + 0.008])
            self.lapel(side, fold, edge)

    def crosses(self, z):
        """Whether a lapel's own edge is out past the other front's fold, so high."""
        spans = zip(LAPEL, LAPEL[1:])
        out = next(x + (nx - x) * (z - low) / (up - low) for (x, low), (nx, up) in spans if z <= up)
        return out >= -folds_at(z)

    def lapel(self, side, fold, edge):
        # Across it from inside the fold and round that to its edge, and in under it: of its width,
        # metres more, and metres it stands off the breast.
        across = [(0.0, 0.016, 0.0005), (0.0, -0.002, 0.0010), (0.0, -0.0050, 0.0050)]
        across += [(0.0, -0.0030, 0.0088), (0.0, 0.0030, 0.0108), (0.10, 0.0, 0.0108)]
        across += [(share / 8, 0.0, 0.0098) for share in range(2, 8)]
        across += [(1.0, -0.0030, 0.0104), (1.0, 0.0, 0.0092), (1.0, -0.0004, 0.0062)]
        across += [(1.0, -0.010, 0.0046), (0.80, 0.0, 0.0030)]
        lies, spans = [], []
        steps = 22
        for step in range(steps + 1):
            (x, z), (ox, oz) = along(fold, step / steps), along(edge, step / steps)
            wide = max(math.hypot(ox - x, oz - z), 1e-5)
            way_x, way_z = (ox - x) / wide, (oz - z) / wide
            if step == 0:
                way_x, way_z = 1.0, 0.0
            row = []
            for share, more, off in across:
                # Drawn thinner where it comes to nothing at its foot.
                near = min(1.0, wide / 0.04)
                far = share * wide + more * near
                at = self.on(side * (x + way_x * far), z + way_z * far)
                row.append((at, off * (0.45 + 0.55 * near)))
            lies.append(row)
            spans.append(wide)
        # The breast it lies on, without the corners of what that is made of.
        deep = np.array([[at.y for at, _ in row] for row in lies])
        for _ in range(4):
            deep[1:-1] = (deep[:-2] + 2 * deep[1:-1] + deep[2:]) / 4
            deep[-1] = 0.5 * deep[-1] + 0.5 * (2 * deep[-2] - deep[-3])
        out = Vector((side * 0.16, -0.95, 0.26)).normalized()
        rows = [
            [
                self.mesh.verts.new(Vector((at.x, y, at.z)) + out * off)
                for (at, off), y in zip(row, line)
            ]
            for row, line in zip(lies, deep)
        ]
        # Its map: up it, and in from its edge, by which it is stitched (coat.wgsl).
        faces = sheet(
            self.mesh,
            self.layer,
            rows,
            lambda row, at: (
                0.9 + 0.013 * row,
                0.105 + min(0.085, (1.0 - across[at][0]) * spans[row] - across[at][1]),
            ),
        )
        # Its top, closed where the collar is sewn on.
        faces.append(self.mesh.faces.new(rows[-1]))
        faced(self.mesh, faces, Vector((0.0, 0.0, 1.30)))

    def buttons(self, slot, lapels):
        rows = ((0.072, 1.30), (0.064, 1.195), (0.062, 1.09), (0.062, 0.985))
        if lapels:
            rows = ((0.066, 1.165), (0.063, 1.08), (0.062, 0.995), (0.062, 0.91))
        for wide, z in rows:
            for side in (-1, 1):
                at = self.on(side * wide, z, 0.005)
                out = (at - self.on(side * wide, z, 0.0)).normalized()
                across = out.cross(UP).normalized()
                upward = across.cross(out)
                rings = []
                for radius, rise in ((0.0125, -0.003), (0.0125, 0.0015), (0.0095, 0.0045)):
                    rings.append(
                        [
                            self.mesh.verts.new(
                                at
                                + out * rise
                                + (across * math.cos(turn) + upward * math.sin(turn)) * radius
                            )
                            for turn in (2.0 * math.pi * step / 10 for step in range(10))
                        ]
                    )
                faces = rings_joined(self.mesh, rings, slot)
                faces += fan(self.mesh, rings[-1], self.mesh.verts.new(at + out * 0.0055), slot)
                faced(self.mesh, faces, at - out * 0.05)

    def collar(self):
        """Turned up against the cold, open at the throat."""
        front = self.neckline
        line = [*front[NECK + 2 :], *reversed(self.nape[1:-1]), *front[: NECK - 1]]
        # Evenly along the line, so its corners lie where its ends do.
        far = [0.0]
        for one, two in zip(line, line[1:]):
            far.append(far[-1] + (two - one).length)
        count = 84
        foot = []
        for step in range(count + 1):
            at = far[-1] * step / count
            index = max(i for i, d in enumerate(far[:-1]) if d <= at)
            share = (at - far[index]) / max(far[index + 1] - far[index], 1e-6)
            foot.append(line[index].lerp(line[index + 1], share))
        for _ in range(18):
            foot = [
                foot[0],
                *[(a + b * 2.0 + c) / 4.0 for a, b, c in zip(foot, foot[1:], foot[2:])],
                foot[-1],
            ]
        rows = []
        middle = Vector((0.0, -0.016, 1.47))
        for out, up in (
            (0.006, -0.012),
            (0.010, 0.012),
            (0.015, 0.036),
            (0.022, 0.058),
            (0.025, 0.066),
            (0.019, 0.066),
            (0.013, 0.050),
            (0.006, 0.020),
            (0.001, -0.010),
        ):
            row = []
            for step, at in enumerate(foot):
                away = at - middle
                away.z = 0.0
                away.normalize()
                # Its points stand away from the throat, and are rounded off.
                end = abs(step / count * 2.0 - 1.0)
                point = smoothstep(0.72, 1.0, end)
                corner = max(0.0, 1.0 - (1.0 - end) * far[-1] / 2.0 / 0.030)
                round_ = 1.0 - 0.45 * (1.0 - math.sqrt(max(0.0, 1.0 - corner * corner)))
                rise = up * (1.0 - 0.10 * point) * round_ if up > 0.0 else up
                row.append(
                    self.mesh.verts.new(
                        at + away * (out + 0.022 * point * max(up, 0.0) / 0.066) + UP * rise
                    )
                )
            rows.append(row)
        wide = far[-1] / count
        faces = sheet(self.mesh, self.layer, rows, lambda row, step: (step * wide, 0.012 * row))
        ends = []
        for step in (0, count):
            ring = [row[step] for row in rows]
            ends.append(self.mesh.faces.new(ring))
        bmesh.ops.recalc_face_normals(self.mesh, faces=faces + ends)
        probe = faces[count * 2 + count // 2]
        probe.normal_update()
        if probe.normal.dot(probe.calc_center_median() - middle) < 0.0:
            bmesh.ops.reverse_faces(self.mesh, faces=faces + ends)


def trousers(mesh, layer, slot):
    """The jacket's own, with their weave's place on their picture."""
    old = there("Jacket").data
    of = next(i for i, one in enumerate(old.materials) if one.name == "Jacket.Trousers")
    uvs = old.uv_layers.active.data
    made = {}
    for face in old.polygons:
        if face.material_index != of:
            continue
        for index in face.vertices:
            if index not in made:
                made[index] = mesh.verts.new(old.vertices[index].co)
        one = mesh.faces.new([made[index] for index in face.vertices])
        one.material_index = slot
        for loop, index in zip(one.loops, face.loop_indices):
            loop[layer].uv = uvs[index].uv


def hang(obj):
    """Its skirts go with the leg under them, a little of each at the middle."""
    groups = {}
    for name in ("pelvis", "thigh_l", "thigh_r"):
        groups[name] = obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)
    cloth = {
        index for face in obj.data.polygons if face.material_index != 1 for index in face.vertices
    }
    for vertex in obj.data.vertices:
        z = vertex.co.z
        if vertex.index not in cloth or z > 1.0:
            continue
        ours = smoothstep(1.0, 0.86, z) if z < 0.86 else 1.0 - smoothstep(0.86, 1.0, z)
        ours = min(max(ours, 0.0), 1.0) if z >= 0.86 else 1.0
        low = smoothstep(0.0, 1.0, (0.90 - z) / 0.32)
        left = smoothstep(-0.07, 0.07, vertex.co.x)
        wanted = {
            "pelvis": 1.0 - low * 0.92,
            "thigh_l": low * 0.92 * left,
            "thigh_r": low * 0.92 * (1.0 - left),
        }
        had = {group.group: group.weight for group in vertex.groups}
        for index, weight in had.items():
            obj.vertex_groups[index].add([vertex.index], weight * (1.0 - ours), "REPLACE")
        for name, weight in wanted.items():
            group = groups[name]
            before = had.get(group.index, 0.0) * (1.0 - ours)
            group.add([vertex.index], before + weight * ours, "REPLACE")


def greatcoat(rig, lapels=True):
    coat = Coat()
    if lapels:
        coat.opened()
        coat.lapels()
    coat.flap(lapels)
    coat.pockets()
    coat.collar()
    coat.buttons(2, lapels)
    coat.cuffs(3)
    trousers(coat.mesh, coat.layer, 1)
    crisp(coat.mesh, 58.0)
    names = ("Greatcoat.Coat", "Jacket.Trousers", "Gilt", "Jacket.Shirt")
    materials = [material(name) for name in names]
    obj = put("Greatcoat", coat.mesh, materials, rig, skin=Evened(("Jacket",)))
    hang(obj)
    elbows("Greatcoat")
    ends(obj)
    laced(obj)
    for vertex in obj.data.vertices:
        if abs(vertex.co.x) < 0.13:
            turns_with_neck(obj, vertex, smoothstep(1.445, 1.480, vertex.co.z))
    return obj


def peaked_cap(rig, head):
    """An officer's: a flat crown wider than its band, higher ahead, over a short steep patent peak."""
    around = 56
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    phis = [2.0 * math.pi * step / around for step in range(around)]
    core = head.middle + UP * (BAND_Z + 0.03)
    band = [
        [mesh.verts.new(head.at(phi, BAND_GAP + out, rise)) for phi in phis]
        for out, rise in ((0.0, 0.0), (0.0022, 0.0015), (0.0024, 0.0370), (0.0010, 0.0385))
    ]
    faced(mesh, rings_joined(mesh, band, 1), core)
    rings = []
    profile = (
        (0.0375, 0.0000, 0.00),
        (0.0405, 0.0060, 0.00),
        (0.0520, 0.0170, 0.00),
        (0.0660, 0.0250, 0.00),
        (0.0750, 0.0268, 0.00),
        (0.0805, 0.0235, 0.04),
        (0.0835, 0.0170, 0.12),
        (0.0850, 0.0100, 0.35),
        (0.0855, 0.0050, 0.65),
        (0.0855, 0.0000, 0.90),
    )
    for rise, out, share in profile:
        ring = []
        for phi in phis:
            ahead = math.cos(phi)
            # Held up by its stiffener ahead, fallen a little behind.
            lift = 0.014 * smoothstep(-0.2, 1.0, ahead) - 0.004 * smoothstep(0.2, 1.0, -ahead)
            up = rise + lift * smoothstep(0.038, 0.075, rise) * (1.0 - share)
            point = head.at(phi, BAND_GAP + out, up)
            middle = head.middle + UP * (BAND_Z + up)
            ring.append(mesh.verts.new(point.lerp(middle, share)))
        rings.append(ring)
    top = mesh.verts.new(head.middle + UP * (BAND_Z + 0.0855))
    faced(mesh, rings_joined(mesh, rings) + fan(mesh, rings[-1], top), core)
    inside_band(mesh, head, around)

    across, along = 24, 5
    wide = math.radians(66.0)
    sheets = []
    for under in (False, True):
        rows = []
        for row in range(along + 1):
            out = row / along
            line = []
            for step in range(across + 1):
                side = step / across * 2.0 - 1.0
                far = 0.043 * max(1.0 - abs(side) ** 2.4, 0.0) * out
                drop = 0.026 * out**1.15 * (1.0 - 0.35 * side * side)
                thick = 0.0030 * math.sqrt(max(1.0 - (out * 0.96) ** 6, 0.0))
                line.append(
                    mesh.verts.new(
                        head.at(
                            side * wide,
                            BAND_GAP + 0.002 + far,
                            0.005 - drop - (thick if under else 0.0),
                        )
                    )
                )
            rows.append(line)
        sheets.append(rows)
    upper, lower = sheets
    peak = rings_joined(mesh, upper, 2, closed=False)
    peak += rings_joined(mesh, [upper[-1]] + list(reversed(lower)), 2, closed=False)
    bmesh.ops.recalc_face_normals(mesh, faces=peak)
    probe = peak[across * 2 + across // 2]
    probe.normal_update()
    if probe.normal.z < 0.0:
        bmesh.ops.reverse_faces(mesh, faces=peak)
    # The strap over the peak, its two buttons, and the line's star.
    strap = [
        [
            mesh.verts.new(head.at(phi, BAND_GAP + out, 0.0085 + rise))
            for phi in (math.radians(-72.0 + 144.0 * step / 30) for step in range(31))
        ]
        for out, rise in ((0.002, 0.0), (0.0052, 0.0012), (0.0052, 0.0068), (0.002, 0.008))
    ]
    faced(mesh, rings_joined(mesh, strap, 3, closed=False), core)
    for phi in (math.radians(-73.0), math.radians(73.0)):
        knob(mesh, head.at(phi, BAND_GAP + 0.003, 0.0125), head.way(phi), 0.0062, 0.004, 3, core)
    star(mesh, head, core, 3)
    crisp(mesh, 50.0)
    lay_uv(mesh, layer, head.middle)
    names = ("Peaked", "PeakedBand", "Patent", "Gilt")
    return put("Peaked", mesh, [material(name) for name in names], rig, "head")


def knob(mesh, at, out, radius, rise, slot, core):
    across = out.cross(UP).normalized()
    upward = across.cross(out)
    rings = [
        [
            mesh.verts.new(at + out * off + (across * math.cos(t) + upward * math.sin(t)) * wide)
            for t in (2.0 * math.pi * step / 10 for step in range(10))
        ]
        for wide, off in ((radius, -0.001), (radius, rise * 0.4), (radius * 0.7, rise * 0.85))
    ]
    faces = rings_joined(mesh, rings, slot)
    faces += fan(mesh, rings[-1], mesh.verts.new(at + out * rise), slot)
    faced(mesh, faces, core)


def star(mesh, head, core, slot):
    """The badge: a five-pointed star in a wreath, on the band and over it."""
    at = head.at(0.0, BAND_GAP + 0.0035, 0.034)
    out = Vector((0.0, -1.0, 0.12)).normalized()
    across = out.cross(UP).normalized()
    upward = across.cross(out)
    points = []
    for step in range(10):
        turn = math.pi / 2 + math.pi * step / 5
        wide = 0.0105 if step % 2 == 0 else 0.0045
        points.append(
            mesh.verts.new(at + (across * math.cos(turn) + upward * math.sin(turn)) * wide)
        )
    faces = fan(mesh, points, mesh.verts.new(at + out * 0.0035), slot)
    faced(mesh, faces, core)
    wreath = []
    for radius, off in ((0.0135, -0.001), (0.0150, 0.0022), (0.0170, 0.0022), (0.0185, -0.001)):
        wreath.append(
            [
                mesh.verts.new(
                    at + out * off + (across * math.cos(t) * 1.15 + upward * math.sin(t)) * radius
                )
                for t in (math.radians(-240.0 + 300.0 * step / 26) for step in range(27))
            ]
        )
    faced(mesh, rings_joined(mesh, wreath, slot, closed=False), core)


def knitted_cap(rig, head):
    """A seaman's: wool drawn down over the brow and the tops of the ears, its edge rolled."""
    around = 64
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    phis = [2.0 * math.pi * step / around for step in range(around)]
    core = head.middle + UP * (BAND_Z + 0.03)
    profile = (
        (-0.0060, 0.0010, 0.00),
        (-0.0085, 0.0060, 0.00),
        (-0.0070, 0.0110, 0.00),
        (0.0050, 0.0140, 0.00),
        (0.0220, 0.0135, 0.00),
        (0.0300, 0.0105, 0.00),
        (0.0310, 0.0070, 0.00),
        (0.0385, 0.0065, 0.01),
        (0.0510, 0.0060, 0.06),
        (0.0650, 0.0050, 0.16),
        (0.0780, 0.0040, 0.31),
        (0.0875, 0.0030, 0.50),
        (0.0930, 0.0020, 0.70),
        (0.0955, 0.0010, 0.89),
    )
    rings = []
    for number, (rise, out, share) in enumerate(profile):
        ring = []
        for step, phi in enumerate(phis):
            # Its ribs, deepest on the roll.
            rib = 0.0011 * (1.0 if step % 2 else -1.0) * (1.0 - share)
            behind = max(-math.cos(phi), 0.0)
            point = head.at(phi, BAND_GAP * 0.4 + out + rib, rise - 0.010 * behind * (1.0 - share))
            middle = head.middle + UP * (BAND_Z + rise)
            point = point.lerp(middle, share)
            if number > 6:
                point = head.clear(point, 0.010)
            ring.append(mesh.verts.new(point))
        rings.append(ring)
    top = mesh.verts.new(head.middle + UP * (BAND_Z + 0.0962))
    faced(mesh, rings_joined(mesh, rings) + fan(mesh, rings[-1], top), core)
    inside_band(mesh, head, around, 0.03, (0.0010 + BAND_GAP * 0.4, -0.0060))
    crisp(mesh, 70.0)
    lay_uv(mesh, layer, head.middle)
    return put("Knitted", mesh, [material("Knitted")], rig, "head")


def turns_with_neck(obj, vertex, wholly=1.0):
    """What is round the throat turns by half as the neck does, its top the most: a collar and what is
    wound inside it alike, so neither comes through the other."""
    if wholly <= 0.0:
        return
    rise = 0.5 * smoothstep(1.46, 1.54, vertex.co.z)
    told = {group.group: group.weight * (1.0 - wholly) for group in vertex.groups}
    for name, weight in (("spine_03", 1.0 - rise), ("neck_01", rise)):
        into = obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)
        told[into.index] = told.get(into.index, 0.0) + weight * wholly
    for group, weight in told.items():
        obj.vertex_groups[group].add([vertex.index], weight, "REPLACE")


class Throat:
    """How a stiff collar stands round a neck, by degrees from straight ahead."""

    TOLD = range(0, 181, 5)
    HIGH = np.arange(1.430, 1.513, 0.004)

    def __init__(self, outfit):
        old, skin, coat = tree_of(outfit + "Collar"), tree_of("Body"), tree_of(outfit)

        def far(tree, at, z, inward):
            out = way(math.radians(at))
            from_ = neck_axis(z) + (out * 0.2 if inward else Vector())
            hit = tree.ray_cast(from_, -out if inward else out, 0.2)
            return None if hit[0] is None else (hit[0] - neck_axis(z)).to_2d().length

        found = {}
        for at in self.TOLD:
            was = far(old, at, (self.foot(at) + self.top(at)) / 2.0, True)
            # Its ends stand apart in front, their wings over them.
            if at >= 15 and was is not None:
                found[at] = was
        foot, top = [], []
        for at in self.TOLD:
            throat = [far(skin, at, self.foot(at) + up, False) or 0.0 for up in (0.0, 0.012, 0.024)]
            was = np.interp(at, list(found), list(found.values()))
            # Behind, its foot goes down among what his shoulders are sloped with.
            foot.append(was + max(max(throat) + 0.0042 - was, 0.0) * smoothstep(75.0, 45.0, at))
            room = (far(skin, at, self.top(at) - 0.004, False) or 1.0) + 0.0065
            top.append(min(max(room, foot[-1] - 0.010), foot[-1] + 0.001))
        for _ in range(6):
            for line in (foot, top):
                line[1:-1] = [(a + 2 * b + c) / 4 for a, b, c in zip(line, line[1:], line[2:])]
        self.lines = (foot, top)
        self.least = np.zeros((len(self.TOLD), len(self.HIGH)))
        for row, at in enumerate(self.TOLD):
            for column, z in enumerate(self.HIGH):
                room = (far(skin, at, z, False) or 0.0) + NECK_ROOM * smoothstep(30.0, 60.0, at)
                under = (far(coat, at, z, False) or 1.0) - COAT_ROOM
                self.least[row, column] = min(room, under) if at >= 30 else 0.0
        self.least[1:-1] = (self.least[:-2] + 2.0 * self.least[1:-1] + self.least[2:]) / 4.0

    @staticmethod
    def behind(at):
        return 0.5 - 0.5 * math.cos(math.radians(at))

    def foot(self, at):
        return 1.432 + 0.020 * self.behind(at) ** 1.2

    def top(self, at):
        return 1.478 + 0.030 * self.behind(at) ** 0.85

    def out(self, at, z):
        """Metres from the neck's line to its outside at a height."""
        foot, top = (np.interp(abs(at), self.TOLD, line) for line in self.lines)
        share = (z - self.foot(at)) / (self.top(at) - self.foot(at))
        least = [np.interp(abs(at), self.TOLD, column) for column in self.least.T]
        least = float(np.interp(z, self.HIGH, least)) if z >= self.HIGH[0] else 0.0
        return max(foot + (top - foot) * min(max(share, 0.0), 1.0), least)

    def point(self, at, z, off=0.0):
        return neck_axis(z) + way(math.radians(at)) * (self.out(at, z) + off)

    def over(self, x):
        """Its foot over a place across him: degrees round it, how high, how far ahead; none past it."""
        at = 0.0
        for _ in range(4):
            sine = abs(x) / self.out(at, 0.0)
            if sine > 0.93:
                return None
            at = math.degrees(math.asin(sine))
        z = self.foot(at)
        return at, z, self.point(at, z).y


def about(point):
    """Degrees from straight ahead round the neck, to his left, and metres out from its line."""
    off = point - neck_axis(point.z)
    return math.degrees(math.atan2(off.x, -off.y)), off.to_2d().length


class Breast:
    """How starched linen lies on his breast, by where across him and how high: taut from what he is
    buttoned in up to the collar's foot, off his skin and inside his coat."""

    STEP = 0.004

    def __init__(self, outfit, throat):
        self.throat = throat
        self.across = np.arange(-0.120, 0.1201, self.STEP)
        self.up = np.arange(BUTTONED_TO[outfit] - 0.024, 1.4601, self.STEP)
        skin, front, vest = (
            tree_of(name) for name in ("Body", outfit + "Front", outfit + "Waistcoat")
        )
        coat = cloth_of(outfit, outfit + ".Coat")
        shape = (len(self.up), len(self.across))
        bare, was, within, waist = (np.full(shape, np.nan) for _ in range(4))
        for i, z in enumerate(self.up):
            for j, x in enumerate(self.across):
                met = through(skin, x, z)
                if met and met[0] < -0.02:
                    bare[i, j] = met[0]
                met = through(front, x, z)
                if met:
                    was[i, j] = met[0]
                met = through(vest, x, z)
                if met and z < 1.25:
                    waist[i, j] = met[0] + 0.0034
                # Through its opening a line goes on to the back of it.
                met = through(coat, x, z)
                if met and met[0] < -0.04:
                    within[i, j] = max(y for y in met if y < met[0] + 0.022)
        # A lapel's edge lies on what is under it: as close beside it as beneath.
        beside = [np.roll(within, step, 1) for step in (-2, -1, 1, 2)]
        within = np.where(np.isnan(within), np.fmax.reduce(beside), within)
        self.was, self.within = np.where(np.isnan(was), waist, was), within
        # Off his skin, and no nearer his coat than a waistcoat's cloth, unless there is no room for both.
        room = within + 0.0056
        lies = np.minimum(np.fmax(bare - 0.0070, room), bare - 0.0030)
        lies = np.where(np.isnan(lies), room + 0.002, lies)
        lies = np.where(np.isnan(lies), waist, lies)
        least = np.nan_to_num(np.fmin(room, bare - 0.0030), nan=-1.0)
        held = np.full(shape, np.nan)
        for j, x in enumerate(self.across):
            foot = throat.over(x)
            if foot is not None:
                held[self.up >= foot[1] - 0.001, j] = foot[2] + 0.0032

        def between(told):
            near = [np.roll(told, step, axis) for step, axis in ((1, 0), (-1, 0), (1, 1), (-1, 1))]
            told_ = sum(near) / 4.0
            told_[[0, -1]], told_[:, [0, -1]] = told[[0, -1]], told[:, [0, -1]]
            return told_

        known = ~np.isnan(lies)
        told = np.where(known, lies, np.nanmean(lies))
        for _ in range(400):
            told = np.where(known, told, between(told))
        for _ in range(600):
            told = np.maximum(np.fmin(lies, between(told) - STARCH), least)
            told = np.where(np.isnan(held), told, held)
        told = np.fmin(np.maximum(smoothed(told, 2, 2, False), least), bare - 0.0030)
        self.lies = np.where(np.isnan(held), told, held)

    def read(self, table, x, z):
        i = min(max((z - self.up[0]) / self.STEP, 0.0), len(self.up) - 1.001)
        j = min(max((x - self.across[0]) / self.STEP, 0.0), len(self.across) - 1.001)
        row, column = int(i), int(j)
        a, b = i - row, j - column
        near = table[row : row + 2, column : column + 2]
        return float(
            (near[0, 0] * (1 - b) + near[0, 1] * b) * (1 - a)
            + (near[1, 0] * (1 - b) + near[1, 1] * b) * a
        )

    def at(self, x, z, off=0.0):
        """A place on it, metres ahead of it."""
        return Vector((x, self.read(self.lies, x, z) - off, z))


def through(tree, x, z):
    """What a line from before him passes through, metres ahead of him, the nearest first."""
    met, y = [], -0.4
    while len(met) < 8:
        hit = tree.ray_cast(Vector((x, y, z)), Vector((0.0, 1.0, 0.0)), 0.5)
        if hit[0] is None:
            break
        met.append(hit[0].y)
        y = hit[0].y + 0.0004
    return met


def cloth_of(name, stuff):
    """A tree of what of a part is of one stuff."""
    data = there(name).data
    slot = data.materials.find(stuff)
    faces = [tuple(one.vertices) for one in data.polygons if one.material_index == slot]
    return BVHTree.FromPolygons([vertex.co.copy() for vertex in data.vertices], faces)


class Opening:
    """How far apart a waistcoat's edges stand, by how high: what its V leaves of a shirt."""

    def __init__(self, name):
        found = {}
        for vertex in there(name).data.vertices:
            if 1.30 < vertex.co.z < 1.435:
                step = round(vertex.co.z / 0.012)
                found[step] = min(found.get(step, 1.0), abs(vertex.co.x))
        zs = sorted(found)
        # A line through it, closed over the tie's end, its top bowed out a little as its cloth is cut.
        slope, foot = np.polyfit([z * 0.012 for z in zs], [found[z] for z in zs], 1)
        self.foot = max(float(-foot / slope), 1.292)
        self.slope = float(slope * 1.435 + foot) / (1.435 - self.foot)

    def __call__(self, z):
        up = z - self.foot
        return self.slope * up + 0.0045 * math.sin(math.pi * min(max(up / 0.14, 0.0), 1.0))


def nods_at(z):
    """What a starched collar has of the neck's turns, by how high in it."""
    return STIFF[0] + (STIFF[1] - STIFF[0]) * smoothstep(1.446, 1.496, z)


def starched(rig, outfit):
    """A stiff wing collar closed at the throat, his tie wound round it and knotted there, a shirt
    front taut on his breast and his waistcoat close on that, going in under his coat.

    The port's stood 4 cm off him, before his coat's own edges, and its collar open in front: from
    near a funnel round his neck, ragged at its foot as he turned his head.
    """
    collar = there(outfit + "Collar")
    if collar is None or collar.data.get("starched"):
        return
    throat, open_ = Throat(outfit), Opening(outfit + "Waistcoat")
    breast = Breast(outfit, throat)
    coat = Skin([outfit])
    tied = there(outfit + "Tie")
    blade = hung(tied, breast)
    wound(tied, throat)
    fronted(there(outfit + "Front"), breast, open_)
    for far in ("", "_LOD1"):
        vest = there(outfit + "Waistcoat" + far)
        if vest is not None:
            buttoned(vest, breast, open_, blade, BUTTONED_TO[outfit], coarse=bool(far))
            borne(vest, coat, open_)
    winged(collar, throat)
    for piece in ("Collar", "Front", "Tie"):
        borne(there(outfit + piece), coat, open_)
    nodding(collar, 0.0)
    for far in ("", "_LOD1"):
        without_shirt(there(outfit + far), outfit + ".Shirt")
    collar.data["starched"] = True


def borne(obj, coat, open_):
    """In the middle by his breast and, at the throat, by what turns his collar; by what bears his coat
    where it goes in under that."""
    groups = {}
    for vertex in obj.data.vertices:
        x, z = abs(vertex.co.x), vertex.co.z
        aside = smoothstep(open_(z) - 0.012, open_(z) + 0.026, x) if z > open_.foot else 0.0
        aside = max(aside, smoothstep(1.300, 1.240, z) if z < 1.300 else 0.0)
        nods = STIFF[0] * smoothstep(*FASTENED, z)
        told = {"spine_03": (1.0 - nods) * (1.0 - aside), "neck_01": nods * (1.0 - aside)}
        for bone, weight in coat.at(vertex.co) if aside > 0.0 else ():
            told[bone] = told.get(bone, 0.0) + weight * aside
        for bone, weight in four(told):
            groups.setdefault(bone, []).append((vertex.index, weight))
    obj.vertex_groups.clear()
    for bone, those in groups.items():
        group = obj.vertex_groups.new(name=bone)
        for index, weight in those:
            group.add([index], weight, "REPLACE")


def nodding(obj, above):
    """What of it is over a height goes as a starched collar does."""
    for vertex in obj.data.vertices:
        if vertex.co.z > above:
            nods = nods_at(vertex.co.z)
            goes_with(obj, vertex, 1.0, (("spine_03", 1.0 - nods), ("neck_01", nods)))


def hung(obj, breast):
    """A tie's blade flat over the shirt it lies on, straight past its hollows.

    Told back: how far ahead of him its face is at a height, how wide it is there, and its end.
    """

    def level(z):
        return min(breast.read(breast.lies, x, z) for x in (-0.020, -0.010, 0.0, 0.010, 0.020))

    levels = np.arange(min(vertex.co.z for vertex in obj.data.vertices), 1.4401, 0.006)
    lies = np.array([level(z) for z in levels])
    for i in range(len(levels)):
        for j in range(i + 2, len(levels)):
            between = slice(i + 1, j)
            chord = np.interp(levels[between], (levels[i], levels[j]), (lies[i], lies[j]))
            lies[between] = np.minimum(lies[between], chord)
    known = [
        at for at, z in enumerate(breast.up) if not math.isnan(breast.read(breast.was, 0.0, z))
    ]
    stood = [breast.read(breast.was, 0.0, breast.up[at]) for at in known]
    for vertex in obj.data.vertices:
        z = min(vertex.co.z, 1.440)
        moved = np.interp(z, levels, lies) - np.interp(z, breast.up[known], stood)
        vertex.co.y += moved - 0.0036 * smoothstep(1.405, 1.428, vertex.co.z)
        # Under what is buttoned over it, narrower than what is seen.
        vertex.co.x *= 1.0 - 0.55 * smoothstep(1.312, 1.288, z)
        coat = breast.read(breast.within, vertex.co.x, vertex.co.z) if z < 1.36 else math.nan
        if not math.isnan(coat):
            vertex.co.y = max(vertex.co.y, coat + 0.0036)
    rows = {}
    for vertex in obj.data.vertices:
        if vertex.co.z < 1.40:
            y, wide = rows.get(round(vertex.co.z, 4), (0.0, 0.0))
            rows[round(vertex.co.z, 4)] = min(y, vertex.co.y), max(wide, abs(vertex.co.x))
    zs = sorted(rows)

    def face(z):
        low = max(zs[0] - z, 0.0)
        return tuple(
            np.interp(z, zs, [rows[at][k] for at in zs]) + 0.35 * low * (1 - k) for k in (0, 1)
        )

    return face


def without_shirt(obj, stuff):
    """A coat without the scrap of shirt its maker showed between its lapels: its cuffs are kept."""
    if obj is None:
        return
    slot = obj.data.materials.find(stuff)
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    hidden = [
        face
        for face in mesh.faces
        if face.material_index == slot and abs(face.calc_center_median().x) < 0.2
    ]
    bmesh.ops.delete(mesh, geom=hidden, context="FACES")
    mesh.to_mesh(obj.data)
    mesh.free()


def fronted(obj, breast, open_):
    """A shirt's front, from inside the collar's foot down behind where the waistcoat is buttoned."""
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    throat, low, across, up = breast.throat, open_.foot - 0.040, 28, 40
    rows = []
    for row in range(up + 1):
        v = row / up
        near = smoothstep(0.60, 1.0, v)
        line = []
        for column in range(across + 1):
            u = 2.0 * column / across - 1.0
            at = 60.0 * u
            foot = throat.foot(at) + 0.005
            z = low + v * (1.437 * (1.0 - near) + foot * near - low)
            half = max(open_(z), 0.0) + 0.020
            x = (
                u * half * (1.0 - near)
                + (throat.out(at, 0.0) - 0.0032) * math.sin(math.radians(at)) * near
            )
            line.append(mesh.verts.new(breast.at(x, z)))
        rows.append(line)
    laid_ahead(mesh, layer, rings_joined(mesh, rows, closed=False))
    fresh(obj, mesh)


def buttoned(obj, breast, open_, blade, low, coarse=False):
    """A waistcoat's two fronts, his left over his right, their edges turned in, over the tie's end."""
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    throat, up = breast.throat, round((1.44 - low) * (80 if coarse else 180))
    # Metres out from its edge, and in from its face.
    hem = ((0.0040, -0.0018), (0.0004, -0.0017), (0.0, -0.0008), (0.0006, 0.0), (0.0030, 0.0002))
    outs = (0.014, 0.034, 0.056) if coarse else (0.008, 0.015, 0.023, 0.032, 0.043, 0.056)
    for side in (1.0, -1.0):
        rows = []
        for row in range(up + 1):
            v = row / up
            line = []
            for out, off in (*hem, *((out, 0.0) for out in outs)):
                z = low + v * (1.4395 - low)
                edge = max(open_(z), -LAPS)
                x = edge + out * (1.0 - 0.6 * smoothstep(1.385, 1.425, z))
                # Its foot is cut to a point on either side of where they part.
                z += (0.022 * abs(x - 0.024) / 0.024) * smoothstep(0.12, 0.0, v) * (low < 1.0)
                foot = throat.over(x)
                top = foot[1] + 0.0035 if foot is not None else throat.foot(68.0) + 0.0035
                z += (top - 1.4395) * smoothstep(0.80, 1.0, v)
                lifted = 0.0034 + off + 0.0016 * smoothstep(1.422, 1.434, z)
                if side > 0.0:
                    lifted += 0.0022 * smoothstep(0.034, 0.018, x)
                at = breast.at(side * x, z, lifted)
                if z < 1.40:
                    face, wide = blade(z)
                    at.y = min(at.y, face - 0.0010 - off + 0.45 * max(abs(x) - wide, 0.0))
                coat = breast.read(breast.within, side * x, z)
                if not math.isnan(coat):
                    at.y = max(at.y, coat + 0.0010 - min(off, 0.0))
                line.append(mesh.verts.new(at))
            rows.append(line)
        laid_ahead(mesh, layer, rings_joined(mesh, rows, closed=False))
    core = Vector((0.0, 0.05, 1.2))
    for step in range(0 if coarse else 2 if low > 1.0 else 6):
        z = open_.foot - 0.032 - 0.046 * step
        at = breast.at(0.0, z, 0.0034 + 0.0020)
        at.y = min(at.y, blade(z)[0] - 0.0008)
        lean = (breast.at(0.0, z + 0.01) - breast.at(0.0, z - 0.01)).normalized()
        ahead = lean.cross(Vector((1.0, 0.0, 0.0))).normalized()
        knob(mesh, at, ahead if ahead.y < 0.0 else -ahead, 0.0062, 0.0024, 0, core)
    fresh(obj, mesh)


def laid_ahead(mesh, layer, faces):
    """Cloth seen from before him, laid out in metres as he stands."""
    for face in faces:
        face.normal_update()
    if sum(face.normal.y for face in faces) > 0.0:
        bmesh.ops.reverse_faces(mesh, faces=faces)
    for face in faces:
        face.smooth = True
        for loop in face.loops:
            loop[layer].uv = (loop.vert.co.x, loop.vert.co.z)


def goes_with(obj, vertex, wholly, bones):
    """Borne by these bones, so wholly, by its own for the rest."""
    if wholly <= 0.0:
        return
    told = {group.group: group.weight * (1.0 - wholly) for group in vertex.groups}
    for name, weight in bones:
        into = obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)
        told[into.index] = told.get(into.index, 0.0) + weight * wholly
    for group, weight in told.items():
        obj.vertex_groups[group].add([vertex.index], weight, "REPLACE")


# Degrees round it a collar is told at: closer in front, where its wings are.
ROUND_IT = sorted({*range(-180, 180, 6), *(2.5 * step for step in range(-14, 15))})
# A wing's fold, from the collar's top at so many degrees to its front so far down it, metres.
FOLD, DOWN = (4.0, 28.0), 0.022


def winged(obj, throat):
    """Its band and the two corners of that folded out and down over the tie."""
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()

    def rim(at):
        """Its top, cut down along the folds."""
        share = (abs(at) - FOLD[0]) / (FOLD[1] - FOLD[0])
        return throat.top(at) - DOWN * (1.0 - min(max(share, 0.0), 1.0))

    profile = [(share, 0.0) for share in (0.0, 0.12, 0.25, 0.4, 0.55, 0.7, 0.85, 0.985)]
    profile += [(1.0, -BAND / 2)] + [(share, -BAND) for share in (0.985, 0.7, 0.4, 0.2, 0.0)]
    rows = []
    for share, off in profile:
        row = []
        for at in ROUND_IT:
            z = throat.foot(at) + (rim(at) - throat.foot(at)) * share
            row.append(mesh.verts.new(throat.point(at, z, off)))
        rows.append(row)
    rings_joined(mesh, [*rows, rows[0]])
    wide = throat.out(15.0, 1.46)
    for side in (1.0, -1.0):
        a, b = (Vector((wide * math.radians(at), throat.top(at))) for at in reversed(FOLD))
        b.y = rim(FOLD[0])
        corner, along = Vector((b.x, throat.top(FOLD[0]))), (a - b).normalized()
        over = b + 2.0 * along * (corner - b).dot(along) - (corner - b)
        steps = 6
        sheets = []
        for off in (0.0019, 0.0007):
            sheet_ = {}
            for i in range(steps + 1):
                for j in range(steps + 1 - i):
                    p, q = i / steps, j / steps
                    flat = a * p + b * q + over * (1.0 - p - q)
                    hangs = 1.0 - p - q
                    lift = off + 0.0052 * hangs - 0.0016 * hangs * (1.0 - hangs)
                    at = side * math.degrees(flat.x / wide)
                    sheet_[i, j] = mesh.verts.new(throat.point(at, flat.y, lift))
            sheets.append(sheet_)
        for sheet_ in sheets:
            for i in range(steps):
                for j in range(steps - i):
                    mesh.faces.new((sheet_[i, j], sheet_[i + 1, j], sheet_[i, j + 1]))
                    if i + j < steps - 1:
                        mesh.faces.new((sheet_[i + 1, j], sheet_[i + 1, j + 1], sheet_[i, j + 1]))
        edge = [(i, 0) for i in range(steps)] + [(steps - i, i) for i in range(steps)]
        edge += [(0, steps - i) for i in range(steps)]
        rings_joined(mesh, [[one[at] for at in edge] for one in sheets])
    bmesh.ops.recalc_face_normals(mesh, faces=mesh.faces)
    crisp(mesh, 50.0)
    for face in mesh.faces:
        for loop in face.loops:
            at, out = about(loop.vert.co)
            loop[layer].uv = (math.radians(at) * out, loop.vert.co.z)
    fresh(obj, mesh)


def wound(obj, throat):
    """The tie's band round the collar, under its wings."""
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    layer = mesh.loops.layers.uv.active or mesh.loops.layers.uv.verify()
    rows = []
    for up, off in ((-0.0020, 0.0001), (-0.0010, 0.0017), (0.0085, 0.0017), (0.0097, 0.0001)):
        ring = [mesh.verts.new(throat.point(at, throat.foot(at) + up, off)) for at in ROUND_IT]
        rows.append(ring)
    made = rings_joined(mesh, rows)
    for face in made:
        face.smooth = True
        for loop in face.loops:
            at, out = about(loop.vert.co)
            loop[layer].uv = (loop.vert.co.z, math.radians(at) * out)
    mesh.normal_update()
    if sum(face.normal.dot(face.calc_center_median() - neck_axis(1.44)) for face in made) < 0.0:
        bmesh.ops.reverse_faces(mesh, faces=made)
    fresh(obj, mesh)


# A dress bow, metres: from its knot to a wing's end, half how tall that is there and by the knot, how
# far its knot stands before the collar's band, and how far its ends go back round the neck.
WING, WING_TALL, KNOT_OFF, WING_BACK = 0.051, (0.0195, 0.0070), 0.0060, 0.0110


def wing(mesh, layer, at, side, turned, behind, long):
    """One of its silk doubled over: gathered in pleats at the knot, full past them, then flat."""
    along, across = 12, 9
    rings, places = [], []
    lean = (math.cos(turned), math.sin(turned))
    for i in range(along + 1):
        u = i / along
        low, high = WING_TALL[1], WING_TALL[0]
        half = low + (high - low) * smoothstep(0.02, 0.80, u) - 0.0016 * smoothstep(0.8, 1.0, u)
        full = 0.0072 * math.sin(math.pi * min(u, 1.0) ** 0.55)
        ring, place = [], []
        for face in (1.0, -1.0):
            for j in range(across + 1):
                v = (2.0 * j / across - 1.0) * face
                x = 0.002 + WING * long * u * (1.0 - 0.05 * (1.0 - v * v) * u)
                z = v * half
                pleat = 0.0016 * math.cos(3.0 * math.pi * v + 0.7) * math.exp(-3.2 * u)
                out = full * (1.0 - 0.55 * v * v) + pleat - WING_BACK * u * u - behind
                # Its two sides part most where it is full, and meet at its edges.
                thick = 0.0007 + 0.0034 * math.sin(math.pi * u) * (1.0 - v * v)
                out -= 0.0 if face > 0.0 else thick
                flat = (x * lean[0] - z * lean[1], x * lean[1] + z * lean[0])
                ring.append(mesh.verts.new(at + Vector((side * flat[0], -out, flat[1]))))
                place.append((flat[0], flat[1]))
        rings.append(ring)
        places.append(place)
    faces = sheet(
        mesh, layer, rings, lambda row, step: places[row][step % (2 * across + 2)], 0, True
    )
    end = rings[-1]
    for j in range(across):
        corners = (end[j], end[j + 1], end[2 * across - j], end[2 * across + 1 - j])
        faces.append(mesh.faces.new(corners))
    bmesh.ops.recalc_face_normals(mesh, faces=faces)
    middle = at + Vector((side * WING * 0.5, 0.012 + behind, 0.0))
    faced(mesh, faces, middle)


def bowed(rig, outfit, throat, breast):
    """A dress bow tied before a wing collar, and the two studs of the shirt below it."""
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    rows = [
        [mesh.verts.new(throat.point(at, throat.foot(at) + up, off)) for at in ROUND_IT]
        for up, off in ((-0.0020, 0.0001), (-0.0010, 0.0019), (0.0085, 0.0019), (0.0097, 0.0001))
    ]
    faced(mesh, rings_joined(mesh, rows), neck_axis(1.44))
    at = throat.point(0.0, throat.foot(0.0) + 0.0042, KNOT_OFF)
    # No bow tied by hand has its wings alike.
    for side, turned, long in ((1.0, 0.05, 1.0), (-1.0, -0.03, 0.96)):
        wing(mesh, layer, at, side, turned - 0.13, 0.0042, long * 1.03)
        wing(mesh, layer, at, side, turned, 0.0, long)
    rows, core = [], at + Vector((0.0, 0.004, 0.0))
    for step in range(9):
        turn = math.pi * step / 8
        wide = max(math.sin(turn), 0.02) ** 0.55
        row = []
        for k in range(14):
            round_it = 2.0 * math.pi * k / 14
            x, out = math.cos(round_it), math.sin(round_it)
            x, out = (math.copysign(abs(one) ** 0.7, one) for one in (x, out))
            pleat = 1.0 - 0.10 * math.cos(3.0 * math.pi * x) * max(out, 0.0)
            tall = 0.0098 * math.copysign(abs(math.cos(turn)) ** 0.8, math.cos(turn))
            row.append(
                mesh.verts.new(
                    core + Vector((0.0072 * x * wide, -0.0118 * out * wide * pleat, tall))
                )
            )
        rows.append(row)
    faced(mesh, sheet(mesh, layer, rows, lambda row, k: (k * 0.003, row * 0.0024), 0, True), core)
    crisp(mesh, 62.0)
    body = Vector((0.0, 0.05, 1.35))
    for z in (1.392, 1.346):
        knob(mesh, breast.at(0.0, z, 0.0006), Vector((0.0, -1.0, 0.0)), 0.0034, 0.0021, 1, body)
    obj = put(outfit + "Bow", mesh, [material("Tie"), material("Gilt")], rig, bone="spine_03")
    nodding(obj, 1.41)


# A shirt come open: the height it is still buttoned to; degrees from straight ahead that the ends of
# its neckband stand at, how tall that is, metres, and how far it falls away from his neck there.
UNDONE, APART, NECKBAND, FALLS_OPEN = 1.350, 36.0, 0.041, 0.0130


def opened(rig, outfit, throat, breast, open_):
    """His shirt sprung open: its collar limp, the ends apart and fallen out, its front hanging."""
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    low, up = open_.foot - 0.040, 46
    # Metres in from its edge, and off what it lies on: a hem, and the far seam of what is doubled.
    hem = ((0.0030, -0.0012), (0.0, -0.0008), (0.0002, 0.0007), (0.0030, 0.0012), (0.0130, 0.0012))
    hem += ((0.0235, 0.0012), (0.0245, 0.0001))
    wide_open = throat.out(APART, 0.0) * math.sin(math.radians(APART))
    for side in (1.0, -1.0):
        rows = []
        for row in range(up + 1):
            v = row / up
            z = low + v * (1.437 - low)
            near = smoothstep(0.60, 1.0, v)
            above = min(max((z - UNDONE) / (1.437 - UNDONE), 0.0), 1.0)
            laps = 0.012 * smoothstep(UNDONE + 0.012, UNDONE - 0.014, z)
            edge = wide_open * above**1.15 - laps
            half = max(open_(z), 0.0) + 0.020
            outer = (
                half * (1.0 - near) + throat.out(60.0, 0.0) * math.sin(math.radians(60.0)) * near
            )
            columns = [
                *hem,
                *((0.0245 + (outer - edge - 0.0245) * k / 5, 0.0) for k in range(1, 6)),
            ]
            line = []
            for d, off in columns:
                x = edge + d
                foot = throat.over(x)
                top = foot[1] if foot is not None else throat.foot(68.0)
                rises = z + (top + 0.004 - 1.437) * near
                # Its edges fall away from him, and nothing of it is smooth any more.
                falls = 0.0085 * smoothstep(0.05, 0.75, above) * math.exp(-max(d, 0.0) / 0.017)
                falls *= 1.0 - 0.35 * near
                turn = math.atan2(z - UNDONE + 0.02, 0.012 + d) * 7.0 + 1.7 * side
                soft = 0.0013 * math.sin(turn) + 0.0009 * math.sin(z * 210.0 + d * 160.0 + side)
                soft *= smoothstep(0.004, 0.020, d) * smoothstep(1.0, 0.85, v)
                lies = off + falls + soft + (0.0014 if side > 0.0 else 0.0)
                at = breast.at(side * x, rises, lies)
                coat = breast.read(breast.within, side * x, rises)
                if not math.isnan(coat):
                    at.y = max(at.y, coat + 0.0014 - min(off, 0.0))
                line.append(mesh.verts.new(at))
            rows.append(line)
        laid_ahead(mesh, layer, rings_joined(mesh, rows, closed=False))
    steps = 52
    # How far up it, and how far off where a starched one stood: its inside, its top, its outside.
    profile = ((0.0, -0.0014), (0.45, -0.0014), (0.93, -0.0012), (1.0, 0.0002), (0.93, 0.0015))
    profile += ((0.45, 0.0016), (-0.10, 0.0016), (-0.16, 0.0002))
    rows = []
    for share, off in profile:
        ring = []
        for step in range(steps + 1):
            at = APART + (360.0 - 2.0 * APART) * step / steps
            at = at if at <= 180.0 else at - 360.0
            ahead = smoothstep(105.0, APART, abs(at))
            tall = NECKBAND * (1.0 - 0.16 * smoothstep(60.0, APART, abs(at)))
            limp = 0.0011 * math.sin(math.radians(at) * 9.0) * max(share, 0.0)
            # Toward its ends its upper half turns over, as a wing did that is no longer starched.
            turns = ahead * max(share - 0.45, 0.0) / 0.55
            z = throat.foot(at) + tall * share - 0.0030 * ahead * max(share, 0.0) - 0.0085 * turns
            out = off + limp + (0.0006 + FALLS_OPEN * ahead * max(share, 0.0)) * (share >= 0.0)
            out += 0.0080 * turns
            ring.append(mesh.verts.new(throat.point(at, z, out)))
        rows.append(ring)
    band = rings_joined(mesh, [*rows, rows[0]], closed=False)
    for end in (0, -1):
        band.append(mesh.faces.new([row[end] for row in rows]))
    bmesh.ops.recalc_face_normals(mesh, faces=band)
    for face in band:
        for loop in face.loops:
            at, out = about(loop.vert.co)
            loop[layer].uv = (math.radians(at) * out, loop.vert.co.z)
    crisp(mesh, 70.0)
    obj = put(outfit + "Open", mesh, [material("Collar")], rig, bone="spine_03")
    borne(obj, Skin([outfit]), open_)
    nodding(obj, 1.434)


# Metres the skin that every garment hides is sunk in it, from how far out a shoulder and up to how far
# short of a wrist; and what tells it, vertex by vertex, so that it can be raised again.
SUNK, SHOULDER_FROM, WRIST_SHORT, SUNK_BY = 0.011, (0.082, 0.104), (0.075, 0.045), "sunk"


def raised():
    """The skin where it was before `sunk`: what is made here is made over the whole of him."""
    for name in ("Body", "Body_LOD1"):
        obj = there(name)
        told = obj.data.attributes.get(SUNK_BY) if obj is not None else None
        if told is not None:
            moved(obj, [-Vector(one.vector) for one in told.data])
            obj.data.attributes.remove(obj.data.attributes[SUNK_BY])


def moved(obj, ways):
    keys = obj.data.shape_keys.key_blocks if obj.data.shape_keys else ()
    for vertex, way_ in zip(obj.data.vertices, ways):
        if way_.length > 0.0:
            for at in (vertex, *(key.data[vertex.index] for key in keys)):
                at.co += way_


def under_her_collar(data):
    """How much of its way each corner of her skin under a blouse's collar goes: none at its edge,
    and little near it, for the lace that shows there lies on it."""
    blouse = there("Blouse").data
    cloth = BVHTree.FromPolygons(
        [vertex.co for vertex in blouse.vertices], [face.vertices for face in blouse.polygons]
    )
    near = [v for v in data.vertices if v.co.z > 1.25 and abs(v.co.x) < 0.12]
    hid = {
        v.index: 1.0
        for v in near
        if cloth.ray_cast(v.co + v.normal * 0.0002, v.normal, 0.030)[0] is not None
    }
    beside = {}
    for a, b in data.edge_keys:
        beside.setdefault(a, []).append(b)
        beside.setdefault(b, []).append(a)
    for _ in range(5):
        hid = {at: min([hid[at], *(hid.get(to, 0.0) + 0.2 for to in beside[at])]) for at in hid}
    return hid


def sunk(rig, man):
    """What skin his clothes hide sunk away in them: with an arm down or raised it came through."""
    wrist = (rig.matrix_world @ rig.data.bones["hand_l"].head_local).x
    for name in ("Body", "Body_LOD1"):
        obj = there(name)
        if obj is None:
            continue
        ways = []
        hers = None if man else under_her_collar(obj.data)
        for vertex in obj.data.vertices:
            x, z = abs(vertex.co.x), vertex.co.z
            deep = smoothstep(*SHOULDER_FROM, x)
            if man and vertex.normal.y < -0.2:
                # And behind a shirt's front, but for what an open one shows.
                shown = 0.048 * min(max((z - UNDONE) / (1.437 - UNDONE), 0.0), 1.0) + 0.012
                front = smoothstep(shown, shown + 0.016, x) * smoothstep(1.436, 1.420, z)
                deep = max(deep, front)
            if hers:
                deep = max(deep, hers.get(vertex.index, 0.0))
            # A finger is thinner than this is deep: past a wrist it would be turned inside out.
            deep *= smoothstep(wrist - WRIST_SHORT[1], wrist - WRIST_SHORT[0], x)
            ways.append(-vertex.normal * SUNK * deep)
        moved(obj, ways)
        told = obj.data.attributes.new(SUNK_BY, "FLOAT_VECTOR", "POINT")
        for one, way_ in zip(told.data, ways):
            one.vector = way_


# Metres a suit's cuff is drawn out past its sleeve, and from how far along an arm.
CUFF_SHOWS, CUFF_FROM = 0.009, 0.013


def cuffs_shown(rig, outfit):
    """A finger's breadth of linen at the end of a sleeve: the port's was lost in it."""
    obj = there(outfit)
    if obj is None or obj.data.get("cuffs shown"):
        return
    slot = obj.data.materials.find(outfit + ".Shirt")
    linen = {
        at for face in obj.data.polygons if face.material_index == slot for at in face.vertices
    }
    for side, sign in (("l", 1.0), ("r", -1.0)):
        arm = Forearm(rig, side)
        of = [obj.data.vertices[at] for at in linen if obj.data.vertices[at].co.x * sign > 0.5]
        if not of:
            continue
        end = max(arm.past(vertex.co) for vertex in of)
        for vertex in of:
            share = smoothstep(end - CUFF_FROM, end, arm.past(vertex.co))
            vertex.co += arm.along * CUFF_SHOWS * share
    obj.data["cuffs shown"] = True


def fresh(obj, mesh):
    """Another mesh in a part's place, its slots kept and its bones told anew."""
    mesh.to_mesh(obj.data)
    mesh.free()


def within_collar(rings, skin, coat):
    """A muffler's rings, kept inside a turned-up collar where that stands about them."""
    reach, room = np.full((len(rings), len(rings[0])), np.inf), []
    for row, ring in enumerate(rings):
        lies = []
        for at, place in enumerate(ring):
            foot = neck_axis(place.z)
            out = Vector((place.x - foot.x, place.y - foot.y, 0.0))
            far = out.length
            out.normalize()
            hit = first(coat, foot, out, 0.16)
            if hit is not None:
                reach[row, at] = (hit - foot).length - COLLAR_GAP
            bare = first(skin, foot + out * 0.3, -out, 0.3)
            lies.append((foot, out, far, (bare - foot).length if bare is not None else 0.0))
        room.append(lies)
    rows = np.arange(len(rings))
    # Past the collar's points it swells out again by and by.
    eased = np.stack([(reach + EASES * np.abs(rows - row)[:, None]).min(0) for row in rows])
    for row, ring in enumerate(rings):
        # Its first wind lies under its second.
        under = 0.004 if row / (len(rings) - 1) < 0.30 else 0.0
        for at, (foot, out, far, bare) in enumerate(room[row]):
            held = min(far, max(eased[row, at] - under, bare + 0.003))
            ring[at] = Vector((foot.x + out.x * held, foot.y + out.y * held, ring[at].z))


def muffler(rig):
    """Wound round the throat inside the collar, one end down the breast under the coat, the other
    tucked in behind."""
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    body = tree_of("Body", "JacketCollar", "HandBand")
    turns, along, round_it = 1.42, 80, 10
    rows = []
    for step in range(along + 1):
        share = step / along
        phi = math.radians(28.0) + 2.0 * math.pi * turns * share
        # Low before, so an open jaw stays clear of it.
        z = (
            1.472
            + 0.030 * share
            - 0.034 * max(math.cos(phi), 0.0)
            + 0.010 * max(-math.cos(phi), 0.0)
        )
        foot = neck_axis(z)
        out = way(phi)
        hit = first(body, foot + out * 0.3, -out, 0.3)
        reach = min((hit - foot).length if hit is not None else 0.06, 0.082)
        middle = foot + out * (reach + 0.013 + 0.012 * math.sin(math.pi * share) - 0.012 * share**6)
        ring = []
        for turn in range(round_it):
            angle = 2.0 * math.pi * turn / round_it
            fold = 1.0 + 0.10 * math.sin(phi * 5.0 + angle * 3.0)
            ring.append(
                middle
                + out * math.cos(angle) * 0.0125 * fold
                + UP * math.sin(angle) * 0.0235 * fold
            )
        rows.append(ring)
    within_collar(rows, body, tree_of("Greatcoat"))
    rows = [[mesh.verts.new(place) for place in ring] for ring in rows]
    sheet(mesh, layer, rows, lambda row, step: (row * 0.006, step * 0.012), closed=True)
    # The end that hangs.
    fall = []
    for step in range(9):
        z = 1.446 - 0.022 * step
        y = -0.103 - 0.010 * math.sin(step / 8 * math.pi / 2)
        fall.append(
            [
                mesh.verts.new((0.012 + x, y + bulge, z))
                for x, bulge in (
                    (-0.034, 0.010),
                    (-0.024, -0.006),
                    (0.000, -0.010),
                    (0.024, -0.006),
                    (0.034, 0.010),
                )
            ]
        )
    sheet(mesh, layer, fall, lambda row, step: (row * 0.022, step * 0.015))
    bmesh.ops.recalc_face_normals(mesh, faces=mesh.faces)
    outward = sum(
        face.normal.dot(face.calc_center_median() - neck_axis(face.calc_center_median().z))
        for face in mesh.faces
    )
    if outward < 0.0:
        bmesh.ops.reverse_faces(mesh, faces=mesh.faces)
    crisp(mesh, 70.0)
    # Borne as the collar round it is.
    obj = put("Muffler", mesh, [material("Muffler")], rig, skin=Evened(("Jacket",)))
    for vertex in obj.data.vertices:
        turns_with_neck(obj, vertex, smoothstep(1.445, 1.480, vertex.co.z))
    return obj


def islands(mesh):
    seen, out = set(), []
    for vert in mesh.verts:
        if vert in seen:
            continue
        found, stack = [], [vert]
        seen.add(vert)
        while stack:
            one = stack.pop()
            found.append(one)
            for edge in one.link_edges:
                other = edge.other_vert(one)
                if other not in seen:
                    seen.add(other)
                    stack.append(other)
        out.append(found)
    return sorted(out, key=len, reverse=True)


def rims(verts):
    """The open edges of a sheet, a list to each way round, the tallest first."""
    edges, out = {edge for vert in verts for edge in vert.link_edges if edge.is_boundary}, []
    while edges:
        found = [edges.pop()]
        ends = list(found[0].verts)
        while ends:
            vert = ends.pop()
            for edge in vert.link_edges:
                if edge in edges:
                    edges.discard(edge)
                    found.append(edge)
                    ends.append(edge.other_vert(vert))
        out.append(found)

    def tall(rim):
        high = [vert.co.z for edge in rim for vert in edge.verts]
        return max(high) - min(high)

    return sorted(out, key=tall, reverse=True)


def closed_over(mesh, rim):
    """Where a knot sat, hair with no gap in its sheet."""
    layer = mesh.loops.layers.uv.verify()
    faces = bmesh.ops.edgeloop_fill(mesh, edges=rim)["faces"]
    made = bmesh.ops.poke(mesh, faces=faces)
    middle = made["verts"][0]
    middle.co.y += 0.003
    left, top, right, bottom = BUN_HAIR
    for face in made["faces"]:
        for loop in face.loops:
            off = loop.vert.co - middle.co
            share = 0.5 + 0.5 * math.sin(math.atan2(off.z, off.x))
            down = bottom if loop.vert is middle else top
            loop[layer].uv = (left + (right - left) * share, 1.0 - down)
    return middle.co.copy()


def off_line(at, start, end):
    along = end - start
    share = (at - start).dot(along) / max(along.length_squared, 1e-12)
    return (start + along * min(max(share, 0.0), 1.0) - at).length


def put_up(at, high, crown, rolled=1.0):
    """A place on hair combed close, `high` metres from its line, carried out onto its roll."""
    middle = Vector((0.0, -0.035, 1.615))
    off = at - middle
    phi = math.atan2(off.x, -off.y)
    ahead, behind = max(math.cos(phi), 0.0) ** 2, max(-math.cos(phi), 0.0) ** 2
    room = ROLL[0] * ahead + ROLL[2] * behind + ROLL[1] * (1.0 - ahead - behind)
    room *= rolled
    share = min(max(high - PARTS, 0.0) / SWELL, 1.0)
    swells = math.sqrt(1.0 - (1.0 - share) ** 2)
    # Drawn tight up the nape, and in again to the knot.
    room *= smoothstep(1.53, 1.61, at.z) * (1.0 - 0.45 * smoothstep(crown - 0.035, crown, at.z))
    combed = (
        1.0 + 0.055 * math.sin(phi * 17.0 + 2.2 * math.sin(phi * 3.0)) + 0.03 * math.sin(phi * 41.0)
    )
    out = Vector((off.x, off.y, off.z * 0.55 + 0.022)).normalized()
    return at + out * (room * swells * combed)


def pompadour(rig):
    """A woman's hair as it was worn in 1912: rolled up off her brow all round, a knot on her crown."""
    hair = there("Hair")
    for name, rolled in (("Pompadour", 1.0), ("PompadourCapped", PRESSED)):
        mesh = bmesh.new()
        mesh.from_mesh(hair.data)
        # What each vertex is of: her knot, or the rest.
        of = mesh.verts.layers.int.new("of")
        shell, *rest = islands(mesh)
        knot = next(
            part for part in rest if len(part) > 120 and max(abs(v.co.x) for v in part) > 0.03
        )
        for vert in knot:
            vert[of] = 1
        nape = max(vert.co.y for vert in shell) - 0.032
        curls = [
            vert
            for part in rest
            if part is not knot and min(v.co.y for v in part) > nape
            for vert in part
        ]
        line, *holes = rims(shell)
        line = [(edge.verts[0].co.copy(), edge.verts[1].co.copy()) for edge in line]
        crown = max(vert.co.z for vert in shell)
        middle = sum((vert.co for vert in knot), Vector()) / len(knot)
        bmesh.ops.delete(mesh, geom=curls, context="VERTS")
        seats = [put_up(closed_over(mesh, hole), PARTS + SWELL, crown, rolled) for hole in holes]
        bmesh.ops.subdivide_edges(mesh, edges=mesh.edges[:], cuts=1, use_grid_fill=True)
        top = put_up(Vector((0.0, 0.0, crown)), PARTS + SWELL, crown).z
        for vert in mesh.verts:
            if vert[of] == 1:
                off = vert.co - middle
                # Wound round itself: its turns rise as they go.
                coil = 1.0 + 0.085 * math.sin(math.atan2(off.y, off.x) + off.z * 210.0)
                wide, deep, high = off.x * 1.08 * coil, off.y * 1.5 * coil, off.z * 0.72
                vert.co = Vector((wide, 0.002 + deep, top + 0.005 + high))
            else:
                high = min(off_line(vert.co, *ends) for ends in line)
                vert.co = put_up(vert.co, high, crown, rolled)
        for sat in seats:
            near = [vert for vert in mesh.verts if (vert.co - sat).length < 0.045 and not vert[of]]
            for _ in range(12):
                bmesh.ops.smooth_vert(
                    mesh, verts=near, factor=0.5, use_axis_x=True, use_axis_y=True, use_axis_z=True
                )
        if name == "PompadourCapped":
            under_hat(mesh)
        crisp(mesh, 75.0)
        put(name, mesh, list(hair.data.materials), rig, "head")


def under_hat(mesh):
    """What a hat covers is pressed inside its crown, or left out."""
    hat = there("Hat")
    centre, slope = Vector((0.0, -0.018, 1.655)), 0.13
    fit = (max(abs(vert.co.x) for vert in hat.data.vertices) - 0.090) / 0.104
    wide, deep = 0.104 * fit - 0.006, 0.130 * fit - 0.006

    def over(vert):
        return vert.co.z - (centre.z + slope * (vert.co.y - centre.y))

    gone = [face for face in mesh.faces if min(over(vert) for vert in face.verts) > 0.020]
    bmesh.ops.delete(mesh, geom=gone, context="FACES")
    bmesh.ops.delete(
        mesh, geom=[vert for vert in mesh.verts if not vert.link_faces], context="VERTS"
    )
    for vert in mesh.verts:
        high = over(vert)
        if high < -0.022:
            continue
        off = Vector((vert.co.x / wide, (vert.co.y - centre.y) / deep, 0.0))
        # Under the brim it may stand out past the band; at it and over, not.
        most = 1.0 + 0.16 * smoothstep(-0.002, -0.022, high)
        if off.length > most:
            off *= most / off.length
            vert.co.x, vert.co.y = off.x * wide, centre.y + off.y * deep


def block(share):
    """How full a cork block stands at a place across it, -1 to 1."""
    return max(1.0 - abs(share) ** 6, 0.0) ** 0.42


def board(share):
    """The same of its canvas drawn over it: cork does not give, and only its edges are round."""
    return max(1.0 - abs(share) ** 14, 0.0) ** 0.5


def boards(deep, wide, xs, zs, sign):
    """How far out its canvas stands over its cork: flat, each block leaning as what it lies on does."""
    full = deep.copy()
    for column, (left, right) in enumerate(COLUMNS):
        for row, (low, high) in enumerate(ROWS):
            ups = [at for at, z in enumerate(zs) if low <= z <= high]
            ins = [at for at, x in enumerate(xs) if left <= x <= right]
            here = np.ix_(ups, ins)
            lies, across = deep[here], wide[here]
            up = np.repeat(np.array(zs)[ups][:, None], len(ins), 1)
            told = np.stack([np.ones(lies.size), across.ravel(), up.ravel()], 1)
            leans = np.linalg.lstsq(told, lies.ravel(), rcond=None)[0]
            leans[2] = np.clip(leans[2], -BOARD_LEANS, BOARD_LEANS)
            flat = (told @ leans).reshape(lies.shape)
            # No two blocks of cork were cut alike.
            own = math.sin(12.9 * row + 78.2 * column + 3.0 * sign)
            stands = flat + (lies - flat).max() + CORK * (1.0 + 0.07 * own)
            over = [board((xs[at] - left) / (right - left) * 2.0 - 1.0) for at in ins]
            along = [board((zs[at] - low) / (high - low) * 2.0 - 1.0) for at in ups]
            full[here] = lies + (stands - lies) * np.outer(along, over)
    return full


def filled(value, spans):
    for low, high in spans:
        if low <= value <= high:
            return block((value - low) / (high - low) * 2.0 - 1.0)
    return 0.0


def places(spans, low, high):
    """Where its canvas has a row or a column: closest where a block's side turns up from a seam."""
    half = (0.0, 0.012, 0.03, 0.06, 0.11, 0.20, 0.34)
    shares = (*half, 0.5, *[1.0 - share for share in reversed(half)])
    return [low, *[a + (b - a) * share for a, b in spans for share in shares], high]


def laid_out(values, spans):
    """Metres of canvas from its first place to each: over the blocks, not through them."""
    highs = [CORK * filled(value, spans) for value in values]
    steps = [
        math.hypot(b - a, high - low)
        for a, b, low, high in zip(values, values[1:], highs, highs[1:])
    ]
    return np.concatenate([[0.0], np.cumsum(steps)])


def spanned(across, lies):
    """A board over a row of heights: it goes straight across what dips between two of them."""
    hull = []
    for here in zip(across, lies):
        while len(hull) > 1:
            (ax, ay), (bx, by) = hull[-2:]
            if (bx - ax) * (here[1] - ay) - (by - ay) * (here[0] - ax) < 0.0:
                break
            hull.pop()
        hull.append(here)
    return np.interp(across, *zip(*hull))


def four(told):
    """Four bones to a vertex, as the game reads it."""
    kept = sorted(told.items(), key=lambda one: -one[1])[:4]
    whole = sum(weight for _, weight in kept)
    return [(name, weight / whole) for name, weight in kept]


class Belt(Skin):
    """A lifebelt's weights: the trunk's alone, but for a strap's over a shoulder, which rises as it does."""

    ROUND = tuple(
        (far * math.cos(turn), far * math.sin(turn))
        for far, count in ((0.0, 1), (0.018, 6), (0.034, 9))
        for turn in (2.0 * math.pi * step / count for step in range(count))
    )

    def __init__(self, names):
        super().__init__(names)
        # Of its hem and its straps: whose place's weights they take, and how far they go with an arm.
        self.told = {}
        # Of hers: the line its straps go round, and the turns about it of their two ends.
        self.straps = None

    def free(self, point):
        """How far a strap goes with the shoulder at a place of it."""
        if self.straps is None:
            return smoothstep(1.395, 1.450, point.z)
        middle, begins, ends = self.straps
        turn = math.atan2(point.z - 1.385, -(point.y - middle))
        share = (turn - begins) / (ends - begins)
        return smoothstep(*HERS_FREE, share) * smoothstep(*HERS_FREE, 1.0 - share)

    def at(self, point):
        place, free = self.told.get(point.to_tuple(5), (point, 0.0))
        borne = {name: weight for name, weight in super().at(place) if name in TRUNK}
        whole = sum(borne.values())
        borne = {name: w / whole for name, w in borne.items()} if whole > 0.05 else {TRUNK[-1]: 1.0}
        if free > 0.0:
            # The mean about it: a lapel's and a collar's edges go each their own way.
            borne = {name: weight * (1.0 - free) for name, weight in borne.items()}
            for x, y in self.ROUND:
                for name, weight in super().at(place + Vector((x, y, 0.0))):
                    borne[name] = borne.get(name, 0.0) + weight * free / len(self.ROUND)
        return four(borne)


def panel(under, sign, xs, zs):
    """A side of it, before (-1) or behind: where its canvas would lie without cork, and with it."""
    narrow = BELT_TOP[0 if sign < 0.0 else 1] / BELT_WIDE
    lies, wide = np.zeros((len(zs), len(xs))), np.zeros((len(zs), len(xs)))
    for row, z in enumerate(zs):
        for at, x in enumerate(xs):
            wide[row, at] = x * (1.0 - (1.0 - narrow) * smoothstep(*BELT_ARMS, z))
            hit = first(under, Vector((wide[row, at], sign * 0.6, z)), Vector((0.0, -sign, 0.0)))
            lies[row, at] = hit.y * sign if hit is not None else 0.02
        lies[row] = spanned(wide[row], lies[row])
    # Stiff: it spans what it lies on, and nothing under it comes through.
    deep = np.maximum(smoothed(lies, 16, 16, False), lies)
    deep = np.maximum(smoothed(deep, 12, 12, False), lies) + CANVAS
    out = boards(deep, wide, xs, zs, sign)
    flat, full = np.zeros((*deep.shape, 3)), np.zeros((*deep.shape, 3))
    for row, z in enumerate(zs):
        for at in range(len(xs)):
            flat[row, at] = (wide[row, at], sign * deep[row, at], z)
            full[row, at] = (wide[row, at], sign * out[row, at], z)
    return flat, full


def over_shoulder(front, back, middle, tree, clears):
    """A strap's rows from one panel's top to the other's, close on the shoulder and stiff across."""
    fine, count = 48, 24
    turns, reach, offs = (np.zeros((fine + 1, len(front))) for _ in range(3))
    outside = np.linspace(0.0, 1.0, len(front))
    ends = []
    for at, (a, b) in enumerate(zip(front, back)):
        ends.append(
            [
                (
                    math.atan2(p[2] - 1.385, -(p[1] - middle)),
                    math.hypot(p[2] - 1.385, p[1] - middle),
                )
                for p in (a, b)
            ]
        )
        for step in range(fine + 1):
            share = step / fine
            turns[step, at] = ends[at][0][0] + (ends[at][1][0] - ends[at][0][0]) * share
            offs[step, at] = a[0] + (b[0] - a[0]) * smoothstep(0.15, 0.85, share)
            goes = clears + (CLEARS_OUTSIDE - clears) * outside[at]
            offs[step, at] += math.copysign(goes * math.sin(math.pi * share) ** 2, a[0])
            away = Vector((0.0, -math.cos(turns[step, at]), math.sin(turns[step, at])))
            foot = Vector((offs[step, at], middle, 1.385))
            hit = first(tree, foot + away * 0.5, -away)
            reach[step, at] = (hit - foot).length if hit is not None else 0.05
    # A collar or a neck comes up through it: it keeps to the shoulder's own slope.
    half = len(front) // 2
    wides = np.abs(offs) - np.abs(offs[:, half : half + 1])
    slope = (reach[:, -2:-1] - reach[:, half : half + 1]) / wides[:, -2:-1]
    slope = smoothed(np.clip(slope, -0.42, 0.10), 0, 14, False)
    middles = reach[:, half : half + 1]
    lies = np.maximum(smoothed(middles, 0, 14, False), middles) + slope * wides + 0.009
    over = np.sin(np.linspace(0.0, math.pi, fine + 1))[:, None]
    lies -= SINKS * over**2 + HANGS_OVER * over * outside**2
    # Its canvas is doubled there, and a little full.
    across = np.linspace(-1.0, 1.0, len(front))
    lies += 0.004 * (1.0 - across**4)
    out = lies.copy()
    for at in range(len(front)):
        out[0, at], out[-1, at] = ends[at][0][1], ends[at][1][1]
    for _ in range(40):
        out[1:-1] = (out[:-2] + 2.0 * out[1:-1] + out[2:]) / 4.0
        out[3:-3] = np.maximum(out[3:-3], lies[3:-3])
    ys, zs = middle - np.cos(turns) * out, 1.385 + np.sin(turns) * out
    line = np.stack([offs, ys, zs], 2)
    rows = np.zeros((count + 1, len(front), 3))
    long = np.concatenate(
        [[0.0], np.cumsum(np.linalg.norm(np.diff(line[:, half], axis=0), axis=1))]
    )
    for at in range(len(front)):
        far = np.concatenate(
            [[0.0], np.cumsum(np.linalg.norm(np.diff(line[:, at], axis=0), axis=1))]
        )
        even = np.linspace(0.0, far[-1], count + 1)
        rows[:, at] = np.stack([np.interp(even, far, line[:, at, k]) for k in range(3)], 1)
    return rows, np.linspace(0.0, long[-1], count + 1)


def without_her_collar():
    """A tree of her blouse, but for what of a turned-down collar lies over the rest of it."""
    blouse, flesh = there("Blouse").data, tree_of("Body")
    whole = tree_of("Blouse")
    kept = []
    for face in blouse.polygons:
        at = face.center
        if at.z > 1.36 and math.hypot(at.x, at.y) < 0.15:
            where = flesh.find_nearest(at)[0]
            down = (where - at).normalized()
            if whole.ray_cast(at + down * LINED, down, (where - at).length)[0] is not None:
                continue
        kept.append(list(face.vertices))
    return BVHTree.FromPolygons([vertex.co for vertex in blouse.vertices], kept)


def on_her_shoulder(front, back, middle, tree):
    """Her strap's rows from one panel's top to the other's: soft, it lies on her cloth and its hem on it."""
    fine, count = 48, 24
    outside = np.linspace(0.0, 1.0, len(front))
    turns, reach, offs = (np.zeros((fine + 1, len(front))) for _ in range(3))
    ends = np.array(
        [
            [
                (
                    math.atan2(p[2] - 1.385, -(p[1] - middle)),
                    math.hypot(p[2] - 1.385, p[1] - middle),
                )
                for p in (a, b)
            ]
            for a, b in zip(front, back)
        ]
    )
    for at, (a, b) in enumerate(zip(front, back)):
        goes = HERS_GOES[0] + (HERS_GOES[1] - HERS_GOES[0]) * outside[at]
        for step in range(fine + 1):
            share = step / fine
            turns[step, at] = ends[at, 0, 0] + (ends[at, 1, 0] - ends[at, 0, 0]) * share
            offs[step, at] = a[0] + (b[0] - a[0]) * smoothstep(0.15, 0.85, share)
            offs[step, at] += math.copysign(goes * math.sin(math.pi * share) ** 1.4, a[0])
            away = Vector((0.0, -math.cos(turns[step, at]), math.sin(turns[step, at])))
            foot = Vector((offs[step, at], middle, 1.385))
            hit = first(tree, foot + away * 0.3, -away, 0.29)
            reach[step, at] = (hit - foot).length if hit is not None else np.nan
    for row in reach:
        told = np.flatnonzero(np.isfinite(row))
        row[:] = np.interp(np.arange(len(row)), told, row[told]) if len(told) else 0.04
    # Bridging what dips under it, never under what stands up.
    lies = np.maximum(smoothed(reach, 10, 10, False), reach)
    lies = np.maximum(smoothed(lies, 6, 8, False), reach)
    across = np.linspace(-1.0, 1.0, len(front))
    lies += HERS_LIES + 0.0025 * (1.0 - across**4)
    lies -= HERS_HANGS * np.sin(np.linspace(0.0, math.pi, fine + 1))[:, None] * outside**3
    out = lies.copy()
    out[0], out[-1] = ends[:, 0, 1], ends[:, 1, 1]
    for _ in range(40):
        out[1:-1] = (out[:-2] + 2.0 * out[1:-1] + out[2:]) / 4.0
        out[2:-2] = np.maximum(out[2:-2], lies[2:-2])
    ys, zs = middle - np.cos(turns) * out, 1.385 + np.sin(turns) * out
    line = np.stack([offs, ys, zs], 2)
    half, rows = len(front) // 2, np.zeros((count + 1, len(front), 3))
    for at in range(len(front)):
        far = np.linalg.norm(np.diff(line[:, at], axis=0), axis=1)
        far = np.concatenate([[0.0], np.cumsum(far)])
        if at == half:
            long = far[-1]
        even = np.linspace(0.0, far[-1], count + 1)
        rows[:, at] = np.stack([np.interp(even, far, line[:, at, k]) for k in range(3)], 1)
    return rows, np.linspace(0.0, long, count + 1), (middle, *ends[half, :, 0])


def rims_of(faces):
    """The open edges of a sheet, in loops, and at each corner of one its way out and its face's."""
    edges = {}
    for face in faces:
        for edge in face.edges:
            edges.setdefault(edge, []).append(face)
    beside = {}
    for edge, sides in edges.items():
        if len(sides) == 1:
            a, b = edge.verts
            out = (b.co - a.co).cross(sides[0].normal).normalized()
            if out.dot((a.co + b.co) * 0.5 - sides[0].calc_center_median()) < 0.0:
                out = -out
            for vert, other in ((a, b), (b, a)):
                beside.setdefault(vert, []).append((other, out, sides[0].normal.copy()))
    loops, left = [], set(beside)
    while left:
        here = min(left, key=lambda vert: vert.co.to_tuple())
        loop = []
        while here in left:
            left.discard(here)
            told = beside[here]
            out = sum((one[1] for one in told), Vector()).normalized()
            normal = sum((one[2] for one in told), Vector()).normalized()
            loop.append((here, out, normal))
            nexts = [one[0] for one in told if one[0] in left]
            here = nexts[0] if nexts else here
        loops.append(loop)
    return loops


def hemmed(mesh, layer, faces, skin):
    """Its edges turned in and sewn down: round as a cord, and tucked away toward the body."""
    made = []
    for loop in rims_of(faces):
        far = 0.0
        rows, along = [[one[0] for one in loop]], [0.0]
        for (a, _, _), (b, _, _) in zip(loop, [*loop[1:], loop[0]]):
            far += (b.co - a.co).length
            along.append(far)
        for off, deep, tucks in (
            (0.0032, 0.0012, 0),
            (0.0042, 0.0045, 0),
            (0.0026, 0.0085, 0),
            (-0.003, 0.0105, 0),
            (-0.006, 0.014, 1),
        ):
            row = []
            for vert, out, normal in loop:
                inward = deep + tucks * (EDGE - deep) * smoothstep(1.405, 1.385, vert.co.z)
                turned = mesh.verts.new(vert.co + out * off - normal * inward)
                if vert.co.to_tuple(5) in skin.told:
                    skin.told[turned.co.to_tuple(5)] = skin.told[vert.co.to_tuple(5)]
                row.append(turned)
            rows.append(row)
        made += sheet(
            mesh,
            layer,
            rows,
            lambda row, at, along=along: (along[at], HEMMED + row * 0.004),
            closed=True,
        )
    return made


def taut(points, count):
    """The line a tape drawn tight takes round points on a level, in `count` equal steps."""
    points = sorted({(round(x, 5), round(y, 5)) for x, y in points})
    halves = []
    for row in (points, points[::-1]):
        half = []
        for here in row:
            while len(half) > 1:
                (ax, ay), (bx, by) = half[-2:]
                if (bx - ax) * (here[1] - ay) - (by - ay) * (here[0] - ax) > 0.0:
                    break
                half.pop()
            half.append(here)
        halves += half[:-1]
    line = np.array([*halves, halves[0]])
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    at = np.linspace(0.0, along[-1], count, endpoint=False)
    return np.stack([np.interp(at, along, line[:, k]) for k in (0, 1)], 1), along[-1] / count


def ribbon(mesh, layer, path, across, half, thick=0.0007):
    """Tape along a path, both its faces: `across` its way over at each place, and half how wide."""
    path = [Vector(place) for place in path]
    rows = {1.0: [], -1.0: []}
    for step, (place, over, wide) in enumerate(zip(path, across, half)):
        ahead = path[min(step + 1, len(path) - 1)] - path[max(step - 1, 0)]
        over = Vector(over).normalized()
        out = ahead.cross(over).normalized()
        for face, kept in rows.items():
            kept.append(
                [
                    mesh.verts.new(place + over * wide * share + out * face * thick)
                    for share in (-1, 0, 1)
                ]
            )
    for face, kept in rows.items():
        made = sheet(mesh, layer, kept, lambda row, at: (at * 0.010, HEMMED + row * 0.011))
        if face < 0.0:
            bmesh.ops.reverse_faces(mesh, faces=made)


def bow(mesh, layer, at):
    """The tape's ends tied before her: two loops laid flat, a knot over them and what hangs of it."""

    def off(x, z, out):
        return at + Vector((x, -out, z))

    for side, long, droops in ((1.0, 1.0, 0.30), (-1.0, 0.88, 0.42)):
        loop = ((0.0, 0.006), (0.018, 0.007), (0.038, 0.009), (0.050, 0.013), (0.053, 0.017))
        loop += ((0.047, 0.021), (0.030, 0.021), (0.013, 0.017), (0.0, 0.012))
        path = [off(side * x * long, -droops * x * long, out) for x, out in loop]
        half = [0.0045, 0.0080, 0.0098, 0.0102, 0.0102, 0.0102, 0.0098, 0.0080, 0.0045]
        ribbon(mesh, layer, path, [(side * droops, 0.0, 1.0)] * len(path), half)
    for side, long in ((1.0, 0.118), (-1.0, 0.092)):
        path, over = [], []
        for step in range(7):
            down = step / 6
            sways = side * (0.004 + 0.020 * down - 0.007 * down * down) + 0.003 * math.sin(
                5.0 * down
            )
            path.append(
                off(sways, -0.004 - long * down, 0.011 + 0.003 * math.sin(3.0 * down + side))
            )
            over.append((1.0, 0.25 * math.sin(4.0 * down + side), 0.22 * side))
        ribbon(mesh, layer, path, over, [0.0048, 0.0082, 0.0100, 0.0105, 0.0105, 0.0105, 0.0105])
    rows = []
    for step in range(7):
        turn = math.pi * step / 6
        wide = 0.0002 + 0.0085 * math.sin(turn) ** 0.7
        rows.append(
            [
                mesh.verts.new(
                    off(
                        -0.0085 * math.cos(turn),
                        wide * math.sin(2.0 * math.pi * k / 10),
                        0.013 + 0.75 * wide * math.cos(2.0 * math.pi * k / 10),
                    )
                )
                for k in range(10)
            ]
        )
    faces = sheet(
        mesh, layer, rows, lambda row, at: (at * 0.005, HEMMED + row * 0.004), closed=True
    )
    faced(mesh, faces, off(0.0, 0.0, 0.013))


def pressed(full, flat, seam, at):
    """Where its tape lies there: over the edges of the two blocks it runs between, a little into them."""
    near = max((seam - 3, seam + 3), key=lambda row: abs(full[row, at, 1]))
    return flat[seam, at, :2] + 0.88 * (full[near, at, :2] - flat[seam, at, :2]) * (0.0, 1.0)


def lifebelt(rig, over):
    """One sheet of canvas from its hem before, over the shoulders, to its hem behind, sewn over six
    blocks of cork before and six behind; a tape tied round it."""
    cloth, hers = tree_of(*over), there("Suit") is None
    under = without_her_collar() if hers else cloth
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    xs = places(COLUMNS, -BELT_WIDE, BELT_WIDE)
    zs = places(ROWS, 1.022, 1.402)
    across, up = laid_out(xs, COLUMNS), laid_out(zs, ROWS)
    across -= across[-1] / 2.0
    skin = Belt([name for name in ("Jacket", *over) if there(name) is not None][:1])
    flats, fulls, grids, faces, hides = {}, {}, {}, [], ([], [])
    for sign in (-1.0, 1.0):
        flats[sign], fulls[sign] = panel(cloth, sign, xs, zs)
        grids[sign] = [[mesh.verts.new(place) for place in row] for row in fulls[sign]]
        foot = 0.0 if sign < 0.0 else BEHIND
        faces += sheet(
            mesh, layer, grids[sign], lambda row, at, foot=foot: (across[at], foot + up[row])
        )
        cover(hides, flats[sign])
    middle = float(flats[-1.0][-1, len(xs) // 2, 1] + flats[1.0][-1, len(xs) // 2, 1]) * 0.5
    for side in (-1.0, 1.0):
        borne = [at for at, x in enumerate(xs) if x * side > NECK_HALF]
        borne = borne if side > 0.0 else borne[::-1]
        tops = [[flats[sign][-1, at] for at in borne] for sign in (-1.0, 1.0)]
        if hers:
            rows, far, skin.straps = on_her_shoulder(*tops, middle, under)
        else:
            rows, far = over_shoulder(*tops, middle, cloth, CLEARS_COLLAR)
        cover(hides, rows)
        band = [[grids[-1.0][-1][at] for at in borne]]
        band += [[mesh.verts.new(place) for place in row] for row in rows[1:-1]]
        band += [[grids[1.0][-1][at] for at in borne]]
        for row in band[1:-1]:
            for vert in row:
                skin.told[vert.co.to_tuple(5)] = (vert.co.copy(), skin.free(vert.co))
        half, over_block = len(band) // 2, [across[at] for at in borne]
        up_to = [up[-1] + one for one in far]
        up_from = [BEHIND + up[-1] + far[-1] - one for one in far[half:]]
        for part, ups in ((band[: half + 1], up_to), (band[half:], up_from)):
            faces += sheet(mesh, layer, part, lambda row, at, u=over_block, v=ups: (u[at], v[row]))
    faced(mesh, faces, Vector((0.0, 0.0, 1.2)))
    rims = [[vert.co.copy() for vert, _, _ in loop] for loop in rims_of(faces)]
    hem = hemmed(mesh, layer, faces, skin)
    bmesh.ops.recalc_face_normals(mesh, faces=[*faces, *hem])
    faced(mesh, [*faces, *hem], Vector((0.0, 0.0, 1.2)))
    # The tape spans the seam it lies in, pressed a little into the cork to either side.
    seam, round_it = min(range(len(zs)), key=lambda row: abs(zs[row] - TIED)), []
    for sign in (-1.0, 1.0):
        round_it += [tuple(pressed(fulls[sign], flats[sign], seam, at)) for at in range(len(xs))]
    for step in range(40):
        out = way(2.0 * math.pi * step / 40)
        hit = first(cloth, Vector((0.0, -0.022, TIED)) + out * 0.6, -out)
        if hit is not None and abs(hit.x) < 0.2:
            round_it.append((hit.x + out.x * 0.006, hit.y + out.y * 0.006))
    line, apart = taut(round_it, 64)
    ways = np.roll(line, -1, 0) - np.roll(line, 1, 0)
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    band = [
        [
            mesh.verts.new((x + ahead[1] * out, y - ahead[0] * out, TIED + rise * TAPE))
            for (x, y), ahead in zip(line, ways)
        ]
        for rise, out in ((-1.0, -0.002), (-0.94, 0.0014), (0.94, 0.0014), (1.0, -0.002))
    ]
    tape = sheet(mesh, layer, band, lambda row, at: (at * apart, HEMMED + row * 0.007), closed=True)
    faced(mesh, tape, Vector((0.0, -0.022, TIED)))
    bow(mesh, layer, Vector((0.0, min(line[:, 1]), TIED)))
    crisp(mesh, 62.0)
    put("Lifebelt", mesh, [material("Lifebelt")], rig, skin=skin)
    for name in WORN_UNDER:
        belted(name, skin, BVHTree.FromPolygons(*hides), rims)


def cover(hides, grid):
    """Its canvas without the cork, put to what tells what it hides."""
    verts, faces = hides
    first_ = len(verts)
    rows, count = len(grid), len(grid[0])
    verts += [Vector(place) for row in grid for place in row]
    for row in range(rows - 1):
        for at in range(count - 1):
            here = first_ + row * count + at
            faces.append((here, here + 1, here + count + 1, here + count))


def together(data):
    """Its corners that lie at one place, in lists of two and more."""
    near, left, lists = KDTree(len(data.vertices)), set(range(len(data.vertices))), []
    for vertex in data.vertices:
        near.insert(vertex.co, vertex.index)
    near.balance()
    for vertex in data.vertices:
        if vertex.index in left:
            here = [at for _, at, _ in near.find_range(vertex.co, ONE_PLACE) if at in left]
            left.difference_update(here)
            if len(here) > 1:
                lists.append(here)
    return lists


def as_one(obj, lists):
    """What lay at one place put at one and borne alike.

    Told each by its own neighbours, or by the face of a lifebelt that a hair's breadth made the
    nearest, the two sides of a seam parted: slits in a shoulder, with her shirt white in them.
    """
    verts, groups = obj.data.vertices, obj.vertex_groups
    for here in lists:
        middle, told = Vector(), {}
        for at in here:
            middle += verts[at].co / len(here)
            for group in verts[at].groups:
                told[group.group] = told.get(group.group, 0.0) + group.weight / len(here)
        borne = four(told)
        for at in here:
            verts[at].co = middle
            for group in [group.group for group in verts[at].groups]:
                groups[group].remove([at])
            for group, weight in borne:
                groups[group].add([at], weight, "REPLACE")


def held_off(flesh, was, now):
    """Where a corner of her collar lies once pressed in: never through her neck, nor its folds as one."""
    share = smoothstep(*HER_COLLAR, math.hypot(was.x, was.y)) * smoothstep(1.32, 1.34, was.z)
    where, normal, _, _ = flesh.find_nearest(was, 0.04)
    if where is None or share == 0.0:
        return now
    over = max((was - where).dot(normal), 0.0)
    least = min(over, 0.0050 + 0.40 * over)
    where, normal, _, _ = flesh.find_nearest(now, 0.04)
    if where is None:
        return now
    short = least - (now - where).dot(normal)
    return now + normal * short * share if short > 0.0 else now


def belted(name, skin, tree, rims):
    """A garment as it is worn under a lifebelt: what that hides goes as it goes, and is pressed in.

    Borne as in the open, a coat's shoulder and breast came through canvas and cork with every arm
    that was raised. A shirt's front, its collar and its tie are starched, and go as one, but for
    what of them is under a strap: that went with his neck, and came through it at every nod.
    """
    worn = there(name)
    if worn is None:
        return
    old = there(name + "Belted")
    if old is not None:
        bpy.data.objects.remove(old, do_unlink=True)
    under = worn.copy()
    under.data = worn.data.copy()
    under.name = under.data.name = name + "Belted"
    bpy.context.scene.collection.objects.link(under)
    ends = [np.array(loop) for loop in rims]
    starched, collar = name.endswith(STARCHED), name.endswith("Collar")
    # Beside a strap a collar stands: pressed down with the coat there, it let the neck through.
    pressed = (0.0, PRESSED_BY_IT[1]) if collar else PRESSED_BY_IT
    deep = next((deep for end, deep in LIES_UNDER.items() if name.endswith(end)), 0.0105)
    body = there("Body").data
    flesh = BVHTree.FromPolygons([v.co for v in body.vertices], [f.vertices for f in body.polygons])
    passing = {}
    mesh = bmesh.new()
    mesh.from_mesh(under.data)
    unlined(mesh)
    mesh.to_mesh(under.data)
    mesh.free()
    lists = together(under.data)
    for vertex in under.data.vertices:
        where, normal, _, _ = tree.find_nearest(vertex.co, 0.10)
        hidden = held = 0.0
        if where is not None:
            if normal.dot(where - Vector((0.0, -0.02, 1.25))) < 0.0:
                normal = -normal
            off = vertex.co - where
            aside = (off - normal * off.dot(normal)).length
            # Metres in from its edge, under nought outside it.
            into = min(to_line(loop, np.array(where)) for loop in ends) - aside
            hidden, held = smoothstep(*GOES_WITH_IT, into), smoothstep(*HELD_BY_IT, into)
            inward = (deep + off.dot(normal)) * smoothstep(*pressed, into)
            if inward > 0.0:
                now = vertex.co - normal * inward
                vertex.co = held_off(flesh, vertex.co.copy(), now) if name == "Blouse" else now
        passing[vertex.index] = 4.0 * hidden * (1.0 - hidden)
        if hidden == 0.0 and not starched:
            continue
        if starched:
            told = dict(skin.at(vertex.co))
            z = vertex.co.z
            nods = nods_at(z) if collar else STIFF[0] * smoothstep(1.395, 1.455, z)
            told = {bone: weight * (1.0 - nods) for bone, weight in told.items()}
            told["neck_01"] = told.get("neck_01", 0.0) + nods
        else:
            held = hidden
            told = {under.vertex_groups[group.group].name: group.weight for group in vertex.groups}
        if held > 0.0:
            told = {bone: weight * (1.0 - held) for bone, weight in told.items()}
            skin.told[where.to_tuple(5)] = (where, skin.free(where) if where.z > 1.395 else 0.0)
            for bone, weight in skin.at(where):
                told[bone] = told.get(bone, 0.0) + weight * held
        for group in under.vertex_groups:
            group.remove([vertex.index])
        for bone, weight in four(told):
            group = under.vertex_groups.get(bone) or under.vertex_groups.new(name=bone)
            group.add([vertex.index], weight, "REPLACE")
    cloth = name in ("Blouse", "Suit", "Jacket", "Greatcoat")
    if cloth:
        relaxed(under.data, lambda vert: passing.get(vert.index, 0.0), 5)
    as_one(under, lists)
    if name.endswith("Waistcoat"):
        showing(under)
    if cloth:
        # Seen into past a lifebelt's side, with no inside it was a hole through her.
        lined(
            under.name,
            lambda vert: min(
                max(abs(vert.co.x) - 0.20, 0.0) + max(1.0 - vert.co.z, 0.0) - 0.05,
                off_a_crook(vert) - 0.125,
            ),
            0.0,
        )


def showing(under):
    """What a lifebelt and a coat leave to be seen of a waistcoat: a little of it at the neck."""
    mesh = bmesh.new()
    mesh.from_mesh(under.data)
    away = [
        face
        for face in mesh.faces
        if (at := face.calc_center_median()).z < 1.30 or abs(at.x) > 0.085 or at.y > -0.02
    ]
    bmesh.ops.delete(mesh, geom=away, context="FACES")
    mesh.to_mesh(under.data)
    mesh.free()


def to_line(loop, point):
    """Metres from a place to a closed line of places."""
    ahead = np.roll(loop, -1, 0) - loop
    along = np.einsum("ij,ij->i", point - loop, ahead) / np.maximum(
        np.einsum("ij,ij->i", ahead, ahead), 1e-12
    )
    near = loop + ahead * np.clip(along, 0.0, 1.0)[:, None]
    return float(np.sqrt(((near - point) ** 2).sum(1).min()))


# Under an arm, at rest straight out: where, and how far round it a bodice is eased and wholly so.
UNDER_ARM = Vector((0.200, -0.015, 1.295))
UNDER_ARM_ROUND, UNDER_ARM_WHOLE = 0.155, 0.085
# Metres its cloth's triangles are there at the most, and from how far round each is borne alike.
PIT_FINE, PIT_FELT = 0.015, 0.040
# What marks a face of a lining.
LINING = "lining"
# Metres a sheet's open edge is carried on there.
PIT_LAP = 0.010


def off_an_armpit(vert):
    return (Vector((abs(vert.co.x), vert.co.y, vert.co.z)) - UNDER_ARM).length


def crook():
    """Where an arm bends, at rest straight out, on its left."""
    rig = bpy.data.objects["Rig"]
    return rig.matrix_world @ rig.data.bones["lowerarm_l"].head_local


def off_a_crook(vert):
    return (Vector((abs(vert.co.x), vert.co.y, vert.co.z)) - crook()).length


def off_a_bend(vert):
    """Metres out of what is lined of a sleeved garment: about the armpits and round the elbows."""
    return min(off_an_armpit(vert) - 0.175, off_a_crook(vert) - 0.125)


def unlined(mesh):
    """What `lined` put in it before, taken out: only what is marked, for a hem has two sides too."""
    mark = mesh.faces.layers.int.get(LINING)
    if mark is not None:
        inside = [face for face in mesh.faces if face[mark]]
        bmesh.ops.delete(mesh, geom=inside, context="FACES")


def lined(name, off, far):
    """The inside of its cloth about an armpit or a crook: folded over itself there, it was a black
    tear, for the game draws no back of a face."""
    obj = there(name)
    if obj is None:
        return
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    unlined(mesh)
    # Before any face is held: a layer made anew lets go of them all.
    mark = mesh.faces.layers.int.get(LINING) or mesh.faces.layers.int.new(LINING)
    faces = [face for face in mesh.faces if max(map(off, face.verts)) < far]
    edges = {edge for face in faces for edge in face.edges}
    verts = {vert for face in faces for vert in face.verts}
    made = bmesh.ops.duplicate(mesh, geom=[*verts, *edges, *faces])["geom"]
    # In the very place of its outside: each is seen from its own side alone.
    inside = [one for one in made if isinstance(one, bmesh.types.BMFace)]
    bmesh.ops.reverse_faces(mesh, faces=inside)
    for face in inside:
        face[mark] = 1
    mesh.to_mesh(obj.data)
    mesh.free()
    print("wear: %s lined with %d faces" % (name, len(inside)))


def relaxed(data, share_of, rounds):
    """Its bones' weights evened out, each place's by its share."""
    mesh = bmesh.new()
    mesh.from_mesh(data)
    mesh.verts.ensure_lookup_table()
    ease(mesh, share_of, rounds)
    mesh.to_mesh(data)
    mesh.free()


def ease(mesh, share_of, rounds):
    weights = mesh.verts.layers.deform.verify()
    eased = {vert: share for vert in mesh.verts if (share := share_of(vert)) > 0.0}
    for _ in range(rounds):
        now = {}
        for vert, share in eased.items():
            beside = [edge.other_vert(vert) for edge in vert.link_edges]
            mean = {}
            for other in beside:
                for group, weight in other[weights].items():
                    mean[group] = mean.get(group, 0.0) + weight / len(beside)
            own = dict(vert[weights].items())
            now[vert] = {
                group: own.get(group, 0.0) * (1.0 - 0.6 * share)
                + mean.get(group, 0.0) * 0.6 * share
                for group in {*own, *mean}
            }
        for vert, told in now.items():
            # Four bones to a vertex, as the game reads it.
            kept = sorted(told.items(), key=lambda one: -one[1])[:4]
            whole = sum(weight for _, weight in kept)
            if whole <= 0.0:
                continue
            vert[weights].clear()
            for group, weight in kept:
                vert[weights][group] = weight / whole


def lapped(mesh, near):
    """Its sheets' open edges carried on over one another, so that no slit opens between them."""
    mesh.normal_update()
    rim = [
        edge
        for edge in mesh.edges
        if len(edge.link_faces) == 1 and max(map(off_an_armpit, edge.verts)) < near
    ]
    out = {}
    for edge in rim:
        face = edge.link_faces[0]
        a, b = (vert.co for vert in edge.verts)
        away = (b - a).cross(face.normal).normalized()
        if away.dot(face.calc_center_median() - a) > 0.0:
            away = -away
        for vert in edge.verts:
            out[vert] = out.get(vert, Vector()) + away
    cloth, laps = BVHTree.FromBMesh(mesh), {}
    for vert, toward in out.items():
        if toward.length < 1e-6:
            continue
        # Close under whichever sheet goes on from there.
        at, normal, _, _ = cloth.find_nearest(vert.co + toward.normalized() * PIT_LAP)
        laps[vert] = mesh.verts.new(at - normal * 0.0009, vert)
    for edge in rim:
        face = edge.link_faces[0]
        a, b = edge.verts
        if a not in laps or b not in laps:
            continue
        # Wound as its neighbour is: that goes from a to b, or back.
        loop = next(loop for loop in face.loops if loop.edge is edge)
        a, b = (a, b) if loop.vert is a else (b, a)
        lap = mesh.faces.new((b, a, laps[a], laps[b]), face)
        lap.smooth = True
        # Dyed as the edge it goes on from: a corner of its own has no place on the cloth's picture.
        for uv in mesh.loops.layers.uv.values():
            at = {corner.vert: corner[uv].uv.copy() for corner in face.loops}
            for corner, of in zip(lap.loops, (b, a, a, b), strict=True):
                corner[uv].uv = at[of]


def armpits(name):
    """Its cloth finer under the arms, and led from the trunk's bones to an arm's by degrees.

    It is several sheets there, their edges laid over one another: borne each by its own neighbours'
    bones, they parted as an arm was raised. By where it is alone, what lies together goes together.
    """
    obj = there(name)
    if obj is None or obj.data.get("armpits") == PIT_FINE:
        return
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    unlined(mesh)
    for _ in range(2):
        long = [
            edge
            for edge in mesh.edges
            if min(map(off_an_armpit, edge.verts)) < UNDER_ARM_ROUND
            and edge.calc_length() > PIT_FINE
        ]
        bmesh.ops.subdivide_edges(mesh, edges=long, cuts=1)
        bmesh.ops.triangulate(mesh, faces=[face for face in mesh.faces if len(face.verts) > 3])
    lapped(mesh, UNDER_ARM_ROUND)
    weights = mesh.verts.layers.deform.verify()
    about = [vert for vert in mesh.verts if off_an_armpit(vert) < UNDER_ARM_ROUND + PIT_FELT]
    near = KDTree(len(about))
    for index, vert in enumerate(about):
        near.insert(vert.co, index)
    near.balance()
    places = [
        [
            (other, (1.0 - (far / PIT_FELT) ** 2) ** 2)
            for _, other, far in near.find_range(vert.co, PIT_FELT)
        ]
        for vert in about
    ]
    for _ in range(4):
        now = [dict(vert[weights].items()) for vert in about]
        for vert, own, place in zip(about, now, places):
            share = smoothstep(UNDER_ARM_ROUND, UNDER_ARM_WHOLE, off_an_armpit(vert))
            if share <= 0.0:
                continue
            whole = sum(k for _, k in place)
            told = {group: weight * (1.0 - share) for group, weight in own.items()}
            for other, k in place:
                for group, weight in now[other].items():
                    told[group] = told.get(group, 0.0) + weight * share * k / whole
            # Four bones to a vertex, as the game reads it.
            kept = sorted(told.items(), key=lambda one: -one[1])[:4]
            whole = sum(weight for _, weight in kept)
            vert[weights].clear()
            for group, weight in kept:
                vert[weights][group] = weight / whole
    mesh.to_mesh(obj.data)
    mesh.free()
    obj.data["armpits"] = PIT_FINE


def outward(point):
    """Which way is out of a body about there: off its trunk's middle, off its arm's, by the nearer."""
    side = 1.0 if point.x > 0.0 else -1.0
    trunk = Vector((point.x / 0.17, (point.y + 0.02) / 0.12, 0.0))
    arm = Vector((0.0, point.y + 0.022, point.z - 1.402))
    off_trunk, off_arm = (trunk.length - 1.0) * 0.12, arm.length - 0.07
    # In at the shoulder an arm goes on as the trunk: only past it is it a thing of its own.
    if abs(point.x) < 0.12:
        off_arm += 0.12 - abs(point.x)
    of_trunk = Vector((side * abs(trunk.x) / 0.17, trunk.y / 0.12, 0.0)).normalized()
    nearer = smoothstep(-0.03, 0.03, off_arm - off_trunk)
    return of_trunk * nearer + arm.normalized() * (1.0 - nearer)


def lit_as_one(name):
    """Its sheets under an arm lit as one cloth, their insides too: each lit as it lay, what folds
    there shone like foil."""
    obj = there(name)
    if obj is None:
        return
    mesh = obj.data
    off = [off_an_armpit(vertex) for vertex in mesh.vertices]
    share = [smoothstep(UNDER_ARM_ROUND, UNDER_ARM_WHOLE, far) for far in off]
    outside = [
        face
        for face in mesh.polygons
        if min(off[corner] for corner in face.vertices) < UNDER_ARM_ROUND + PIT_FELT
        and outward(face.center).dot(face.normal) > 0.2
    ]
    near = KDTree(len(outside))
    for index, face in enumerate(outside):
        near.insert(face.center, index)
    near.balance()
    lies = {}
    for index, whole in enumerate(share):
        if whole > 0.0:
            told = Vector()
            for _, at, far in near.find_range(mesh.vertices[index].co, PIT_FELT):
                face = outside[at]
                told += face.normal * face.area * (1.0 - (far / PIT_FELT) ** 2) ** 2
            if told.length > 1e-9:
                lies[index] = told.normalized()
    normals = [normal.vector.copy() for normal in mesh.corner_normals]
    for loop in mesh.loops:
        lie = lies.get(loop.vertex_index)
        if lie is not None:
            # Turned about, not through nothing: an inside goes over to the light of the outside.
            had = normals[loop.index]
            had = -had if had.dot(lie) < 0.0 else had
            normals[loop.index] = had.lerp(lie, share[loop.vertex_index]).normalized()
    mesh.normals_split_custom_set(normals)


def for_dress_and_wreck(rig, outfit):
    """What a suit is worn with at dinner, and what the sea leaves of it."""
    throat, open_ = Throat(outfit), Opening(outfit + "Waistcoat")
    breast = Breast(outfit, throat)
    bowed(rig, outfit, throat, breast)
    opened(rig, outfit, throat, breast, open_)
    cuffs_shown(rig, outfit)
    for far in ("", "_LOD1"):
        vest = there(outfit + "Waistcoat" + far)
        if vest is not None:
            vest.data.materials[0] = material(outfit + ".Waistcoat")


def dress(rig):
    man = there("Skirt") is None
    raised()
    if man:
        head = Head()
        for outfit in ("Suit", "Jacket"):
            starched(rig, outfit)
            armpits(outfit)
            lined(outfit, off_a_bend, 0.0)
        for_dress_and_wreck(rig, "Suit")
        cuffed(rig, "Jacket")
        # A lifebelt goes on over a coat's breast, not over its lapels, and is tied for the thinnest: a
        # bridge coat's thick wool is pressed in under it.
        greatcoat(rig, lapels=False)
        lifebelt(rig, ("Suit", "Jacket"))
        greatcoat(rig)
        lined("Greatcoat", off_a_crook, 0.125)
        peaked_cap(rig, head)
        knitted_cap(rig, head)
        muffler(rig)
        for name in ("Suit", "SuitBelted", "Jacket", "JacketBelted", "Hand", "HandVested"):
            elbows(name, 0.034)
    else:
        armpits("Blouse")
        elbows("Blouse", 0.034)
        lifebelt(rig, ("Blouse", "Skirt"))
        lined("Blouse", off_a_bend, 0.0)
        pompadour(rig)
    sunk(rig, man)
    for name in ("Suit", "Jacket", "Hand", "HandVested", "Greatcoat", "Blouse"):
        for worn in filter(None, (there(name), there(name + "Belted"))):
            as_one(worn, together(worn.data))
    for name in ("Suit", "Jacket", "Blouse"):
        lit_as_one(name)
        lit_as_one(name + "Belted")
    made = ("Greatcoat", "Peaked", "Knitted", "Muffler", "Lifebelt", "Pompadour", "PompadourCapped")
    print(
        "wear: " + ", ".join("%s %d" % (n, len(there(n).data.polygons)) for n in made if there(n))
    )
