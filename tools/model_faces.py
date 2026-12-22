"""Models' faces that look the wrong way, which the game draws nothing of, or that lie on one another
(ADR 0328).

    blender -b --factory-startup -P tools/model_faces.py -- assets/models/doors.glb [GLB...]

Rays are cast at every part from in front of it (-Y in Blender), and the first face each meets must
look back along it: from above, as it is looked down on; from below at one that hangs or stands off
its pivot; and from a low eye at what stands higher than that. Named with how much of it is seen
through, by finish and at what place; exit 1 on any not in HOLLOW: rings and pipes open at their
ends, where another part is. A face laid on another is named too: the wear's bake finds each shut in
by the other and paints both black.
"""

import random
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

RAYS = 6000
# Metres over the floor of the lowest eye that looks up at a tall part: a body sat down.
EYE = 0.9
# A stray ray between two pieces that cross is no fault.
LEAST = 0.004
# Metres under which two faces lie on one another, and the share of a part's rays that may meet such.
LAID, LAID_LEAST = 0.0004, 0.006
HOLLOW = {
    "aux_machine",
    "condenser",
    "gooseneck_band",
    "mast_crosstree",
    "mast_top",
    "pipe_flange",
    "plummer_block",
    "pool_water",
    "shaft_coupling",
    "steam_clip",
    "steam_flange",
    "steam_pipe",
    "steam_valve",
}


def parts_of(path):
    """Each part of a model file: its vertices about its pivot, its faces, each face's finish."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    parts = {}
    for made in bpy.context.scene.objects:
        if made.type != "MESH":
            continue
        name, _, finish = made.name.partition(".")
        verts, faces, finishes = parts.setdefault(name, ([], [], []))
        pivot = made.parent.matrix_world.translation if made.parent else Vector()
        first = len(verts)
        verts += [made.matrix_world @ vert.co - pivot for vert in made.data.vertices]
        faces += [[first + index for index in face.vertices] for face in made.data.polygons]
        finishes += [finish] * len(made.data.polygons)
    return parts


def seen_through(verts, faces, finishes):
    """The share of rays that meet a face's back first, and that meet two faces in one place; for
    each, one place of it to a finish."""
    tree = BVHTree.FromPolygons(verts, faces, epsilon=0.0)
    low = Vector([min(vert[axis] for vert in verts) for axis in range(3)])
    high = Vector([max(vert[axis] for vert in verts) for axis in range(3)])
    reach, chance = (high - low).length * 1.5, random.Random(3)
    met, backs, places, laid, laid_at = 0, 0, {}, 0, {}
    hung = high.z < 0.002 and low.z < -0.03
    stands = low.z > -0.03
    for count in range(RAYS):
        aimed = Vector([chance.uniform(low[axis], high[axis]) for axis in range(3)])
        up = not hung and (not stands or high.z > EYE) and count % 2
        if up and stands:
            aimed.z = chance.uniform(EYE, high.z)
            beside = Vector(
                (chance.uniform(low.x - 2.0, high.x + 2.0), low.y - chance.uniform(0.2, 2.0), EYE)
            )
            way = beside - aimed
            far = way.length
        else:
            way = Vector(
                (chance.uniform(-1.0, 1.0), chance.uniform(-1.0, -0.15), chance.uniform(0.0, 1.0))
            )
            if hung or up:
                way.z = -way.z
            far = reach
        way.normalize()
        place, normal, index, _ = tree.ray_cast(aimed + way * far, -way)
        if place is None:
            continue
        met += 1
        if normal.dot(way) < -0.02:
            backs += 1
            places.setdefault(finishes[index], tuple(round(value, 3) for value in place))
            continue
        for near, other, at, _ in tree.find_nearest_range(place, LAID):
            apart = near - place
            if at != index and other.dot(normal) > 0.9999 and apart.cross(normal).length < 1e-6:
                laid += 1
                laid_at.setdefault(finishes[index], tuple(round(value, 3) for value in place))
                break
    return backs / max(met, 1), places, laid / max(met, 1), laid_at


def main():
    wrong = 0
    for path in sys.argv[sys.argv.index("--") + 1 :]:
        parts = parts_of(path)
        for name, part in sorted(parts.items()):
            share, places, laid, laid_at = seen_through(*part)
            if share > LEAST and name not in HOLLOW:
                wrong += 1
                print(f"faces: {path}: {name} {100 * share:.1f}% seen through, {places}")
            if laid > LAID_LEAST:
                wrong += 1
                print(f"faces: {path}: {name} {100 * laid:.1f}% laid on another, {laid_at}")
        print(f"faces: {path}: {len(parts)} parts looked at")
    print("faces: " + (f"FAIL - {wrong} parts" if wrong else "PASS"))
    sys.exit(1 if wrong else 0)


main()
