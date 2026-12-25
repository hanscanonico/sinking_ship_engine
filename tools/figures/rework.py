"""The people's clothes made again over the Unity port's figures (ADR 0333).

    blender -b --factory-startup UNITY/Assets/Art/Figures/NAME/Source~/NAME.blend \
        -P tools/figures/rework.py -- art/figures/NAME/NAME.blend

Reads the port's figure (its body, rig, takes and cloth) and writes ours: hats fitted to the head and
the hair pressed under them, ties of one piece, shirts that reach their collars, waistcoats joined
over the shoulders, trousers without holes, and insides to every collar, hem and cuff, since the game
draws no back of a face. After it film.py puts on what the film asks, and only then `python
tools/export_assets.py person woman ...` exports them, and film_teeth.py makes their teeth's pictures.

Blender's axes: a figure faces -Y, +X is its left, Z up, metres; it rests with its arms out.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

UP = Vector((0.0, 0.0, 1.0))
AHEAD = Vector((0.0, -1.0, 0.0))

# A man's hat: its foot's height at the head's middle, how it rises to the front, off the skin.
BAND_Z = 1.6265
BAND_RISE = 0.125
BAND_GAP = 0.0045
# How much of the hair is kept inside the band, and how far under it the hair is pressed in.
HAIR_IN = 0.016
HAIR_PRESSED = 0.020

# The share of its faces a part keeps a few metres off: the port's own (dress.FAR).
FAR = {
    "HairCapped": 0.45,
    "HairCropCapped": 0.45,
    "HairSlickCapped": 0.45,
    "Suit": 0.33,
    "Hand": 0.30,
    "Jacket": 0.60,
    "Blouse": 0.40,
    "HandWaistcoat": 0.40,
    "HandVested": 0.30,
    "HandFront": 0.22,
    "HandBand": 0.40,
    "SuitWaistcoat": 0.50,
    "JacketWaistcoat": 0.50,
    "Cap": 0.30,
    "Bowler": 0.30,
    "Hat": 0.30,
}

NECK_FOOT = Vector((0.0, -0.014, 1.463))
NECK_HEAD = Vector((0.0, -0.044, 1.556))


def smoothstep(low, high, value):
    t = min(max((value - low) / (high - low), 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


def there(name):
    return bpy.data.objects.get(name)


def tree_of(*names):
    """One tree of several parts, without what makes them up being told apart."""
    vertices, faces = [], []
    for name in names:
        obj = there(name)
        if obj is None:
            continue
        first = len(vertices)
        vertices += [v.co.copy() for v in obj.data.vertices]
        faces += [[first + i for i in p.vertices] for p in obj.data.polygons]
    return BVHTree.FromPolygons(vertices, faces)


class Skin:
    """The weights of the nearest cloth or skin, for what is made here."""

    def __init__(self, names):
        self.parts = []
        for name in names:
            obj = there(name)
            if obj is not None:
                self.parts.append((obj, tree_of(name)))

    def at(self, point):
        best = None
        for obj, tree in self.parts:
            where, _, face, far = tree.find_nearest(point)
            if where is not None and (best is None or far < best[3]):
                best = (obj, face, where, far)
        obj, face, where, _ = best
        shares, total = {}, 0.0
        for index in obj.data.polygons[face].vertices:
            vertex = obj.data.vertices[index]
            near = 1.0 / max((vertex.co - where).length, 1e-4)
            total += near
            for group in vertex.groups:
                name = obj.vertex_groups[group.group].name
                shares[name] = shares.get(name, 0.0) + group.weight * near
        shares = sorted(((w / total, n) for n, w in shares.items()), reverse=True)[:4]
        whole = sum(w for w, _ in shares) or 1.0
        return [(n, w / whole) for w, n in shares]


def lay_uv(mesh, layer, centre, radius=0.1):
    """In metres: flat faces from above, the rest unrolled round an upright line."""
    for face in mesh.faces:
        face.normal_update()
        flat = abs(face.normal.z) > 0.62
        angles = [math.atan2(p.vert.co.x - centre.x, -(p.vert.co.y - centre.y)) for p in face.loops]
        for loop, angle in zip(face.loops, angles):
            at = loop.vert.co
            # A face over the seam behind is laid out whole.
            if angle - angles[0] > math.pi:
                angle -= 2.0 * math.pi
            elif angle - angles[0] < -math.pi:
                angle += 2.0 * math.pi
            loop[layer].uv = (at.x, at.y) if flat else (angle * radius, at.z)


def crisp(mesh, degrees=48.0):
    for face in mesh.faces:
        face.smooth = True
    for edge in mesh.edges:
        if len(edge.link_faces) == 2:
            edge.smooth = edge.calc_face_angle(0.0) < math.radians(degrees)


def put(name, mesh, materials, rig, bone=None, skin=None):
    """A mesh in the place of the part of that name, hung on one bone or skinned as what is near."""
    old = there(name)
    if old is not None:
        bpy.data.objects.remove(old, do_unlink=True)
    data = bpy.data.meshes.new(name)
    mesh.to_mesh(data)
    mesh.free()
    obj = bpy.data.objects.new(name, data)
    data.name = name
    bpy.context.scene.collection.objects.link(obj)
    for material in materials:
        data.materials.append(material)
    obj.parent = rig
    obj.modifiers.new("Armature", "ARMATURE").object = rig
    if bone is not None:
        obj.vertex_groups.new(name=bone).add(range(len(data.vertices)), 1.0, "REPLACE")
    elif skin is not None:
        for vertex in data.vertices:
            for group, weight in skin.at(vertex.co):
                into = obj.vertex_groups.get(group) or obj.vertex_groups.new(name=group)
                into.add([vertex.index], weight, "REPLACE")
    return obj


# ---------------------------------------------------------------------------- hats


class Head:
    """The skull round an upright line, smoothed: how far out it is at an angle, 0 to the front."""

    AROUND = 72

    def __init__(self):
        self.tree = tree_of("Body")
        self.middle = Vector((0.0, -0.052, 0.0))
        rays = []
        for step in range(self.AROUND):
            out = self.way(2.0 * math.pi * step / self.AROUND)
            far = [self.out_to(out, self.foot(out * 0.09) + up) for up in (0.0, 0.008, 0.016)]
            rays.append(max(far))
        # Its first few harmonics: a hat's band is smoother than a skull.
        self.waves = []
        for k in range(4):
            c = sum(r * math.cos(2 * math.pi * k * i / self.AROUND) for i, r in enumerate(rays))
            s = sum(r * math.sin(2 * math.pi * k * i / self.AROUND) for i, r in enumerate(rays))
            scale = (1.0 if k == 0 else 2.0) / self.AROUND
            self.waves.append((c * scale, s * scale))
        spill = max(r - self.reach(2 * math.pi * i / self.AROUND) for i, r in enumerate(rays))
        self.waves[0] = (self.waves[0][0] + max(spill, 0.0), 0.0)

    @staticmethod
    def way(phi):
        return Vector((math.sin(phi), -math.cos(phi), 0.0))

    def foot(self, off):
        """The band's foot's height at a place off the head's middle: higher ahead."""
        return BAND_Z - BAND_RISE * off.y

    def out_to(self, out, z):
        hit = self.tree.ray_cast(self.middle + UP * z + out * 0.3, -out, 0.3)
        return 0.3 - hit[3] if hit[0] is not None else 0.075

    def reach(self, phi):
        return sum(
            c * math.cos(k * phi) + s * math.sin(k * phi) for k, (c, s) in enumerate(self.waves)
        )

    def at(self, phi, out, rise):
        """A place `out` metres off the skull there and `rise` over the band's foot."""
        off = self.way(phi) * (self.reach(phi) + out)
        return self.middle + off + UP * (self.foot(off) + rise)

    def clear(self, point, room):
        """Pushed out of the skull, by `room` metres."""
        inside = self.middle + UP * 1.62
        way = point - inside
        far = way.length
        way.normalize()
        hit = self.tree.ray_cast(inside + way * 0.4, -way, 0.4)
        if hit[0] is None:
            return point
        return inside + way * max(far, 0.4 - hit[3] + room)


