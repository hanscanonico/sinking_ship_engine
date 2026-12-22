"""The iceberg she strikes and the growlers it sheds, built in Blender: exec this file in the live
Blender (it reads kit.py beside it), or run it headless, and it writes
art/models/icebergs/icebergs.blend, which tools/export_assets.py exports as
assets/models/icebergs.glb. Made anew here after the Godot game's forms (ADR 0328).

    blender -b --factory-startup -P tools/models/icebergs.py

The sea is Z = 0 and every pivot sits on it at the middle; all in the Ice finish.

berg_tabular  - a slab broken off an ice shelf: its flat top tilted, cliffs, a step calved off its end
berg_drydock  - two fins with a melted dock between them, open to the sea
berg_wedge    - one steep fin: a long slope to its back, a cliff to its front, a horn beside its peak
growler_a..c  - what they shed: a rounded lump, a tilted slab, a broken block

A berg is 10 m over the sea and 21 m under it; it faces her along -Y, its spur's blade the corners
furthest that way: an upright edge at X = 0 from 0.5 m to 5 m down, on a piece of its own that the
game draws out to her gash (IcebergPlanner). A growler is 2.4 m across, 0.6 m over the sea and 1.6 m
under. The game scales them to her and carves them finer at load (ADR 0031), its cracks, facets and
notch laid over these forms, so what is made here is the shape one knows it by from afar.
"""

import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import clear, join, mesh, move, part, save, stage, triangles  # noqa: E402

# The least angle between two faces of the ice, in degrees, that is drawn as a ledge.
LEDGE = 50.0
SPUR_TOP, SPUR_FOOT = -0.5, -5.0


def block(x0, x1, y0, y1, z0, z1, seed, cuts=14, bite=0.16, taper=0.0, lean=(0.0, 0.0)):
    """A block of ice: a box, narrower upward by a taper and leant over, its corners split off along
    planes as ice breaks."""
    rng = random.Random(seed)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=2.0)
    half = Vector(((x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2))
    middle = Vector(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))
    for vert in bm.verts:
        up = (vert.co.z + 1.0) / 2.0
        shrink = 1.0 - taper * up
        vert.co = Vector(
            (
                vert.co.x * half.x * shrink + lean[0] * up,
                vert.co.y * half.y * shrink + lean[1] * up,
                vert.co.z * half.z,
            )
        )
    for _ in range(cuts):
        way = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-0.75, 0.9)))
        way = Vector((way.x / half.x, way.y / half.y, way.z / half.z)).normalized()
        reach = max(vert.co.dot(way) for vert in bm.verts)
        least = min(vert.co.dot(way) for vert in bm.verts)
        at = way * (reach - (reach - least) * rng.uniform(0.25, 1.0) * bite)
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
        made = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=at, plane_no=way, clear_outer=True)
        rim = [item for item in made["geom_cut"] if isinstance(item, bmesh.types.BMEdge)]
        if rim:
            bmesh.ops.holes_fill(bm, edges=rim, sides=0)
    return move(bm, middle)


def modified(bm, *steps):
    """A bmesh through Blender's modifiers: (kind, settings) each."""
    data = bpy.data.meshes.new("ice")
    bm.to_mesh(data)
    bm.free()
    made = bpy.data.objects.new("ice", data)
    bpy.context.scene.collection.objects.link(made)
    for kind, settings in steps:
        step = made.modifiers.new(kind, kind)
        for name, value in settings.items():
            setattr(step, name, value)
    graph = bpy.context.evaluated_depsgraph_get()
    out = bmesh.new()
    out.from_object(made, graph)
    bpy.data.objects.remove(made)
    bpy.data.meshes.remove(data)
    return out


def fused(blocks, voxel):
    """Blocks through one another as one skin, closed, its cells a voxel across."""
    return modified(join(*blocks), ("REMESH", {"mode": "VOXEL", "voxel_size": voxel}))


def weathered(bm, size, seed, sea=True):
    """The ice worn: flutes melted down its sides under the sea, a notch the waves cut at it, bands
    and hollows over it."""
    bm.normal_update()
    away = Vector((seed * 7.31, seed * 3.17, seed * 5.03))
    moved = []
    for vert in bm.verts:
        p, n = vert.co, vert.normal
        steep = 1.0 - abs(n.z)
        around = math.atan2(p.y, p.x)
        under = min(1.0, max(0.0, -p.z / (1.6 * size)))
        round_ = Vector((4.0 * math.cos(around), 4.0 * math.sin(around), 0.05 * p.z / size))
        flute = 0.22 * steep * under * (0.5 + noise.noise(round_ + away))
        broad = 0.6 * noise.noise(p * 0.14 / size + away)
        bed = Vector((p.x * 0.05, p.y * 0.05, p.z * 0.6)) / size
        band = 0.12 * steep * (1.0 - under) * noise.noise(bed + away)
        notch = 0.22 * steep * math.exp(-(((p.z / size - 0.25) / 0.62) ** 2)) if sea else 0.0
        moved.append((vert, p + n * size * (broad + band - flute - notch)))
    for vert, place in moved:
        vert.co = place
    return bm