def rings_joined(mesh, rings, slot=0, closed=True):
    faces = []
    for lower, upper in zip(rings, rings[1:]):
        count = len(lower)
        for step in range(count if closed else count - 1):
            after = (step + 1) % count
            face = mesh.faces.new((lower[step], lower[after], upper[after], upper[step]))
            face.material_index = slot
            faces.append(face)
    return faces


def fan(mesh, ring, top, slot=0):
    faces = []
    for step in range(len(ring)):
        face = mesh.faces.new((ring[step], ring[(step + 1) % len(ring)], top))
        face.material_index = slot
        faces.append(face)
    return faces


def inside_band(mesh, head, around, deep=0.03, foot=(BAND_GAP, 0.0)):
    """The sweatband and a little of the crown's inside, seen from under a brim."""
    out = BAND_GAP - 0.002
    phis = [2.0 * math.pi * step / around for step in range(around)]
    rings = [
        [mesh.verts.new(head.at(phi, off, rise)) for phi in phis]
        for off, rise in (foot, (out, 0.0005), (out - 0.001, deep))
    ]
    faced(mesh, rings_joined(mesh, rings), head.middle + UP * BAND_Z, out=False)


def faced(mesh, faces, centre, out=True):
    """One piece wound the same way throughout, and that away from the head, or in to it."""
    bmesh.ops.recalc_face_normals(mesh, faces=faces)
    away = 0.0
    for face in faces:
        face.normal_update()
        way = face.calc_center_median() - centre
        away += face.normal.dot(way.normalized()) * face.calc_area()
    if (away > 0.0) != out:
        bmesh.ops.reverse_faces(mesh, faces=faces)


def flat_cap(rig, head, material):
    """A workman's cap of eight gored pieces, full behind and buttoned down on to a stiff peak."""
    around = 48
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    phis = [2.0 * math.pi * step / around for step in range(around)]
    # Its rise over the band's foot, how far it stands out, and the share of the way to its middle.
    profile = (
        (0.000, BAND_GAP, 0.00),
        (0.013, BAND_GAP + 0.0010, 0.00),
        (0.0165, BAND_GAP + 0.0050, 0.00),
        (0.026, BAND_GAP + 0.0125, 0.00),
        (0.039, BAND_GAP + 0.0160, 0.00),
        (0.053, BAND_GAP + 0.0130, 0.00),
        (0.067, BAND_GAP + 0.0020, 0.05),
        (0.079, BAND_GAP, 0.24),
        (0.087, BAND_GAP, 0.48),
        (0.0915, BAND_GAP, 0.74),
        (0.0925, BAND_GAP, 0.93),
    )
    rings = []
    for number, (rise, out, share) in enumerate(profile):
        ring = []
        for phi in phis:
            ahead, behind = max(math.cos(phi), 0.0), max(-math.cos(phi), 0.0)
            loose = smoothstep(0.014, 0.036, rise) * (1.0 - share)
            # Full and slouched behind; ahead it is drawn out and down over the peak.
            wide = out + loose * (0.009 * behind + 0.017 * ahead**2)
            tall = rise * (1.0 - 0.36 * ahead**2 * smoothstep(0.012, 0.05, rise) * (1.0 - share))
            tall -= 0.006 * behind * loose
            # Each piece swells between its seams.
            wide += 0.0024 * abs(math.sin(4.0 * phi)) * smoothstep(0.013, 0.03, rise)
            point = head.at(phi, wide, tall)
            middle = head.middle + UP * (head.foot(Vector((0.0, 0.0, 0.0))) + rise)
            point = Vector(
                (
                    point.x + (middle.x - point.x) * share,
                    point.y + (middle.y - point.y) * share,
                    point.z + (middle.z - point.z) * share,
                )
            )
            if number > 2:
                point = head.clear(point, 0.009)
            ring.append(mesh.verts.new(point))
        rings.append(ring)
    core = head.middle + UP * (BAND_Z + 0.03)
    top = head.middle + UP * (BAND_Z + 0.0925)
    faced(mesh, rings_joined(mesh, rings) + fan(mesh, rings[-1], mesh.verts.new(top)), core)
    crown_top = max(v.co.z for v in mesh.verts)
    # The button.
    button = []
    for radius, rise in ((0.0085, -0.001), (0.0080, 0.0026), (0.0050, 0.0044)):
        button.append(
            [
                mesh.verts.new(
                    (top.x + math.sin(a) * radius, top.y - math.cos(a) * radius, crown_top + rise)
                )
                for a in (2.0 * math.pi * step / 12 for step in range(12))
            ]
        )
    knob = mesh.verts.new((top.x, top.y, crown_top + 0.005))
    faced(mesh, rings_joined(mesh, button) + fan(mesh, button[-1], knob), core)
    inside_band(mesh, head, around)

    # The peak, stiff and bent round the brow, out of the band's foot.
    across, along = 20, 5
    wide = math.radians(64.0)
    sheets = []
    for under in (False, True):
        rows = []
        for row in range(along + 1):
            out = row / along
            line = []
            for step in range(across + 1):
                side = step / across * 2.0 - 1.0
                phi = side * wide
                far = 0.050 * max(1.0 - abs(side) ** 2.6, 0.0) * out
                drop = 0.015 * out**1.4 * (1.0 - 0.25 * side * side) + 0.004 * side * side * out
                thick = 0.0042 * math.sqrt(max(1.0 - (out * 0.96) ** 6, 0.0))
                point = head.at(
                    phi, BAND_GAP - 0.001 + far, 0.0052 - drop - (thick if under else 0.0)
                )
                line.append(mesh.verts.new(point))
            rows.append(line)
        sheets.append(rows)
    upper, lower = sheets
    peak = rings_joined(mesh, upper, closed=False)
    peak += rings_joined(mesh, [upper[-1]] + list(reversed(lower)), closed=False)
    bmesh.ops.recalc_face_normals(mesh, faces=peak)
    probe = peak[across * 2 + across // 2]
    probe.normal_update()
    if probe.normal.z < 0.0:
        bmesh.ops.reverse_faces(mesh, faces=peak)
    crisp(mesh, 55.0)
    lay_uv(mesh, layer, head.middle)
    return put("Cap", mesh, (material,), rig, "head")


def bow(mesh, at, out, along, size, slot, tails=0.0):
    """A ribbon tied: two loops, a knot over them, and two tails when it has them."""
    up = out.cross(along).normalized()

    def ribbon(points, half, thick):
        rings = []
        for number, (point, facing) in enumerate(points):
            ahead = points[min(number + 1, len(points) - 1)][0] - points[max(number - 1, 0)][0]
            ahead.normalize()
            side = facing.cross(ahead).normalized()
            wide = half[number]
            rings.append(
                [
                    mesh.verts.new(point + side * wide * a + facing * thick * b)
                    for a, b in ((-1, -0.5), (1, -0.5), (1, 0.5), (0, 0.9), (-1, 0.5))
                ]
            )
        faces = rings_joined(mesh, rings, slot)
        faces.append(mesh.faces.new(rings[0]))
        faces.append(mesh.faces.new(rings[-1]))
        for face in faces:
            face.material_index = slot
        bmesh.ops.recalc_face_normals(mesh, faces=faces)

    for side in (-1.0, 1.0):
        points, half = [], []
        for step in range(11):
            turn = math.pi * 2.0 * step / 10
            away = 0.5 - 0.5 * math.cos(turn)
            point = (
                at + along * side * size * away + out * size * (0.10 + 0.24 * math.sin(turn) * away)
            )
            facing = (out * math.cos(turn * 0.5) + along * side * math.sin(turn * 0.5)).normalized()
            points.append((point + up * 0.1 * size * away * side, facing))
            half.append(size * (0.20 + 0.20 * away))
        ribbon(points, half, 0.0012)
    knot = []
    for step in range(7):
        turn = math.pi * (step / 6.0 - 0.5)
        knot.append(
            (
                at
                + up * math.sin(turn) * size * 0.27
                + out * size * (0.12 + 0.22 * math.cos(turn)),
                (out * math.cos(turn) + up * math.sin(turn)).normalized(),
            )
        )
    ribbon(knot, [size * 0.16] * 7, 0.0014)
    if tails > 0.0:
        for side in (-1.0, 1.0):
            points = []
            for step in range(6):
                t = step / 5.0
                points.append(
                    (
                        at
                        + along * side * tails * (0.15 + 0.75 * t)
                        - up * tails * 0.42 * t * t
                        + out * size * (0.12 + 0.05 * math.sin(6.0 * t)),
                        out,
                    )
                )
            ribbon(points, [size * (0.16 + 0.12 * step / 5.0) for step in range(6)], 0.0012)


def brimmed(mesh, foot, brim_rings, thick):
    """A brim out from its band and back under: its faces."""
    upper = [[mesh.verts.new(p) for p in ring] for ring in brim_rings]
    lower = [[mesh.verts.new(p - UP * thick) for p in ring] for ring in brim_rings]
    return rings_joined(mesh, [foot] + upper + list(reversed(lower)))


def bowler(rig, head, felt, silk):
    """A bowler: a hard round crown, a narrow brim rolled at the sides, a corded band and its bow."""
    around = 48
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    phis = [2.0 * math.pi * step / around for step in range(around)]
    crown = (
        (0.000, BAND_GAP, 0.00),
        (0.025, BAND_GAP + 0.0012, 0.00),
        (0.044, BAND_GAP + 0.0020, 0.00),
        (0.062, BAND_GAP + 0.0010, 0.02),
        (0.078, BAND_GAP, 0.09),
        (0.091, BAND_GAP, 0.21),
        (0.101, BAND_GAP, 0.38),
        (0.1075, BAND_GAP, 0.58),
        (0.1105, BAND_GAP, 0.80),
    )
    rings = []
    for rise, out, share in crown:
        ring = []
        for phi in phis:
            point = head.at(phi, out, rise)
            middle = head.middle + UP * (BAND_Z + rise)
            ring.append(mesh.verts.new(point.lerp(middle, share)))
        rings.append(ring)
    top = mesh.verts.new(head.middle + UP * (BAND_Z + 0.1115))
    crown = rings_joined(mesh, rings) + fan(mesh, rings[-1], top)
    brim = []
    for t in (0.12, 0.35, 0.60, 0.80, 0.93, 1.0):
        ring = []
        for phi in phis:
            side, fore = math.sin(phi) ** 2, math.cos(phi) ** 2
            lift = 0.019 * side * t**2.4 - 0.007 * fore * t**1.6
            # Rolled over at its edge, most at the sides.
            wide = 0.041 * (t - 0.10 * side * smoothstep(0.85, 1.0, t))
            ring.append(head.at(phi, BAND_GAP + wide, lift + 0.0006))
        brim.append(ring)
    core = head.middle + UP * (BAND_Z + 0.03)
    faced(mesh, crown + brimmed(mesh, rings[0], brim, 0.0030), core)
    # From the brim's underside, so no light comes between them.
    inside_band(mesh, head, around, 0.045, (BAND_GAP + 0.041 * 0.12, -0.0024))
    # The band, corded at both edges, and the brim's bound edge.
    band = [
        [mesh.verts.new(head.at(phi, BAND_GAP + out, rise)) for phi in phis]
        for out, rise in (
            (0.0004, 0.0010),
            (0.0026, 0.0018),
            (0.0030, 0.0040),
            (0.0025, 0.0060),
            (0.0028, 0.0200),
            (0.0036, 0.0222),
            (0.0032, 0.0242),
            (0.0006, 0.0250),
        )
    ]
    faced(mesh, rings_joined(mesh, band, 1), core)
    side = math.radians(97.0)
    at = head.at(side, BAND_GAP + 0.003, 0.0125)
    out = head.way(side)
    bow(mesh, at, out, out.cross(UP).normalized(), 0.021, 1)
    crisp(mesh, 50.0)
    lay_uv(mesh, layer, head.middle)
    return put("Bowler", mesh, (felt, silk), rig, "head")


def ladys_hat(rig, felt, ribbon):
    """A hat of 1912: a deep crown, a wide brim turned up at one side, a sash of ribbon and its bow."""
    old = there("Hat")
    centre, slope = Vector((0.0, -0.018, 1.655)), 0.13
    # Its band stays the port's, let out for each woman's head and hair.
    fit = max(abs(v.co.x) for v in old.data.vertices) / 0.189
    around = 56
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    phis = [2.0 * math.pi * step / around for step in range(around)]

    def place(phi, half_x, half_y, rise):
        x, y = math.sin(phi) * half_x * fit, -math.cos(phi) * half_y * fit
        return Vector((centre.x + x, centre.y + y, centre.z + rise + slope * y))

    crown = (
        (0.000, 0.104, 0.130),
        (0.016, 0.105, 0.131),
        (0.034, 0.106, 0.131),
        (0.052, 0.105, 0.127),
        (0.068, 0.100, 0.120),
        (0.081, 0.090, 0.108),
        (0.090, 0.074, 0.089),
        (0.0955, 0.052, 0.063),
        (0.0975, 0.027, 0.033),
    )
    rings = [[mesh.verts.new(place(phi, *half, rise)) for phi in phis] for rise, *half in crown]
    # Pinched a little along its top, as a soft crown is.
    for ring in rings[-3:]:
        for vert in ring:
            vert.co.z -= 0.006 * math.exp(-((vert.co.x / 0.018) ** 2))
    crown = rings_joined(mesh, rings) + fan(mesh, rings[-1], mesh.verts.new(centre + UP * 0.0915))
    brim = []
    for t in (0.06, 0.22, 0.42, 0.62, 0.80, 0.93, 1.0):
        ring = []
        for phi in phis:
            left = max(math.sin(phi - 0.35), 0.0) ** 2
            ahead = max(math.cos(phi), 0.0) ** 2
            behind = max(-math.cos(phi), 0.0) ** 2
            wide = 0.090 * t * (1.0 - 0.08 * behind)
            # Turned up at her left, down a little behind, lifted off her eyes.
            rise = 0.034 * left * t**2 + 0.016 * ahead * t**1.3 - 0.015 * behind * t**1.5
            rise -= 0.006 * t**2 * (1.0 - left) + 0.0028 * math.sin(3.0 * phi + 0.6) * t**2
            ring.append(place(phi, 0.104 + wide / fit, 0.130 + wide / fit, rise + 0.0006))
        brim.append(ring)
    core = centre + UP * 0.03
    faced(mesh, crown + brimmed(mesh, rings[0], brim, 0.0032), core)
    inside = [[mesh.verts.new(p - UP * 0.0032) for p in brim[0]]]
    for off, rise, share in (
        (0.0025, 0.0005, 0.0),
        (0.004, 0.030, 0.0),
        (0.005, 0.058, 0.02),
        (0.006, 0.078, 0.18),
        (0.006, 0.086, 0.55),
    ):
        ring = [place(phi, 0.104 - off, 0.130 - off, rise) for phi in phis]
        inside.append([mesh.verts.new(p.lerp(centre + UP * rise, share)) for p in ring])
    within = rings_joined(mesh, inside) + fan(
        mesh, inside[-1], mesh.verts.new(centre + UP * 0.0865)
    )
    faced(mesh, within, core, out=False)
    # The sash, in soft folds.
    sash = []
    for number in range(9):
        t = number / 8.0
        ring = []
        for phi in phis:
            swell = 0.0035 * math.sin(math.pi * t) ** 0.5
            fold = 0.0016 * math.sin(
                t * 15.0 + 1.4 * math.sin(phi * 2.0) + 0.6 * math.sin(phi * 5.0)
            )
            half = 0.1052 + swell + fold * math.sin(math.pi * t)
            ring.append(mesh.verts.new(place(phi, half, half + 0.026, 0.001 + 0.036 * t)))
        sash.append(ring)
    faced(mesh, rings_joined(mesh, sash, 1), core)
    side = math.radians(68.0)
    at = place(side, 0.110, 0.136, 0.022)
    out = Vector((math.sin(side) * 0.136, -math.cos(side) * 0.110, 0.0)).normalized()
    bow(mesh, at, out, out.cross(UP).normalized(), 0.046, 1, tails=0.075)

    crisp(mesh, 55.0)
    lay_uv(mesh, layer, centre)
    return put("Hat", mesh, (felt, ribbon), rig, "head")


def hair_under(style, head):
    """A man's hair cut inside the band and pressed in under it, so none comes through a hat."""
    for far in ("", "_LOD1"):
        hair, cut = there(style + far), there(style + "Capped" + far)
        if hair is None or cut is None:
            continue
        mesh = bmesh.new()
        mesh.from_mesh(hair.data)

        def over(vert):
            return vert.co.z - head.foot(vert.co - head.middle)

        gone = [f for f in mesh.faces if min(over(v) for v in f.verts) > HAIR_IN * 0.4]
        bmesh.ops.delete(mesh, geom=gone, context="FACES")
        bmesh.ops.delete(mesh, geom=[v for v in mesh.verts if not v.link_faces], context="VERTS")
        for vert in mesh.verts:
            high = over(vert)
            if high > HAIR_IN:
                vert.co.z -= high - HAIR_IN
            off = vert.co - head.middle
            off.z = 0.0
            phi = math.atan2(off.x, -off.y)
            most = head.reach(phi) + BAND_GAP - 0.0028
            most += 0.022 * smoothstep(0.0, HAIR_PRESSED, -high)
            if off.length > most:
                pressed = head.middle + off.normalized() * most
                vert.co.x, vert.co.y = pressed.x, pressed.y
        mesh.to_mesh(cut.data)
        mesh.free()
        print("rework: %s cut to %d faces" % (cut.name, len(cut.data.polygons)))


# ---------------------------------------------------------------------------- clothes


def ways_round(count=120):
    """Ways spread evenly over a sphere."""
    ways = []
    for step in range(count):
        z = 1.0 - 2.0 * (step + 0.5) / count
        turn = step * math.pi * (3.0 - math.sqrt(5.0))
        wide = math.sqrt(1.0 - z * z)
        ways.append(Vector((math.cos(turn) * wide, math.sin(turn) * wide, z)))
    return ways


WAYS = ways_round()


def backs_seen(name, outfits):
    """The faces of a part whose backs something outside can see past the rest of what is worn."""
    obj = there(name)
    seen = set()
    for outfit in outfits:
        tree = tree_of(*outfit)
        for polygon in obj.data.polygons:
            if polygon.index in seen:
                continue
            corners = [obj.data.vertices[index].co for index in polygon.vertices]
            spots = [polygon.center] + [polygon.center.lerp(c, 0.8) for c in corners]
            starts = [spot - polygon.normal * 0.0008 for spot in spots]
            ways = [way for way in WAYS if way.dot(polygon.normal) < -0.08]
            if any(tree.ray_cast(at, way, 3.0)[0] is None for at in starts for way in ways):
                seen.add(polygon.index)
    return seen


def lined(name, outfits, thick=0.0016):
    """An inside to every part of a garment whose back shows: its cloth again, faced in."""
    obj = there(name)
    # In triangles first: a bent quad and its twin would fold along different diagonals.
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    bmesh.ops.triangulate(mesh, faces=mesh.faces)
    mesh.to_mesh(obj.data)
    mesh.free()
    seen = backs_seen(name, outfits)
    own = tree_of(name)
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    mesh.faces.ensure_lookup_table()
    mesh.normal_update()
    # And the faces beside them, for a body that bends.
    chosen = {mesh.faces[index] for index in seen}
    for _ in range(2):
        chosen |= {f for face in list(chosen) for v in face.verts for f in v.link_faces}
    faces = sorted(chosen, key=lambda f: f.index)
    layers = list(mesh.loops.layers.uv.values())
    weights = mesh.verts.layers.deform.verify()
    twins = {}

    def twin(vert):
        if vert not in twins:
            room = thick
            hit = own.ray_cast(vert.co - vert.normal * 0.0005, -vert.normal, thick * 3.0)
            # Its own faces round a hollow corner are no far side of it.
            if hit[0] is not None and hit[2] not in {f.index for f in vert.link_faces}:
                room = min(room, max(hit[3] * 0.4, 0.0007))
            made = mesh.verts.new(vert.co - vert.normal * room)
            for group, weight in vert[weights].items():
                made[weights][group] = weight
            twins[vert] = made
        return twins[vert]

    rims = [
        (e, e.link_faces[0])
        for e in mesh.edges
        if len(e.link_faces) == 1 and e.link_faces[0] in chosen
    ]
    count = 0
    for face in faces:
        inner = mesh.faces.new([twin(v) for v in reversed(face.verts)])
        inner.material_index = face.material_index
        inner.smooth = True
        corners = {loop.vert: loop for loop in face.loops}
        for loop, vert in zip(inner.loops, reversed(face.verts)):
            for layer in layers:
                loop[layer].uv = corners[vert][layer].uv
        count += 1
    for edge, face in rims:
        a = next(loop for loop in face.loops if loop.edge == edge)
        b = a.link_loop_next
        rim = mesh.faces.new((b.vert, a.vert, twins[a.vert], twins[b.vert]))
        rim.material_index = face.material_index
        rim.smooth = True
        for corner, source in zip(rim.loops, (b, a, a, b)):
            for layer in layers:
                corner[layer].uv = source[layer].uv
        count += 1
    mesh.to_mesh(obj.data)
    mesh.free()
    print("rework: %s of %d faces, %d more within" % (name, len(obj.data.polygons) - count, count))


# The working shirt's picture: metres to a unit of its unwrap, and the middle of an empty stretch.
SHIRT_METRES = 2.18
SHIRT_PLAIN = (0.165, 0.845)


def as_shirt(across, up):
    return (SHIRT_PLAIN[0] + across / SHIRT_METRES, SHIRT_PLAIN[1] + up / SHIRT_METRES)


def shirt_front_made(rig, cloth, buttons):
    """A working shirt's front in one piece from its neckband down into the trousers, buttoned."""
    shirt, body = tree_of("Hand"), tree_of("Body")
    across, down, low = 28, 44, 1.005
    wide = ((1.00, 0.112), (1.12, 0.124), (1.28, 0.130), (1.38, 0.120), (1.47, 0.098))

    def half(z):
        for (z0, w0), (z1, w1) in zip(wide, wide[1:]):
            if z <= z1:
                return w0 + (w1 - w0) * smoothstep(z0, z1, z)
        return wide[-1][1]

    def met(tree, x, z):
        hit = tree.ray_cast(Vector((x, -0.5, z)), -AHEAD, 0.55)
        return hit[0].y if hit[0] is not None else None

    grid = []
    for row in range(down + 1):
        line = []
        for column in range(across + 1):
            u = column / across * 2.0 - 1.0
            # Its top follows the neckband's foot, up to the sides.
            top = 1.443 + 0.006 * smoothstep(0.25, 0.8, abs(u))
            z = low + (top - low) * row / down
            x = u * half(z)
            line.append([x, met(shirt, x, z), z, met(body, x, z)])
        grid.append(line)
    # Over the shirt's open neck it is drawn tight from edge to edge, clear of the chest.
    known = [[point[1] is not None for point in line] for line in grid]
    for r, line in enumerate(grid):
        for c, point in enumerate(line):
            if known[r][c] and point[3] is not None and point[1] > point[3] - 0.002:
                known[r][c] = False
            if not known[r][c]:
                point[1] = (point[3] if point[3] is not None else -0.10) - 0.008
    for _ in range(240):
        for r, line in enumerate(grid):
            for c, point in enumerate(line):
                near = [grid[q][c][1] for q in (r - 1, r + 1) if 0 <= q <= down]
                near += [line[q][1] for q in (c - 1, c + 1) if 0 <= q <= across]
                mean = sum(near) / len(near)
                if known[r][c]:
                    # The shirt's own creases eased, never let through.
                    point[1] = min(point[1], mean) if point[1] - mean < 0.004 else point[1]
                else:
                    clear = point[3] - 0.0065 if point[3] is not None else mean
                    point[1] = min(mean, clear)
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    made = []
    for line in grid:
        row = []
        for c, (x, y, z, _) in enumerate(line):
            edge = min(c, across - c) / across
            # The placket, a fold's thickness proud down the middle.
            placket = 0.0011 if abs(x) < 0.0165 else 0.0
            row.append(
                mesh.verts.new((x, y - 0.0013 - 0.0017 * smoothstep(0.0, 0.08, edge) - placket, z))
            )
        made.append(row)
    faces = rings_joined(mesh, made, closed=False)
    for face in faces:
        face.normal_update()
    if sum(f.normal.y for f in faces) > 0.0:
        bmesh.ops.reverse_faces(mesh, faces=faces)
    for face in faces:
        for loop in face.loops:
            loop[layer].uv = as_shirt(loop.vert.co.x, loop.vert.co.z - 1.25)
    middle = across // 2
    for z in (1.422, 1.358, 1.292, 1.226, 1.160, 1.094):
        row = min(range(down + 1), key=lambda r: abs(made[r][middle].co.z - z))
        at = made[row][middle].co.copy()
        rings = []
        for radius, off in (
            (0.0056, -0.0004),
            (0.0056, 0.0013),
            (0.0048, 0.0021),
            (0.0024, 0.0016),
        ):
            turns = [2.0 * math.pi * step / 12 for step in range(12)]
            rings.append(
                [
                    mesh.verts.new(
                        at + AHEAD * off + Vector((math.sin(t), 0.0, math.cos(t))) * radius
                    )
                    for t in turns
                ]
            )
        knob = rings_joined(mesh, rings, 1)
        knob.append(mesh.faces.new(rings[-1]))
        knob[-1].material_index = 1
        faced(mesh, knob, at - AHEAD * 0.004)
    crisp(mesh, 60.0)
    return put("HandFront", mesh, (cloth, buttons), rig, skin=Skin(["Hand", "Body"]))


def cut_under(name, over, room=0.016):
    """What a waistcoat or a front hides of the shirt under it, gone: it would come through it."""
    obj, cover = there(name), there(over)
    tree = tree_of(over)
    edges = bmesh.new()
    edges.from_mesh(cover.data)
    rim = [v.co.copy() for v in edges.verts if any(len(e.link_faces) == 1 for e in v.link_edges)]
    edges.free()
    near = KDTree(len(rim))
    for index, at in enumerate(rim):
        near.insert(at, index)
    near.balance()
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    mesh.normal_update()
    slot = obj.data.materials.find("Hand.Shirt")

    def covered(vert):
        hit = tree.ray_cast(vert.co - vert.normal * 0.014, vert.normal, 0.06)
        return hit[0] is not None and near.find(hit[0])[2] > room

    hidden = {v for v in mesh.verts if covered(v)}
    gone = [f for f in mesh.faces if f.material_index == slot and all(v in hidden for v in f.verts)]
    bmesh.ops.delete(mesh, geom=gone, context="FACES")
    mesh.to_mesh(obj.data)
    mesh.free()
    print("rework: %s without %d faces under %s" % (name, len(gone), over))


def neck_axis(z):
    share = (z - NECK_FOOT.z) / (NECK_HEAD.z - NECK_FOOT.z)
    return NECK_FOOT.lerp(NECK_HEAD, share)


def yoke(rig, linen):
    """A working shirt's neckband and the yoke it is sewn to, whole over the shoulders."""
    around = 56
    body = tree_of("Body")
    cloth = tree_of("Body", "Hand")
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    skin = Skin(["Hand", "Body"])
    phis = [2.0 * math.pi * step / around for step in range(around)]
    foot, tall = [], []
    for phi in phis:
        out = Head.way(phi)
        base = 1.452 - 0.020 * (0.5 + 0.5 * math.cos(phi)) ** 2
        high = base + 0.026 * (0.82 + 0.18 * (0.5 - 0.5 * math.cos(phi)))
        reach = 0.0
        for z in (base + 0.012, base + 0.022):
            hit = body.ray_cast(neck_axis(z) + out * 0.2, -out, 0.2)
            reach = max(reach, min(0.2 - hit[3] if hit[0] is not None else 0.06, 0.075))
        foot.append((out, reach, base))
        tall.append(high)
    rings = []
    # The band: its inside, its top's round, its outside down to the yoke.
    for off, share in (
        (0.0015, 0.0),
        (0.0018, 0.93),
        (0.0032, 1.0),
        (0.0052, 0.93),
        (0.0068, 0.10),
    ):
        ring = []
        for (out, reach, base), high in zip(foot, tall):
            z = base + (high - base) * share
            spot = neck_axis(z) + out * (reach + off)
            if share == 0.10 and -out.y < 0.2:
                # Its foot over the slope of the shoulder, not in it.
                hit = cloth.ray_cast(Vector((spot.x, spot.y, high)), -UP, 0.05)
                if hit[0] is not None:
                    spot.z = min(max(spot.z, hit[0].z + 0.0030), high - 0.004)
            ring.append(mesh.verts.new(spot))
        rings.append(ring)
    # The yoke, laid out over whichever stands higher, the shirt or the shoulder.
    rows = []
    for far in (0.010, 0.020, 0.032, 0.045, 0.058, 0.070):
        row = []
        for out, reach, base in foot:
            # Ahead it stops short: the shirt's front goes on from there.
            ahead = smoothstep(0.35, 0.85, -out.y)
            reached = far * (1.0 - 0.72 * ahead)
            spot = neck_axis(base) + out * (reach + reached)
            hit = cloth.ray_cast(Vector((spot.x, spot.y, base + 0.035)), -UP, 0.12)
            z = hit[0].z + 0.0036 if hit[0] is not None else base - reached
            # The neck leans out over its own foot ahead: no higher there than the band's.
            if -out.y > 0.2:
                z = min(z, base + 0.004 - reached * 0.35 * smoothstep(0.2, 0.6, -out.y))
            row.append(Vector((spot.x, spot.y, z)))
        rows.append(row)
    for _ in range(3):
        for r, row in enumerate(rows):
            before = [v.co for v in rings[-1]] if r == 0 else rows[r - 1]
            after = rows[r + 1] if r + 1 < len(rows) else row
            eased = []
            for i, p in enumerate(row):
                mean = (row[i - 1].z + row[(i + 1) % around].z + before[i].z + after[i].z) * 0.25
                eased.append(max(p.z, mean) if r + 1 < len(rows) else p.z)
            for p, z in zip(row, eased):
                p.z = z
    laid = [[mesh.verts.new(p) for p in row] for row in rows]
    rings += laid
    # Its edge turned under.
    rings.append([mesh.verts.new(v.co - UP * 0.0045) for v in laid[-1]])
    rings_joined(mesh, rings)
    bmesh.ops.recalc_face_normals(mesh, faces=mesh.faces)
    probe = next(f for f in laid[2][around // 2].link_faces)
    if probe.normal.z < 0.0:
        bmesh.ops.reverse_faces(mesh, faces=mesh.faces)
    crisp(mesh, 60.0)
    lay_uv(mesh, layer, NECK_FOOT, 0.07)
    for face in mesh.faces:
        flat = abs(face.normal.z) > 0.62
        for loop in face.loops:
            u, v = loop[layer].uv
            loop[layer].uv = as_shirt(u, v if flat else v - NECK_FOOT.z)
    return put("HandBand", mesh, (linen,), rig, skin=skin)


def no_old_collar(obj):
    """What the shirt keeps of the collar it was made with, which stands through its neckband."""
    slot = obj.data.materials.find("Hand.Shirt")
    body = tree_of("Body")
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)

    def near(at):
        out = (at - neck_axis(at.z)).to_2d().to_3d()
        far = out.length
        out.normalize()
        hit = body.ray_cast(neck_axis(at.z) + out * 0.2, -out, 0.2)
        reach = min(0.2 - hit[3] if hit[0] is not None else 0.06, 0.075)
        return at.z > 1.415 and far < reach + 0.013

    gone = [f for f in mesh.faces if f.material_index == slot and any(near(v.co) for v in f.verts)]
    bmesh.ops.delete(mesh, geom=gone, context="FACES")
    mesh.to_mesh(obj.data)
    mesh.free()
    print("rework: %s without %d faces of its old collar" % (obj.name, len(gone)))


def strapped(obj, rig):
    """A waistcoat's fronts joined to its back over the shoulders."""
    data = obj.data
    under = tree_of("Hand", "HandBand", "HandFront", "Body")
    mesh = bmesh.new()
    mesh.from_mesh(data)
    slot = data.materials.find("Waistcoat")
    layer = mesh.loops.layers.uv.active
    weights = mesh.verts.layers.deform.verify()
    # Its fronts' tops, which stood off the chest, laid down on the shirt.
    step = {}
    for vert in {v for f in mesh.faces if f.material_index == slot for v in f.verts}:
        if vert.co.y < -0.02 and vert.co.z > 1.31:
            around = [(x, z) for x in (-0.012, 0.0, 0.012) for z in (-0.012, 0.0, 0.012)]
            hits = [
                under.ray_cast(Vector((vert.co.x + x, -0.4, vert.co.z + z)), -AHEAD, 0.6)[0]
                for x, z in around
            ]
            hits = [hit.y for hit in hits if hit is not None]
            far = min(hits) - 0.0065 - vert.co.y if hits else 0.0
            step[vert] = min(max(far, -0.008), 0.028) * smoothstep(1.31, 1.42, vert.co.z)
    for _ in range(5):
        step = {
            v: (far + sum(step.get(e.other_vert(v), far) for e in v.link_edges))
            / (1 + len(v.link_edges))
            for v, far in step.items()
        }
    for vert, far in step.items():
        vert.co.y += far
    rim = {
        v
        for e in mesh.edges
        if len(e.link_faces) == 1 and e.link_faces[0].material_index == slot
        for v in e.verts
    }
    skin = Skin(["HandBand", "HandFront", "Hand"])
    for side in (-1.0, 1.0):
        fronts = [v.co.copy() for v in rim if v.co.x * side > 0.0 and v.co.y < 0.0]
        backs = [v.co.copy() for v in rim if v.co.x * side > 0.0 and v.co.y > 0.0]
        top = max(p.z for p in fronts)
        fronts = sorted((p for p in fronts if p.z > top - 0.012), key=lambda p: abs(p.x))
        top = max(p.z for p in backs)
        backs = sorted((p for p in backs if p.z > top - 0.014), key=lambda p: abs(p.x))
        ahead = (fronts[0], fronts[-1])
        # Behind, the strap takes the outer half of the back's top.
        back_in = min(backs, key=lambda p: abs(abs(p.x) - 0.052))
        behind = (back_in, backs[-1])
        across, along = 7, 14
        rows = []
        for step in range(along + 1):
            t = step / along
            row = []
            for column in range(across + 1):
                u = column / across
                a = ahead[0].lerp(ahead[1], u) - UP * 0.004 + Vector((0.0, 0.0012, 0.0))
                b = behind[0].lerp(behind[1], u) - UP * 0.012 - Vector((0.0, 0.0022, 0.0))
                plan = a.lerp(b, t)
                # Clear of the neckband on its way over, and short of the shoulder's point.
                clear = (0.086 + 0.036 * u) * max(math.sin(math.pi * t), 0.0) ** 0.5
                over = smoothstep(0.0, 0.3, min(t, 1.0 - t))
                plan.x = side * (max(abs(plan.x), clear) * (1.0 - over) + clear * over)
                hit = under.ray_cast(Vector((plan.x, plan.y, 1.515)), -UP, 0.3)
                rest = hit[0].z if hit[0] is not None else plan.z - 0.004
                # Its edges lie closer than its middle.
                lift = 0.0052 - 0.0018 * (2.0 * u - 1.0) ** 2
                row.append((plan, a.z + (b.z - a.z) * t, rest, lift))
            rows.append(row)
        heights = [[max(rest + lift, low - 0.03) for _, low, rest, lift in row] for row in rows]
        for r in (0, along):
            heights[r] = [low for _, low, _, _ in rows[r]]
        for _ in range(3):
            eased = [list(line) for line in heights]
            for r in range(1, along):
                for c in range(across + 1):
                    sides = heights[r][max(c - 1, 0)] + heights[r][min(c + 1, across)]
                    mean = (heights[r - 1][c] + heights[r + 1][c] + sides) * 0.25
                    _, _, rest, lift = rows[r][c]
                    # Cloth pulls a little taut over a hollow, no more.
                    eased[r][c] = min(
                        max(mean, rest + lift * 0.8), max(rest + 0.010, heights[r][c])
                    )
            heights = eased
        rows = [
            [Vector((plan.x, plan.y, z)) for (plan, _, _, _), z in zip(row, line)]
            for row, line in zip(rows, heights)
        ]
        made = [[mesh.verts.new(p) for p in row] for row in rows]
        faces = []
        for r in range(along):
            for c in range(across):
                face = mesh.faces.new(
                    (made[r][c], made[r][c + 1], made[r + 1][c + 1], made[r + 1][c])
                )
                face.normal_update()
                faces.append(face)
        if faces[len(faces) // 2].normal.z < 0.0:
            bmesh.ops.reverse_faces(mesh, faces=faces)
        for row in made:
            for vert in row:
                for name, weight in skin.at(vert.co):
                    group = obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)
                    vert[weights][group.index] = weight
        for face in faces:
            face.material_index = slot
            face.smooth = True
            for loop in face.loops:
                loop[layer].uv = (loop.vert.co.x, loop.vert.co.y)
    mesh.to_mesh(data)
    mesh.free()


def shirt_front(name, collar, coat):
    """A starched front carried up behind its collar, over whatever skin shows inside the coat."""
    obj = there(name)
    body = there("Body")
    outer = tree_of(coat)
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    layer = mesh.loops.layers.uv.active or mesh.loops.layers.uv.verify()
    weights = mesh.verts.layers.deform.verify()
    skin_slots = {i for i, m in enumerate(body.data.materials) if m.name == "Skin"}
    made = {}

    def hidden(vertex):
        return (
            outer.ray_cast(vertex.co + vertex.normal * 0.0005, vertex.normal, 0.035)[0] is not None
        )

    bare = {
        index
        for polygon in body.data.polygons
        if polygon.material_index in skin_slots and 1.30 < polygon.center.z < 1.52
        for index in polygon.vertices
        if not hidden(body.data.vertices[index])
    }
    for polygon in body.data.polygons:
        if polygon.material_index not in skin_slots or not bare & set(polygon.vertices):
            continue
        keep = True
        for index in polygon.vertices:
            at = body.data.vertices[index].co
            out = (at - neck_axis(at.z)).to_2d().length
            front = 0.5 + 0.5 * -(at.y - NECK_FOOT.y) / max(out, 1e-3)
            top = 1.452 - 0.020 * front**2 + 0.016
            keep = keep and 1.33 < at.z < top and abs(at.x) < 0.13
        if not keep:
            continue
        corners = []
        for index in polygon.vertices:
            if index not in made:
                vertex = body.data.vertices[index]
                room = 0.0030
                hit = outer.ray_cast(vertex.co, vertex.normal, 0.008)
                if hit[0] is not None:
                    room = max(min(hit[3] - 0.0015, room), 0.0004)
                vert = mesh.verts.new(vertex.co + vertex.normal * room)
                for group in vertex.groups:
                    bone = body.vertex_groups[group.group].name
                    into = obj.vertex_groups.get(bone) or obj.vertex_groups.new(name=bone)
                    vert[weights][into.index] = group.weight
                made[index] = vert
            corners.append(made[index])
        face = mesh.faces.new(corners)
        face.smooth = True
        for loop in face.loops:
            loop[layer].uv = (loop.vert.co.x, loop.vert.co.z)
    mesh.to_mesh(obj.data)
    mesh.free()
    print("rework: %s carried up behind %s, %d corners" % (name, collar, len(made)))


def tie(name, rig, silk, front, collar, waist, low):
    """A four-in-hand: a wrapped knot in the collar's opening and its blade out from under it."""
    laid = tree_of(front, "Body")
    band = tree_of(front, collar, "Body")
    vest = tree_of(waist)
    mesh = bmesh.new()
    layer = mesh.loops.layers.uv.verify()
    middle_z = 1.437
    out = []
    for x in (-0.012, 0.0, 0.012):
        for z in (middle_z - 0.012, middle_z, middle_z + 0.012):
            hit = band.ray_cast(Vector((x, -0.4, z)), -AHEAD, 0.5)
            if hit[0] is not None:
                out.append(hit[0].y)
    face_y = min(out)
    # The knot: rings from its top down, each a rounded slab: height, half width, depth, lean.
    around = 16
    rings = []
    for rise, half, deep in (
        (0.0160, 0.0095, 0.0035),
        (0.0150, 0.0135, 0.0065),
        (0.0105, 0.0148, 0.0085),
        (0.0020, 0.0135, 0.0095),
        (-0.0070, 0.0112, 0.0088),
        (-0.0130, 0.0095, 0.0070),
        (-0.0150, 0.0080, 0.0045),
    ):
        ring = []
        for step in range(around):
            turn = 2.0 * math.pi * step / around
            c, s = math.cos(turn), math.sin(turn)
            x = half * math.copysign(abs(c) ** 0.72, c)
            y = deep * math.copysign(abs(s) ** 0.72, s)
            ring.append(mesh.verts.new((x, face_y - 0.0035 - y, middle_z + rise + 0.0012 * c)))
        rings.append(ring)
    rings_joined(mesh, rings)
    mesh.faces.new(rings[0])
    mesh.faces.new(rings[-1])
    # The blade: narrow and dimpled where it leaves the knot, folded over its lining.
    columns = (-1.0, -0.93, -0.55, 0.0, 0.55, 0.93, 1.0)
    rows = []
    count = 22
    top = middle_z - 0.009
    for row in range(count + 1):
        z = top + (low - top) * row / count
        down = top - z
        half = (
            0.0092 + 0.0070 * smoothstep(0.0, 0.035, down) + 0.0075 * smoothstep(0.03, 0.17, down)
        )
        dimple = 0.0030 * math.exp(-(((down - 0.012) / 0.013) ** 2))
        ys = []
        for share in (-1.0, 0.0, 1.0):
            hit = laid.ray_cast(Vector((share * half, -0.4, z)), -AHEAD, 0.5)
            ys.append(hit[0].y if hit[0] is not None else face_y)
        # Flat across: it hangs over what stands out most, and out from under the knot.
        lie = min(ys)
        lie = lie + (min(face_y - 0.0035, lie) - lie) * (1.0 - smoothstep(0.004, 0.05, down))
        line = []
        for share in columns:
            edge = abs(share) == 1.0
            proud = 0.0014 if edge else 0.0034 + 0.0018 * (1.0 - share * share)
            y = lie - proud + dimple * math.exp(-((share / 0.4) ** 2))
            line.append([share * half, y, z])
        rows.append(line)
    # Tucked in behind the waistcoat where it meets one.
    for line in rows:
        for point in line:
            hit = vest.ray_cast(Vector((point[0], -0.4, point[2])), -AHEAD, 0.5)
            if hit[0] is not None:
                point[1] = max(point[1], hit[0].y + 0.0012)
    made = [[mesh.verts.new(p) for p in line] for line in rows]
    faces = rings_joined(mesh, made, closed=False)
    bmesh.ops.recalc_face_normals(mesh, faces=mesh.faces)
    for face in faces:
        face.normal_update()
    if sum(f.normal.y for f in faces) > 0.0:
        bmesh.ops.reverse_faces(mesh, faces=faces)
    crisp(mesh, 65.0)
    for face in mesh.faces:
        for loop in face.loops:
            at = loop.vert.co
            loop[layer].uv = (at.x, at.z)
    return put(name, mesh, (silk,), rig, skin=Skin([front, "Body"]))


def inside_legs(shoes, legs):
    """A shoe's or a boot's top kept inside the trousers it goes up."""
    obj = there(shoes)
    if obj is None or there(legs) is None:
        return
    tree = tree_of(legs)
    moved = 0
    for name in (shoes, shoes + "_LOD1"):
        part = there(name)
        if part is None:
            continue
        tops = [v for v in part.data.vertices if v.co.z > 0.082]
        for side in (-1.0, 1.0):
            leg = [v for v in tops if v.co.x * side > 0.0]
            if not leg:
                continue
            axis = sum((v.co for v in leg), Vector()) / len(leg)
            for vertex in leg:
                out = Vector((vertex.co.x - axis.x, vertex.co.y - axis.y, 0.0))
                far = out.length
                if far < 1e-4:
                    continue
                out.normalize()
                start = Vector((axis.x, axis.y, vertex.co.z))
                hit = tree.ray_cast(start, out, 0.2)
                if hit[0] is not None and far > hit[3] - 0.007:
                    vertex.co = start + out * max(hit[3] - 0.007, 0.01)
                    moved += 1
    print("rework: %s drawn in under %s at %d corners" % (shoes, legs, moved))


# ---------------------------------------------------------------------------- the whole


def thinned(name, share):
    """A part's far mesh made again of the one near."""
    near = there(name)
    if near is None:
        return
    far = there(name + "_LOD1")
    if far is not None:
        bpy.data.objects.remove(far, do_unlink=True)
    obj = near.copy()
    obj.data = near.data.copy()
    obj.name = obj.data.name = name + "_LOD1"
    bpy.context.scene.collection.objects.link(obj)
    thin = obj.modifiers.new("Decimate", "DECIMATE")
    thin.ratio = share
    thin.use_collapse_triangulate = True
    obj.modifiers.move(len(obj.modifiers) - 1, 0)
    bpy.ops.object.select_all(action="DESELECT")
    obj.hide_viewport = False
    obj.hide_set(False)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_apply(modifier=thin.name)


# What is worn together, for what shows of its insides.
OUTFITS = (
    ("Body", "Hand", "HandFront", "HandBand", "Boots"),
    ("Body", "HandVested", "HandFront", "HandBand", "HandWaistcoat", "Boots"),
    ("Body", "Suit", "SuitFront", "SuitCollar", "SuitTie", "SuitWaistcoat", "SuitCuffs", "Shoes"),
    ("Body", "Jacket", "JacketFront", "JacketCollar", "JacketTie", "JacketWaistcoat")
    + ("JacketCuffs", "Shoes"),
    ("Body", "Blouse", "Skirt", "Boots"),
)
# The skirt is left as it is: the game lets its folds down as it reads it.
UNLINED = {"Body", "Boots", "Shoes", "Skirt", "HandBand", "HandFront", "SuitTie", "JacketTie"}


def rework(out):
    rig = there("Rig")
    materials = bpy.data.materials
    if there("Skirt") is None:
        head = Head()
        flat_cap(rig, head, materials["Cap"])
        bowler(rig, head, materials["Bowler"], materials["Hatband"])
        for style in ("Hair", "HairCrop", "HairSlick"):
            hair_under(style, head)
        no_old_collar(there("Hand"))
        no_old_collar(there("HandVested"))
        shirt_front_made(rig, materials["Hand.Shirt"], materials["Buttons"])
        yoke(rig, materials["Hand.Shirt"])
        strapped(there("HandWaistcoat"), rig)
        cut_under("HandVested", "HandWaistcoat")
        for name in ("Hand", "HandVested"):
            cut_under(name, "HandFront")
        shirt_front("SuitFront", "SuitCollar", "Suit")
        shirt_front("JacketFront", "JacketCollar", "Jacket")
        silk = materials["Tie"]
        tie("SuitTie", rig, silk, "SuitFront", "SuitCollar", "SuitWaistcoat", 1.27)
        tie("JacketTie", rig, silk, "JacketFront", "JacketCollar", "JacketWaistcoat", 1.28)
        inside_legs("Shoes", "Suit")
        inside_legs("Shoes", "Jacket")
        inside_legs("Boots", "Hand")
    else:
        ladys_hat(rig, materials["Hat"], materials["Ribbon"])
    garments = sorted({name for outfit in OUTFITS for name in outfit} - UNLINED)
    for name in FAR:
        if not name.startswith("Hair"):
            thinned(name, FAR[name])
    for far in ("", "_LOD1"):
        outfits = [[n + far if there(n + far) else n for n in outfit] for outfit in OUTFITS]
        for name in garments:
            if there(name + far) is not None:
                lined(name + far, [outfit for outfit in outfits if name + far in outfit])
    os.makedirs(os.path.dirname(out), exist_ok=True)
    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=out, compress=True, relative_remap=False)
    print("rework: PASS - %s" % out)


if __name__ == "__main__":
    rework(os.path.abspath(sys.argv[sys.argv.index("--") + 1]))