def fitted(bm, low, high):
    """Its box laid to one: each half of each axis scaled about the pivot, so the sea stays at 0."""
    for axis in range(3):
        least = min(vert.co[axis] for vert in bm.verts)
        most = max(vert.co[axis] for vert in bm.verts)
        for vert in bm.verts:
            at = vert.co[axis]
            vert.co[axis] = at * (high[axis] / most if at > 0.0 else low[axis] / least)
    return bm


def lighter(bm, faces):
    """Down to so many triangles, still closed."""
    count = sum(len(face.verts) - 2 for face in bm.faces)
    return modified(
        bm,
        ("TRIANGULATE", {}),
        ("DECIMATE", {"ratio": min(1.0, faces / count), "use_collapse_triangulate": True}),
    )


def spur(front, tip):
    """The spur under the sea: a keel of ice from within its front to an upright blade at X = 0."""
    bm = bmesh.new()
    rows = []
    for y, half, top, foot in (
        (front + 2.6, 1.5, -0.2, -6.6),
        (front + 0.9, 1.15, -0.35, -6.1),
        (front - 0.35, 0.62, -0.45, -5.5),
    ):
        middle = (top + foot) / 2
        rows.append(
            [
                bm.verts.new(p)
                for p in (
                    (-half * 0.55, y, top),
                    (half * 0.6, y, top),
                    (half, y, middle + 0.6),
                    (half * 0.8, y, foot + 0.7),
                    (0.0, y, foot),
                    (-half * 0.75, y, foot + 0.8),
                    (-half, y, middle + 0.4),
                )
            ]
        )
    blade = [bm.verts.new((0.0, tip, SPUR_TOP)), bm.verts.new((0.0, tip, SPUR_FOOT))]
    for near, far in zip(rows, rows[1:]):
        for k in range(7):
            after = (k + 1) % 7
            bm.faces.new((near[k], near[after], far[after], far[k]))
    bm.faces.new(rows[0])
    last, (top, foot) = rows[-1], blade
    for a, b in ((0, 1), (1, 2), (6, 0)):
        bm.faces.new((last[a], last[b], top))
    bm.faces.new((last[2], last[3], foot))
    bm.faces.new((last[2], foot, top))
    bm.faces.new((last[3], last[4], foot))
    bm.faces.new((last[4], last[5], foot))
    bm.faces.new((last[5], last[6], foot))
    bm.faces.new((last[6], top, foot))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    return bm


def berg(name, at, blocks, low, high, seed, tip):
    """A berg of its blocks: fused, worn, laid to its box, lightened, its spur let into its front."""
    owner = part(name, at)
    ice = weathered(fused(blocks, 0.3), 1.0, seed)
    ice = modified(ice, ("SMOOTH", {"factor": 0.5, "iterations": 5}))
    # Short of its box by what laying it out moves again: its front over the sea to `low`.
    ice = lighter(fitted(ice, low, high), 4200)
    front = min(vert.co.y for vert in ice.verts if vert.co.z >= 0.0)
    for vert in ice.verts:
        if vert.co.z < 0.0:
            vert.co.y = max(vert.co.y, front + 0.1)
        elif front < low[1]:
            vert.co.y = max(vert.co.y, low[1])
    fitted(
        ice,
        (low[0], min(v.co.y for v in ice.verts), low[2]),
        (high[0], max(v.co.y for v in ice.verts), high[2]),
    )
    mesh(owner, "Ice", join(ice, spur(max(front, low[1]), tip)), LEDGE)
    return owner


def berg_tabular(at):
    """A slab off an ice shelf, lying a little by its head; a step calved off one end, a gully down
    its front, a stack stood off its back."""
    blocks = [
        block(-8.0, 5.4, -5.3, 5.0, -5.0, 8.9, 21, 14, 0.12, 0.05, (0.2, 0.2)),
        block(-7.4, 0.6, -4.4, 4.6, 3.0, 10.0, 22, 10, 0.12, 0.08, (0.3, 0.1)),
        block(2.8, 8.1, -4.6, 4.2, -5.0, 5.2, 23, 12, 0.16, 0.1),
        block(4.9, 7.5, -0.6, 4.0, 3.0, 7.4, 24, 10, 0.2, 0.25, (0.2, 0.2)),
        block(-7.7, 7.8, -4.3, 5.6, -13.0, -0.6, 25, 16, 0.1, 0.02),
        block(-5.6, 5.6, -3.2, 4.4, -21.0, -4.0, 26, 16, 0.14, -0.3, (0.3, 0.2)),
    ]
    return berg("berg_tabular", at, blocks, (-8.2, -5.35, -21.0), (8.2, 5.67, 10.0), 1, -6.85)


def berg_drydock(at):
    """Two fins, the higher raked back to its peak, either side of a dock melted down to the sea."""
    blocks = [
        block(-7.2, -2.2, -4.2, 4.0, -5.0, 10.0, 31, 12, 0.18, 0.36, (-0.2, 1.2)),
        block(-6.4, -3.2, -1.4, 3.8, 1.0, 8.4, 32, 8, 0.18, 0.34, (0.3, -0.8)),
        block(1.8, 7.0, -3.8, 4.3, -5.0, 7.6, 33, 12, 0.18, 0.32, (0.5, -0.9)),
        block(-4.6, 4.2, -4.1, 3.9, -5.0, 1.1, 34, 14, 0.12, 0.05),
        block(-2.4, 3.6, 1.0, 4.2, -4.0, 2.6, 35, 10, 0.16, 0.3),
        block(-7.1, 7.1, -3.5, 4.3, -12.5, -0.5, 36, 16, 0.1, 0.02),
        block(-5.0, 5.2, -2.7, 3.6, -21.0, -4.0, 37, 16, 0.14, -0.34, (0.4, 0.1)),
    ]
    return berg("berg_drydock", at, blocks, (-7.4, -4.44, -21.0), (7.4, 4.56, 10.0), 2, -5.94)


def berg_wedge(at):
    """One steep fin: its cliff to her, a long slope behind it, a horn beside its peak, a foot awash."""
    blocks = [
        block(-5.4, 3.9, -4.3, 3.8, -5.0, 10.0, 41, 12, 0.16, 0.56, (1.3, 0.9)),
        block(-0.8, 5.4, -3.6, 4.0, -5.0, 7.0, 42, 12, 0.18, 0.44, (-0.4, 0.6)),
        block(-6.2, -1.4, -3.6, 3.9, -5.0, 4.4, 43, 12, 0.18, 0.36, (0.9, 0.4)),
        block(2.8, 6.1, -2.6, 3.2, -5.0, 2.2, 44, 10, 0.18, 0.3),
        block(-5.9, 5.9, -3.4, 4.1, -12.0, -0.5, 45, 16, 0.1, 0.02),
        block(-3.6, 4.2, -2.6, 3.6, -21.0, -4.0, 46, 16, 0.14, -0.36, (0.3, 0.2)),
    ]
    return berg("berg_wedge", at, blocks, (-6.3, -4.39, -21.0), (6.3, 4.47, 10.0), 3, -5.89)


def growler(name, at, blocks, deep, seed):
    """A growler of its blocks: fused, washed round by the swell, 2.4 m across."""
    owner = part(name, at)
    ice = modified(
        weathered(fused(blocks, 0.045), 0.16, seed, sea=False),
        ("SMOOTH", {"factor": 0.5, "iterations": 14}),
    )
    ice = lighter(fitted(ice, (-1.2, -deep, -1.6), (1.2, deep, 0.6)), 900)
    mesh(owner, "Ice", fitted(ice, (-1.2, -deep, -1.6), (1.2, deep, 0.6)), LEDGE)
    return owner


def growler_a(at):
    """A lump rounded by the waves, a hollow worn in its back."""
    blocks = [
        block(-1.1, 0.9, -0.8, 0.8, -1.0, 0.45, 51, 18, 0.24, 0.15),
        block(-0.2, 1.2, -0.7, 0.6, -0.8, 0.6, 52, 14, 0.26, 0.3),
        block(-0.8, 0.8, -0.6, 0.7, -1.6, -0.5, 53, 16, 0.3, -0.4),
    ]
    return growler("growler_a", at, blocks, 0.89, 4)


def growler_b(at):
    """A slab tilted up on its edge, its other end awash."""
    slab_ = block(-1.25, 1.1, -0.95, 0.95, -0.4, 0.35, 61, 16, 0.2, 0.1)
    blocks = [
        move(slab_, matrix=Matrix.Rotation(math.radians(-17.0), 4, "Y")),
        block(-0.7, 0.9, -0.8, 0.9, -1.6, 0.1, 62, 18, 0.26, -0.3),
        block(0.3, 1.1, -0.5, 0.5, -0.4, 0.6, 63, 12, 0.24, 0.3),
    ]
    return growler("growler_b", at, blocks, 1.1, 5)


def growler_c(at):
    """A broken block with its corner up, a shelf round its foot."""
    corner = block(-0.65, 0.65, -0.65, 0.65, -0.8, 0.5, 71, 10, 0.14)
    blocks = [
        move(
            corner,
            matrix=Matrix.Translation((-0.15, 0.0, -0.1))
            @ Matrix.Rotation(math.radians(24.0), 4, "X")
            @ Matrix.Rotation(math.radians(19.0), 4, "Y"),
        ),
        block(-1.2, 1.2, -0.85, 0.85, -0.75, 0.12, 72, 16, 0.22, 0.2),
        block(-0.8, 0.9, -0.6, 0.7, -1.6, -0.4, 73, 16, 0.28, -0.35),
    ]
    return growler("growler_c", at, blocks, 0.92, 6)


clear()
stage()
places = (
    (berg_tabular, (0.0, 0.0, 0.0)),
    (berg_drydock, (25.0, 0.0, 0.0)),
    (berg_wedge, (50.0, 0.0, 0.0)),
    (growler_a, (0.0, 20.0, 0.0)),
    (growler_b, (4.0, 20.0, 0.0)),
    (growler_c, (8.0, 20.0, 0.0)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("icebergs")
