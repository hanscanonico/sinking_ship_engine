"""What the model scripts of tools/models share: run inside Blender (4.5), never on its own.

Carried over from the Unity repo's tools/models/kit.py (read there, never edited from here), for
the models made in this repo (art/models/NAME/NAME.blend, built by tools/models/NAME.py).

A model is a .blend of parts. A part is an Empty named for it, standing anywhere in the
file, and under it one mesh object per finish, named PART.FINISH (door_leaf.Iron): the
Empty is the part's pivot, the game's place for it. tools/export_gltf.py writes every
mesh, in its part's space, to the GLB the game reads, and the client draws a part by its
name in the finish its name ends on. Metres, Z up; a part that stands on a wall has the
wall's face as its plane Y = 0 and stands out of it toward -Y, one hung from a deckhead
has the deckhead as Z = 0 and hangs toward -Z.
"""

import math
import os

import bmesh
import bpy
from mathutils import Matrix, Vector

# The finishes a part may be drawn in, and what each looks like in Blender: a stand-in for
# the game's material of that name (Assets/Game/Editor/SceneAuthoring.cs), to judge form by.
FINISHES = {
    "Iron": dict(color=(0.03, 0.03, 0.035), metallic=0.0, roughness=0.45),
    "White": dict(color=(0.80, 0.79, 0.75), metallic=0.0, roughness=0.4),
    "Brass": dict(color=(0.78, 0.56, 0.22), metallic=1.0, roughness=0.3),
    "Glass": dict(color=(0.9, 0.95, 0.93), metallic=0.0, roughness=0.03, transmission=1.0),
    "Opal": dict(color=(0.92, 0.90, 0.84), metallic=0.0, roughness=0.25),
    "Glow": dict(color=(1.0, 0.75, 0.4), metallic=0.0, roughness=0.3, emission=4.0),
    "Wood": dict(color=(0.23, 0.10, 0.045), metallic=0.0, roughness=0.35),
    "Oak": dict(color=(0.32, 0.205, 0.11), metallic=0.0, roughness=0.4),
    "Tread": dict(color=(0.42, 0.30, 0.18), metallic=0.0, roughness=0.7),
    "Dark": dict(color=(0.01, 0.012, 0.015), metallic=0.0, roughness=0.05),
    "Plate": dict(color=(0.09, 0.09, 0.10), metallic=0.6, roughness=0.5),
    "Canvas": dict(color=(0.62, 0.58, 0.48), metallic=0.0, roughness=0.85),
    "Ice": dict(color=(0.78, 0.86, 0.92), metallic=0.0, roughness=0.35),
    "Linen": dict(color=(0.86, 0.85, 0.81), metallic=0.0, roughness=0.8),
    "Baize": dict(color=(0.05, 0.20, 0.09), metallic=0.0, roughness=0.95),
    "Upholstery": dict(color=(0.32, 0.05, 0.06), metallic=0.0, roughness=0.75),
    "Leather": dict(color=(0.17, 0.08, 0.04), metallic=0.0, roughness=0.45),
    "Bore": dict(color=(0.004, 0.004, 0.005), metallic=0.0, roughness=0.9),
    "Shard": dict(color=(0.62, 0.78, 0.72), metallic=0.0, roughness=0.04, transmission=0.6),
    "Bright": dict(color=(0.62, 0.62, 0.63), metallic=1.0, roughness=0.2),
    "Coal": dict(color=(0.02, 0.02, 0.022), metallic=0.0, roughness=0.55),
    "Fire": dict(color=(1.0, 0.42, 0.08), metallic=0.0, roughness=0.9, emission=8.0),
    "Signal": dict(color=(0.45, 0.04, 0.03), metallic=0.0, roughness=0.4),
    "Lane": dict(color=(0.75, 0.55, 0.05), metallic=0.0, roughness=0.6),
    "Mirror": dict(color=(0.9, 0.9, 0.88), metallic=1.0, roughness=0.02),
    "Serge": dict(color=(0.05, 0.07, 0.14), metallic=0.0, roughness=0.9),
    "Letters": dict(color=(0.035, 0.04, 0.06), metallic=0.0, roughness=0.45),
    "Faience": dict(color=(0.12, 0.25, 0.45), metallic=0.0, roughness=0.1),
    "Celadon": dict(color=(0.14, 0.36, 0.28), metallic=0.0, roughness=0.1),
    "Painting": dict(color=(0.3, 0.28, 0.24), metallic=0.0, roughness=0.8),
    "Tapestry": dict(color=(0.33, 0.33, 0.27), metallic=0.0, roughness=0.95),
    "Silver": dict(color=(0.9, 0.87, 0.81), metallic=0.55, roughness=0.3),
    "Hemp": dict(color=(0.32, 0.19, 0.08), metallic=0.0, roughness=0.9),
    "Clear": dict(color=(0.9, 0.95, 0.93), metallic=0.0, roughness=0.03, transmission=1.0),
    "Lino": dict(color=(0.66, 0.6, 0.48), metallic=0.0, roughness=0.45),
    "Bronze": dict(color=(0.16, 0.10, 0.055), metallic=0.9, roughness=0.4),
    "Varnish": dict(color=(0.45, 0.20, 0.07), metallic=0.0, roughness=0.3),
    "Brocade": dict(color=(0.62, 0.55, 0.40), metallic=0.0, roughness=0.8),
    "PaleGlass": dict(color=(0.85, 0.80, 0.62), metallic=0.0, roughness=0.3, emission=1.0),
    "AmberGlass": dict(color=(0.85, 0.42, 0.08), metallic=0.0, roughness=0.3, emission=0.8),
    "SeaGlass": dict(color=(0.10, 0.38, 0.45), metallic=0.0, roughness=0.3, emission=0.8),
    "RoseSilk": dict(color=(0.80, 0.42, 0.34), metallic=0.0, roughness=0.8, emission=0.5),
}


def clear():
    """An empty file without unloading the add-ons (never read_factory_settings)."""
    if bpy.context.object and bpy.context.object.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    for block in (
        bpy.data.meshes,
        bpy.data.materials,
        bpy.data.lights,
        bpy.data.cameras,
        bpy.data.curves,
    ):
        for item in list(block):
            block.remove(item)


def finish(name):
    made = bpy.data.materials.get(name)
    if made is not None:
        return made
    look = FINISHES[name]
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    shader = next(node for node in made.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*look["color"], 1.0)
    shader.inputs["Metallic"].default_value = look["metallic"]
    shader.inputs["Roughness"].default_value = look["roughness"]
    if "transmission" in look:
        shader.inputs["Transmission Weight"].default_value = look["transmission"]
    if "emission" in look:
        shader.inputs["Emission Color"].default_value = (*look["color"], 1.0)
        shader.inputs["Emission Strength"].default_value = look["emission"]
    made.diffuse_color = (*look["color"], 1.0)
    return made


def part(name, at=(0.0, 0.0, 0.0)):
    """A part's pivot: an Empty its meshes hang under."""
    made = bpy.data.objects.new(name, None)
    made.empty_display_size = 0.05
    made.location = at
    bpy.context.scene.collection.objects.link(made)
    return made


# The way a wood's figure runs in its texture set (joinery up its picture, hold_planks across it):
# each timber is laid out with it along its length.
GRAIN = {"Wood": "v", "Oak": "v", "Tread": "u"}
# How wide a board is in the hold_planks picture at its size, metres: a timber is laid inside one.
BOARD = 0.9 / 13.0


def mesh(owner, finish_name, bm, sharp_deg=50.0, uv=True, inward=False):
    """A bmesh as the mesh of a part in a finish: smooth but across edges sharper than sharp_deg,
    its normals weighed by its faces' areas (an eased edge is shaded round and the flats beside it
    flat), laid out in metres, a wood's grain along each timber (uv=False keeps the layout its
    pieces were given). Its faces are turned to face out of it, or into it when inward: the
    inside of a pipe or a cowl, seen from within."""
    timbers = islands(bm)
    for faces in timbers:
        verts = list({vert for face in faces for vert in face.verts})
        bmesh.ops.remove_doubles(bm, verts=verts, dist=0.00002)
    known = bm.faces.layers.int.get(FACED)
    bmesh.ops.recalc_face_normals(
        bm, faces=[face for face in bm.faces if known is None or not face[known]]
    )
    outward(bm)
    if inward:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    limit = math.radians(sharp_deg)
    for face in bm.faces:
        face.smooth = True
    for edge in bm.edges:
        if len(edge.link_faces) == 2:
            edge.smooth = edge.calc_face_angle(0.0) < limit
    if uv and finish_name in GRAIN:
        grain_uv(bm, GRAIN[finish_name])
    elif uv:
        box_uv(bm)
    data = bpy.data.meshes.new(owner.name + "." + finish_name)
    bm.to_mesh(data)
    bm.free()
    data.materials.append(finish(finish_name))
    made = bpy.data.objects.new(owner.name + "." + finish_name, data)
    bpy.context.scene.collection.objects.link(made)
    made.parent = owner
    weigh = made.modifiers.new("weighed normals", "WEIGHTED_NORMAL")
    weigh.mode = "FACE_AREA_WITH_ANGLE"
    weigh.weight = 60
    weigh.keep_sharp = True
    return made


def outward(bm):
    """Every closed piece of a bmesh turned to face out: Blender's guess turns some of them in."""
    for piece in islands(bm):
        if any(len(edge.link_faces) != 2 for face in piece for edge in face.edges):
            continue
        middle = sum((face.calc_center_median() for face in piece), Vector()) / len(piece)
        inside = sum(
            (face.verts[0].co - middle).dot(
                (one.co - face.verts[0].co).cross(two.co - face.verts[0].co)
            )
            for face in piece
            for one, two in zip(face.verts[1:-1], face.verts[2:])
        )
        if inside < 0.0:
            bmesh.ops.reverse_faces(bm, faces=piece)


# The faces of an open surface whose outside its maker knows: Blender's own guess is wrong for a dish.
FACED = "faced"


def faced(bm, out):
    """An open surface turned to face the way out(a face) looks, taken over all of it, and kept so."""
    bm.normal_update()
    if sum(face.normal.dot(Vector(out(face))) * face.calc_area() for face in bm.faces) < 0.0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    known = bm.faces.layers.int.get(FACED) or bm.faces.layers.int.new(FACED)
    for face in bm.faces:
        face[known] = 1
    return bm


# The faces a timber set at a slant was laid out on before it was turned.
LAID = "laid"


def timber(bm, finish_name="Wood", length=None):
    """A timber laid out along its grain where it lies, before it is turned to stand at a slant; its
    length the axis given (0 X, 1 Y, 2 Z), or its longest."""
    grain_uv(bm, GRAIN[finish_name], length)
    laid = bm.faces.layers.int.get(LAID) or bm.faces.layers.int.new(LAID)
    for face in bm.faces:
        face[laid] = 1
    return bm


def islands(bm):
    """The faces of a bmesh in the pieces they are joined in, in their order."""
    bm.faces.ensure_lookup_table()
    seen, found = set(), []
    for face in bm.faces:
        if face in seen:
            continue
        seen.add(face)
        reach, piece = [face], []
        while reach:
            at = reach.pop()
            piece.append(at)
            for vert in at.verts:
                for beside in vert.link_faces:
                    if beside not in seen:
                        seen.add(beside)
                        reach.append(beside)
        found.append(piece)
    return found


def grain_uv(bm, along, lies=None):
    """Every timber laid out a metre to a unit with its grain along its length, each from a place of
    its own in the picture, so no two boards side by side show one figure."""
    bm.normal_update()
    layer = bm.loops.layers.uv.verify()
    laid = bm.faces.layers.int.get(LAID)
    for index, faces in enumerate(islands(bm)):
        if laid is not None and faces[0][laid]:
            continue
        corners = [vert.co for face in faces for vert in face.verts]
        low = [min(corner[axis] for corner in corners) for axis in range(3)]
        high = [max(corner[axis] for corner in corners) for axis in range(3)]
        size = [high[axis] - low[axis] for axis in range(3)]
        length = lies if lies is not None else max(range(3), key=lambda axis: size[axis])
        shift = (index * 0.6180339887) % 1.0
        for face in faces:
            normal = face.normal
            looks = max(range(3), key=lambda axis: abs(normal[axis]))
            a, b = ((1, 2), (0, 2), (0, 1))[looks]
            run, over = (
                (a, b) if (length == a or (looks == length and size[a] > size[b])) else (b, a)
            )
            squeeze, start = 1.0, shift
            if along == "u" and size[over] < 2.0 * BOARD:
                # A board narrow enough is one board of the picture, not the seam of two.
                squeeze = min(1.0, 0.86 * BOARD / max(size[over], 1e-6))
                start = (int(shift * 13) + 0.5) * BOARD
            for loop in face.loops:
                lengthwise = loop.vert.co[run] + shift
                across = (loop.vert.co[over] - (low[over] + high[over]) / 2) * squeeze + start
                loop[layer].uv = (lengthwise, across) if along == "u" else (across, lengthwise)
    return bm


def box_uv(bm, across=False):
    """Every face laid out along the two axes it lies nearest, a metre to a unit; across turns the
    layout a quarter, for a piece whose grain runs level."""
    bm.normal_update()
    layer = bm.loops.layers.uv.verify()
    for face in bm.faces:
        normal = face.normal
        axis = max(range(3), key=lambda index: abs(normal[index]))
        a, b = ((1, 2), (0, 2), (0, 1))[axis]
        for loop in face.loops:
            loop[layer].uv = (
                (loop.vert.co[b], loop.vert.co[a]) if across else (loop.vert.co[a], loop.vert.co[b])
            )
    return bm


def band(inner, outer, low, high, closed=False):
    """A solid between two lines of as many (x, z) points, from a depth to another along Y: a frame
    round an opening, a lip along its edge."""
    bm = bmesh.new()
    count = len(inner)
    rows = []
    for line in (inner, outer):
        for depth in (low, high):
            rows.append([bm.verts.new((x, depth, z)) for x, z in line])
    inner_low, inner_high, outer_low, outer_high = rows
    spans = count if closed else count - 1
    for index in range(spans):
        after = (index + 1) % count
        for first, second in (
            (inner_low, outer_low),
            (outer_high, inner_high),
            (outer_low, outer_high),
            (inner_high, inner_low),
        ):
            bm.faces.new((first[index], first[after], second[after], second[index]))
    if not closed:
        bm.faces.new((inner_low[0], outer_low[0], outer_high[0], inner_high[0]))
        bm.faces.new((inner_low[-1], inner_high[-1], outer_high[-1], outer_low[-1]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def rounded(x0, z0, x1, z1, radius, steps=6):
    """The outline of a rectangle with rounded corners, as (x, z) points, counter-clockwise from its foot."""
    points = []
    for cx, cz, start in (
        (x1 - radius, z0 + radius, -90),
        (x1 - radius, z1 - radius, 0),
        (x0 + radius, z1 - radius, 90),
        (x0 + radius, z0 + radius, 180),
    ):
        for step in range(steps + 1):
            angle = math.radians(start + 90 * step / steps)
            points.append((cx + radius * math.cos(angle), cz + radius * math.sin(angle)))
    return points


def rivet(at, radius=0.009, axis="-Y"):
    """A rivet's head: a low dome standing out of a face."""
    bm = lathe([(radius, 0.0), (radius * 0.8, radius * 0.4), (0.0, radius * 0.58)], 6, axis)
    return move(bm, at)


def lathe(profile, segments=32, axis="Z"):
    """A profile of (radius, height) turned about an axis; a radius of 0 closes it to a point."""
    bm = bmesh.new()
    rings = []
    for radius, height in profile:
        if radius <= 1e-9:
            rings.append([bm.verts.new((0.0, 0.0, height))])
        else:
            rings.append(
                [
                    bm.verts.new(
                        (
                            radius * math.cos(2 * math.pi * step / segments),
                            radius * math.sin(2 * math.pi * step / segments),
                            height,
                        )
                    )
                    for step in range(segments)
                ]
            )
    for lower, upper in zip(rings, rings[1:]):
        for step in range(segments):
            after = (step + 1) % segments
            if len(lower) == 1 and len(upper) == 1:
                continue
            if len(lower) == 1:
                bm.faces.new((lower[0], upper[after], upper[step]))
            elif len(upper) == 1:
                bm.faces.new((lower[step], lower[after], upper[0]))
            else:
                bm.faces.new((lower[step], lower[after], upper[after], upper[step]))
    ends = [profile[0], profile[-1]]
    if ends[0] != ends[1] and max(radius for radius, _ in ends) > 1e-9:
        # Open: a dish or a disc looks up its axis, anything else away from it.
        across, rise = ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]
        ring = [*profile, (0.0, ends[1][1]), (0.0, ends[0][1])]
        area = sum(a * d - c * b for (a, b), (c, d) in zip(ring, ring[1:] + ring[:1]))
        known = bm.faces.layers.int.new(FACED)
        for face in bm.faces:
            face[known] = 1
        steps = [b[0] - a[0] for a, b in zip(profile, profile[1:])]
        dish = min(steps) >= 0.0 or max(steps) <= 0.0
        if across > 0.0 if dish and abs(across) > 2.0 * abs(rise) else area < 0.0:
            bmesh.ops.reverse_faces(bm, faces=bm.faces)
    turn(bm, axis)
    return bm


def turn(bm, axis):
    """A form made along Z laid along another axis: X, -X, Y, -Y, -Z."""
    turns = {
        "Z": Matrix.Identity(4),
        "-Z": Matrix.Rotation(math.pi, 4, "X"),
        "X": Matrix.Rotation(math.pi / 2, 4, "Y"),
        "-X": Matrix.Rotation(-math.pi / 2, 4, "Y"),
        "Y": Matrix.Rotation(-math.pi / 2, 4, "X"),
        "-Y": Matrix.Rotation(math.pi / 2, 4, "X"),
    }
    bmesh.ops.transform(bm, matrix=turns[axis], verts=bm.verts)


def move(bm, by=(0.0, 0.0, 0.0), matrix=None):
    turned_to = matrix if matrix is not None else Matrix.Translation(by)
    bmesh.ops.transform(bm, matrix=turned_to, verts=bm.verts)
    if turned_to.determinant() < 0.0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    return bm


def tube(points, radius, sides=8, closed=False, caps=True):
    """A round bar along a line of points, its section carried along without twisting."""
    points = [Vector(point) for point in points]
    count = len(points)
    tangents = []
    for index in range(count):
        before = points[(index - 1) % count] if (closed or index > 0) else points[index]
        after = points[(index + 1) % count] if (closed or index < count - 1) else points[index]
        tangents.append((after - before).normalized())
    normal = tangents[0].orthogonal().normalized()
    bm = bmesh.new()
    rings = []
    for index in range(count):
        tangent = tangents[index]
        normal = (normal - tangent * normal.dot(tangent)).normalized()
        other = tangent.cross(normal)
        rings.append(
            [
                bm.verts.new(
                    points[index]
                    + radius
                    * (
                        math.cos(2 * math.pi * side / sides) * normal
                        + math.sin(2 * math.pi * side / sides) * other
                    )
                )
                for side in range(sides)
            ]
        )
    spans = count if closed else count - 1
    for index in range(spans):
        lower, upper = rings[index], rings[(index + 1) % count]
        shift = 0
        if closed and index == count - 1:
            # The section comes round turned: join each corner to the nearest of the first ring.
            shift = min(range(sides), key=lambda turn_: (lower[0].co - upper[turn_].co).length)
        for side in range(sides):
            after = (side + 1) % sides
            bm.faces.new(
                (
                    lower[side],
                    lower[after],
                    upper[(after + shift) % sides],
                    upper[(side + shift) % sides],
                )
            )
    if caps and not closed:
        bm.faces.new(reversed(rings[0]))
        bm.faces.new(rings[-1])
    elif not closed:
        faced(bm, lambda face: from_axis(face, points))
    return bm


def from_axis(face, points):
    """The way from the nearest of a line's points to a face about it."""
    middle = face.calc_center_median()
    return middle - min(points, key=lambda point: (point - middle).length_squared)


def box(size, centre=(0.0, 0.0, 0.0), bevel=0.0, segments=2):
    """A box, its edges eased by a bevel."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=size, verts=bm.verts)
    if bevel > 0.0:
        bmesh.ops.bevel(
            bm, geom=bm.edges[:], offset=bevel, segments=segments, profile=0.5, affect="EDGES"
        )
    bmesh.ops.translate(bm, vec=centre, verts=bm.verts)
    return bm


def slab(x0, x1, y0, y1, z0, z1, bevel=0.003, segments=1):
    """A box between two corners, its edges eased."""
    x0, x1 = min(x0, x1), max(x0, x1)
    y0, y1 = min(y0, y1), max(y0, y1)
    z0, z1 = min(z0, z1), max(z0, z1)
    size = (x1 - x0, y1 - y0, z1 - z0)
    bevel = min(bevel, 0.45 * min(size))
    return box(size, ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2), bevel, segments)


def loft(loops, first=True, last=True, closed=True):
    """A skin over loops of as many points each, one after another; its first and last filled in."""
    bm = bmesh.new()
    rows = [[bm.verts.new(point) for point in loop] for loop in loops]
    count = len(rows[0])
    for lower, upper in zip(rows, rows[1:]):
        for index in range(count if closed else count - 1):
            after = (index + 1) % count
            bm.faces.new((lower[index], lower[after], upper[after], upper[index]))
    if first:
        bm.faces.new(list(reversed(rows[0])))
    if last:
        bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if closed and not (first and last):
        line = [sum((vert.co for vert in row), Vector()) / count for row in rows]
        if max((a - b).length for a in line for b in line) > 1e-6:
            faced(bm, lambda face: from_axis(face, line))
    return bm


def loop(x0, x1, y0, y1, radius=0.0, steps=3):
    """A rectangle's outline as (a, b) points, its corners rounded when a radius is given."""
    if radius <= 1e-6:
        return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    radius = min(radius, 0.499 * (x1 - x0), 0.499 * (y1 - y0))
    return rounded(x0, y0, x1, y1, radius, steps)


def woven(point, along, canes, cane, wrap=False):
    """A sheet of basketwork: point(a, b) gives its middle and its outward way over 0 to 1, its canes
    one over another, each before a stake and behind the next, its two faces and its edges closed.
    `cane`: half its thickness, what it bends round a stake, and half its thickness between canes."""
    out_by, weave, thin = cane
    sheets = []
    for hand in (1.0, -1.0):
        rows = []
        for row in range(2 * canes + 1):
            line = []
            for column in range(along + (0 if wrap else 1)):
                place, out = point(column / along, row / (2 * canes))
                over = hand if (column // 2 + row // 2) % 2 else -hand
                proud = out_by + weave * over if row % 2 else thin
                line.append(Vector(place) + Vector(out) * hand * proud)
            rows.append(line)
        sheets.append(rows)
    outer, inner = sheets
    return loft([*outer, *reversed(inner), outer[0]], first=False, last=False, closed=wrap)


def spline(points, steps=4):
    """A smooth line through points (Catmull-Rom), so many steps between each two."""
    points = [Vector(point) for point in points]
    line = []
    for index in range(len(points) - 1):
        before = points[max(index - 1, 0)]
        here, there = points[index], points[index + 1]
        after = points[min(index + 2, len(points) - 1)]
        for step in range(steps):
            t = step / steps
            line.append(
                0.5
                * (
                    2 * here
                    + (there - before) * t
                    + (2 * before - 5 * here + 4 * there - after) * t * t
                    + (3 * here - before - 3 * there + after) * t * t * t
                )
            )
    line.append(points[-1])
    return line


def turned(profile, segments=16, steps=3, axis="Z"):
    """A turning: a lathe's profile drawn smooth through its (radius, height) points, closed at
    both ends."""
    line = [(max(point[0], 0.0005), point[1]) for point in spline(profile, steps)]
    return lathe([(0.0, line[0][1]), *line, (0.0, line[-1][1])], segments, axis)


def moulded(x0, x1, z0, z1, profile, y=0.0, side=-1, radius=0.0, steps=3, filled=False):
    """A moulding round a rectangle on a wall, mitred at its corners: its profile's (in, out)
    points go in from the rectangle's edge and out of the plane y toward side. Filled, its inmost
    line is closed by a flat field: a raised and fielded panel."""
    loops = []
    for inward, out in profile:
        line = loop(
            x0 + inward,
            x1 - inward,
            z0 + inward,
            z1 - inward,
            max(radius - inward, 0.0002) if radius else 0.0,
            steps,
        )
        loops.append([(a, y + side * out, b) for a, b in line])
    skin = loft(loops, first=False, last=filled)
    return skin if profile[0] == profile[-1] else faced(skin, lambda face: (0.0, side, 0.0))


# A joiner's panel: a bead round its edge, a sunk margin and a field raised off it.
FIELDED = ((0.0, 0.0), (0.0, 0.006), (0.006, 0.009), (0.012, 0.006), (0.015, 0.001), (0.045, 0.006))


def fielded(x0, x1, z0, z1, y=0.0, side=-1, out=1.0, margin=None):
    """A raised and fielded panel standing out of the plane y toward side, as a door's or a desk's."""
    reach = min(x1 - x0, z1 - z0)
    field = min(margin or 0.045, 0.28 * reach)
    ease = min(1.0, field / 0.045)
    profile = [(inward * ease, height * out) for inward, height in FIELDED]
    return moulded(x0, x1, z0, z1, profile, y, side, filled=True)


def cushion(x0, x1, y0, y1, z0, z1, crown=0.02, soft=0.03, radius=0.04, piped=0.0, cells=4):
    """A stuffed cushion: its edges round, its top swelling by a crown to its middle within z1."""
    centre = ((x0 + x1) / 2, (y0 + y1) / 2)
    half = ((x1 - x0) / 2, (y1 - y0) / 2)
    soft = min(soft, 0.45 * min(half))
    radius = min(max(radius, soft * 0.6), 0.9 * min(half))
    middle = z1 - crown
    waist, rise = (z0 + middle) / 2, (middle - z0) / 2

    def stops(reach):
        """Lines across one way: close at the round edges, even between them."""
        edge = [reach, reach - soft * 0.12, reach - soft * 0.45, reach - soft]
        inner = [(reach - soft) * (1.0 - 2.0 * step / cells) for step in range(1, cells)]
        return [-value for value in edge] + inner[::-1] + edge[::-1]

    def rounded_in(x, y):
        """A place on the square plan brought onto one with round corners, and how far in it is."""
        dx, dy = abs(x) - (half[0] - radius), abs(y) - (half[1] - radius)
        if dx > 0.0 and dy > 0.0:
            most, far = max(dx, dy), math.hypot(dx, dy)
            x = math.copysign(half[0] - radius + dx * most / far, x)
            y = math.copysign(half[1] - radius + dy * most / far, y)
            return x, y, radius - most
        return x, y, min(half[0] - abs(x), half[1] - abs(y))

    bm = bmesh.new()
    across, deep = stops(half[0]), stops(half[1])
    sheets = []
    for side in (1, -1):
        sheet = []
        for y in deep:
            row = []
            for x in across:
                a, b, inside = rounded_in(x, y)
                near = 1.0 - min(1.0, inside / soft)
                lift = rise * math.sqrt(max(0.0, 1.0 - near * near))
                if side > 0:
                    lift += crown * (1 - abs(a / half[0]) ** 2.6) * (1 - abs(b / half[1]) ** 2.6)
                row.append(bm.verts.new((centre[0] + a, centre[1] + b, waist + side * lift)))
            sheet.append(row)
        sheets.append(sheet)
    for sheet in sheets:
        for low, high in zip(sheet, sheet[1:]):
            for index in range(len(low) - 1):
                bm.faces.new((low[index], low[index + 1], high[index + 1], high[index]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if piped > 0.0:
        inset = soft * 0.3
        line = loop(x0 + inset, x1 - inset, y0 + inset, y1 - inset, radius, 3)
        top = waist + rise * 0.72
        bm = join(bm, tube([(a, b, top) for a, b in line], piped, 5, closed=True))
    return bm


def strand(points, radius, lay=11.0, sides=6, closed=False):
    """A laid rope along a line: three strands twisted, a turn every so many of its radii."""
    points = [Vector(point) for point in points]
    # Six rings a turn, however far apart its points are given.
    span, fine = lay * radius / 6.0, [points[0]]
    for before, after in zip(points, points[1:]):
        steps = max(1, round((after - before).length / span))
        fine += [before.lerp(after, step / steps) for step in range(1, steps + 1)]
    points = fine
    count = len(points)
    travelled = [0.0]
    for before, after in zip(points, points[1:]):
        travelled.append(travelled[-1] + (after - before).length)
    normal = None
    loops = []
    for index in range(count):
        before = points[(index - 1) % count] if (closed or index > 0) else points[index]
        after = points[(index + 1) % count] if (closed or index < count - 1) else points[index]
        tangent = (after - before).normalized()
        if normal is None:
            normal = tangent.orthogonal().normalized()
        normal = (normal - tangent * normal.dot(tangent)).normalized()
        other = tangent.cross(normal)
        twist = 2.0 * math.pi * travelled[index] / (lay * radius)
        line = []
        for side in range(sides):
            angle = 2.0 * math.pi * side / sides
            out = radius * (0.86 + 0.14 * math.cos(3.0 * angle))
            line.append(
                points[index]
                + out * (math.cos(angle + twist) * normal + math.sin(angle + twist) * other)
            )
        loops.append(line)
    return loft(loops, first=not closed, last=not closed)


def swept(points, girths, sides=12, flat=1.0):
    """A round bar along a line, its radius given at each point; flat under 1 presses it thinner."""
    points = [Vector(point) for point in points]
    normal, rows = None, []
    for index, point in enumerate(points):
        ahead = points[min(index + 1, len(points) - 1)] - points[max(index - 1, 0)]
        ahead.normalize()
        normal = ahead.orthogonal().normalized() if normal is None else normal
        normal = (normal - ahead * normal.dot(ahead)).normalized()
        other = ahead.cross(normal)
        angles = [2.0 * math.pi * side / sides for side in range(sides)]
        rows.append(
            [
                point + girths[index] * (math.cos(a) * normal + flat * math.sin(a) * other)
                for a in angles
            ]
        )
    return loft(rows)


def leaf(spine, wides, up, thick=0.003, dish=0.0):
    """A carved or a green leaf along a spine, half as wide at each point as given, its midrib sunk,
    its edges lifted by a dish; up is the way its face looks."""
    spine, up, rows = [Vector(point) for point in spine], Vector(up), []
    for index, point in enumerate(spine):
        ahead = spine[min(index + 1, len(spine) - 1)] - spine[max(index - 1, 0)]
        side = ahead.cross(up).normalized()
        out, wide = side.cross(ahead).normalized(), wides[index]
        edge = out * dish * wide
        rows.append(
            [
                point - side * wide + edge,
                point - side * wide * 0.4 + out * thick,
                point + out * thick * 0.3,
                point + side * wide * 0.4 + out * thick,
                point + side * wide + edge,
                point - out * thick * 0.5,
            ]
        )
    return loft(rows)


def tapered(x, y, z0, z1, foot, head, ease=0.003):
    """A square leg from a foot's half width to its head's, its edges eased."""
    rows = []
    for height, half in ((z0, foot), (z1, head)):
        rows.append(
            [
                (x + a, y + b, height)
                for a, b in loop(-half, half, -half, half, min(ease, half * 0.4), 1)
            ]
        )
    return loft(rows)


def side_prism(outline, thick, x=0.0, ease=0.004):
    """An outline of (y, z) points drawn out across X, thick, its edges eased."""
    bm = bmesh.new()
    near = [bm.verts.new((x - thick / 2, y, z)) for y, z in outline]
    far = [bm.verts.new((x + thick / 2, y, z)) for y, z in outline]
    count = len(outline)
    caps = [bm.faces.new(near), bm.faces.new(list(reversed(far)))]
    for index in range(count):
        after = (index + 1) % count
        bm.faces.new((near[index], near[after], far[after], far[index]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if ease > 0.0:
        rims = {edge for face in caps for edge in face.edges}
        bmesh.ops.bevel(bm, geom=list(rims), offset=ease, segments=1, profile=0.5, affect="EDGES")
    return bm


def boards(x0, x1, y0, y1, z0, z1, count, gap=0.003, along="X", ease=0.003):
    """A top of so many boards side by side, a gap between each two."""
    made = []
    span = (y1 - y0) if along == "X" else (x1 - x0)
    wide = (span - gap * (count - 1)) / count
    for index in range(count):
        at = index * (wide + gap)
        if along == "X":
            made.append(slab(x0, x1, y0 + at, y0 + at + wide, z0, z1, ease))
        else:
            made.append(slab(x0 + at, x0 + at + wide, y0, y1, z0, z1, ease))
    return join(*made)


def on_top(x0, x1, y0, y1, profile, z=0.0, radius=0.0, filled=False):
    """A moulding round a rectangle seen from above: the profile's (in, up) points."""
    loops = []
    for inward, up in profile:
        line = loop(
            x0 + inward,
            x1 - inward,
            y0 + inward,
            y1 - inward,
            max(radius - inward, 0.0002) if radius else 0.0,
        )
        loops.append([(a, b, z + up) for a, b in line])
    skin = loft(loops, first=False, last=filled)
    return skin if profile[0] == profile[-1] else faced(skin, lambda face: (0.0, 0.0, 1.0))


def ringed(outer, inner):
    """A closed moulding from an outside profile round to an inside one."""
    return [*outer, *inner, outer[0]]


def knob(radius, axis="-Y"):
    """A turned knob on its rose."""
    profile = [
        (radius * 1.1, 0.0),
        (radius * 1.1, 0.0015),
        (radius * 0.45, 0.003),
        (radius * 0.42, 0.007),
        (radius, 0.012),
        (radius * 0.95, 0.017),
        (0.0, 0.0195),
    ]
    return lathe([(0.0, 0.0), *profile], 12, axis)


def drop_handle(x, y, z, wide=0.075):
    """A drawer's swan-neck pull: a plate, two posts and a bail hanging from them."""
    half = wide / 2
    bail = [
        (x - half, y - 0.013, z),
        (x - half * 0.95, y - 0.017, z - 0.015),
        (x - half * 0.5, y - 0.02, z - 0.024),
        (x + half * 0.5, y - 0.02, z - 0.024),
        (x + half * 0.95, y - 0.017, z - 0.015),
        (x + half, y - 0.013, z),
    ]
    posts = [
        move(cylinder(0.0055, 0.016, 8, "-Y", 0.001), (x + sign * half, y, z)) for sign in (-1, 1)
    ]
    plates = [move(cylinder(0.011, 0.002, 12, "-Y"), (x + sign * half, y, z)) for sign in (-1, 1)]
    return join(tube(bail, 0.0033, 6), *posts, *plates)


def suitcase(x0, x1, y0, y1, z0, z1, straps=2):
    """A leather suitcase lying on its side, its handle to -Y: (leather, straps, brass)."""
    wide, high = x1 - x0, z1 - z0
    leather = [
        slab(x0, x1, y0, y1, z0, z0 + high * 0.6, 0.012, 2),
        slab(x0 + 0.001, x1 - 0.001, y0 + 0.001, y1 - 0.001, z0 + high * 0.6 + 0.003, z1, 0.012, 2),
    ]
    # Stitched corners, and its two edges bound.
    for x in (x0, x1):
        inner = x + (0.045 if x == x0 else -0.045)
        for y in (y0, y1):
            deep = y + (0.045 if y == y0 else -0.045)
            out_x = x - (0.002 if x == x0 else -0.002)
            out_y = y - (0.002 if y == y0 else -0.002)
            leather.append(slab(out_x, inner, out_y, deep, z0 - 0.0005, z0 + high * 0.58, 0.009))
            leather.append(slab(out_x, inner, out_y, deep, z0 + high * 0.62, z1 + 0.0015, 0.009))
    middle, front = (x0 + x1) / 2, z0 + high * 0.42
    grip = [
        (middle - 0.06, y0 + 0.002, front),
        (middle - 0.058, y0 - 0.02, front),
        (middle - 0.03, y0 - 0.03, front),
        (middle + 0.03, y0 - 0.03, front),
        (middle + 0.058, y0 - 0.02, front),
        (middle + 0.06, y0 + 0.002, front),
    ]
    leather.append(tube(grip, 0.0075, 7))
    belts, brass = [], []
    for index in range(straps):
        x = x0 + wide * (index + 0.5) / straps if straps != 2 else x0 + wide * (0.2 + 0.6 * index)
        belts.append(
            slab(x - 0.016, x + 0.016, y0 - 0.004, y1 + 0.004, z0 - 0.0008, z1 + 0.004, 0.003)
        )
        buckle = moulded(
            x - 0.022,
            x + 0.022,
            z0 + high * 0.3,
            z0 + high * 0.55,
            ((0.0, 0.0), (0.0, 0.004), (0.006, 0.004), (0.006, 0.0)),
            y0 - 0.004,
        )
        brass.append(buckle)
    for x in (middle - 0.1, middle + 0.1):
        brass.append(
            slab(
                x - 0.014,
                x + 0.014,
                y0 - 0.004,
                y0 + 0.002,
                z0 + high * 0.48,
                z0 + high * 0.74,
                0.0015,
            )
        )
    return leather, belts, brass


def bolt(at, across=0.018, axis="-Y", proud=0.008):
    """A bolt's hexagon head on a face, its washer under it."""
    washer = cylinder(across * 0.72, proud * 0.25, 10, axis)
    head = hexagon(across, proud * 0.75, axis, proud * 0.25, min(0.0015, across * 0.08))
    return move(join(washer, head), at)


def nut_on(at, across, stud, axis="Z"):
    """A nut run down on its stud, the stud's end standing out of it."""
    height = across * 0.72
    bits = join(
        hexagon(across, height, "Z", 0.0, across * 0.06),
        lathe(
            [
                (across * 0.3, height),
                (across * 0.3, height + stud * 0.8),
                (across * 0.22, height + stud),
                (0.0, height + stud),
            ],
            10,
        ),
    )
    turn(bits, axis)
    return move(bits, at)


def handwheel(radius, spokes, thick):
    """A handwheel about Z: a round rim, spokes dished to a hub."""
    rim = tube(
        [
            (radius * math.cos(2 * math.pi * k / 28), radius * math.sin(2 * math.pi * k / 28), 0.0)
            for k in range(28)
        ],
        thick,
        8,
        closed=True,
    )
    arms = []
    for k in range(spokes):
        angle = 2 * math.pi * k / spokes + 0.4
        line = [
            (
                share * radius * math.cos(angle),
                share * radius * math.sin(angle),
                -0.012 * (1.0 - share),
            )
            for share in (0.1, 0.55, 1.0)
        ]
        arms.append(tube(line, thick * 0.62, 6, caps=False))
    hub = move(
        lathe(
            [
                (0.0, -0.028),
                (0.022, -0.028),
                (0.024, -0.02),
                (0.024, 0.0),
                (0.016, 0.006),
                (0.0, 0.006),
            ],
            14,
        ),
        (0.0, 0.0, 0.0),
    )
    return rim, arms, hub


def bolted(count, radius, at, across=0.03, axis="-Y", proud=0.012, start=0.0):
    """Bolts' heads in a ring about a place on a face that looks along an axis."""
    heads = []
    for step in range(count):
        angle = 2 * math.pi * step / count + start
        a, b = radius * math.cos(angle), radius * math.sin(angle)
        spot = {"X": (0.0, a, b), "Y": (a, 0.0, b), "Z": (a, b, 0.0)}[axis[-1]]
        heads.append(bolt(tuple(p + q for p, q in zip(at, spot)), across, axis, proud))
    return join(*heads)


def each(places, make):
    """One of what make gives at each place, as one."""
    return join(*[move(make(), place) for place in places])


def prism(outline, depth, axis="Y", bevel=0.0, segments=2):
    """A flat outline of (a, b) points drawn out to a depth along an axis, from 0 toward -axis... centred on it."""
    bm = bmesh.new()
    verts = [bm.verts.new((a, b, -depth / 2)) for a, b in outline]
    face = bm.faces.new(verts)
    made = bmesh.ops.extrude_face_region(bm, geom=[face])
    bmesh.ops.translate(
        bm,
        vec=(0.0, 0.0, depth),
        verts=[item for item in made["geom"] if isinstance(item, bmesh.types.BMVert)],
    )
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel > 0.0:
        bmesh.ops.bevel(
            bm, geom=bm.edges[:], offset=bevel, segments=segments, profile=0.5, affect="EDGES"
        )
    turn(bm, axis)
    return bm


def cylinder(radius, depth, segments=24, axis="Z", bevel=0.0, base=0.0):
    """A cylinder from a base height up along an axis, its rims eased."""
    if bevel > 0.0:
        profile = [
            (0.0, base),
            (radius - bevel, base),
            (radius, base + bevel),
            (radius, base + depth - bevel),
            (radius - bevel, base + depth),
            (0.0, base + depth),
        ]
    else:
        profile = [(0.0, base), (radius, base), (radius, base + depth), (0.0, base + depth)]
    return lathe(profile, segments, axis)


def hexagon(across_flats, depth, axis="Z", base=0.0, bevel=0.002):
    """A nut or a bolt's head: six flats, its corners eased."""
    radius = across_flats / math.sqrt(3.0)
    bm = lathe(
        [
            (0.0, base),
            (radius - bevel, base),
            (radius, base + bevel),
            (radius, base + depth - bevel),
            (radius - bevel, base + depth),
            (0.0, base + depth),
        ],
        6,
        "Z",
    )
    turn(bm, axis)
    return bm


def join(*parts):
    """Several bmeshes as one."""
    whole = bmesh.new()
    for item in parts:
        data = bpy.data.meshes.new("joining")
        item.to_mesh(data)
        item.free()
        whole.from_mesh(data)
        bpy.data.meshes.remove(data)
    return whole


def arc(centre, radius, start_deg, end_deg, steps, plane="XZ"):
    """Points along an arc in a plane about a centre."""
    points = []
    for step in range(steps + 1):
        angle = math.radians(start_deg + (end_deg - start_deg) * step / steps)
        a, b = radius * math.cos(angle), radius * math.sin(angle)
        offset = {"XZ": (a, 0.0, b), "XY": (a, b, 0.0), "YZ": (0.0, a, b)}[plane]
        points.append(Vector(centre) + Vector(offset))
    return points


def stage():
    """A sun, a fill and a grey world to judge a model under with look."""
    world = bpy.data.worlds.get("World") or bpy.data.worlds.new("World")
    bpy.context.scene.world = world
    world.use_nodes = True
    background = next(node for node in world.node_tree.nodes if node.type == "BACKGROUND")
    background.inputs[0].default_value = (0.22, 0.24, 0.27, 1.0)
    background.inputs[1].default_value = 1.0
    for name, energy, turn_ in (("Key", 4.0, (0.9, 0.1, 0.6)), ("Fill", 1.2, (1.1, 0.0, -2.2))):
        data = bpy.data.lights.new(name, "SUN")
        data.energy = energy
        data.angle = 0.2
        lamp = bpy.data.objects.new(name, data)
        lamp.rotation_euler = turn_
        bpy.context.scene.collection.objects.link(lamp)


def triangles():
    """How many triangles each part has, and the whole file."""
    counts = {}
    for obj in bpy.data.objects:
        if (
            obj.type == "MESH"
            and obj.parent is not None
            and not obj.parent.name.startswith("preview")
        ):
            count = sum(len(polygon.vertices) - 2 for polygon in obj.data.polygons)
            counts[obj.parent.name] = counts.get(obj.parent.name, 0) + count
    counts["all"] = sum(counts.values())
    return counts


def preview(owner, matrix, name="preview", sheared=False):
    """A part shown again at a place, to judge an assembly by: linked copies under an Empty whose
    name starts with "preview", which tools/export_model.py leaves out. A place that shears the
    part — a stringer leant to its stair's pitch — is no object's to have: its copy is a mesh
    of its own, already there."""
    holder = bpy.data.objects.new(name + " " + owner.name, None)
    holder.empty_display_size = 0.02
    if not sheared:
        holder.matrix_world = matrix
    bpy.context.scene.collection.objects.link(holder)
    for child in owner.children:
        data = child.data
        if sheared:
            data = child.data.copy()
            data.transform(matrix)
        copy = bpy.data.objects.new("preview " + child.name, data)
        bpy.context.scene.collection.objects.link(copy)
        copy.parent = holder
    return holder


def telegraph_pedestal(foot_around, around):
    """An engine order telegraph's, to where its drum stands: its brass and its white."""
    brass, white = [], []
    foot = [
        (0.0, 0.0),
        (0.15, 0.0),
        (0.152, 0.014),
        (0.146, 0.03),
        (0.11, 0.045),
        (0.1, 0.06),
        (0.0, 0.062),
    ]
    brass.append(lathe(foot, foot_around))
    column = [
        (0.092, 0.05),
        (0.075, 0.09),
        (0.062, 0.16),
        (0.056, 0.4),
        (0.052, 0.7),
        (0.056, 0.76),
    ]
    white.append(lathe(column, around))
    for z, wide in ((0.2, 0.07), (0.73, 0.066)):
        collar = [(0.05, -0.016), (wide, -0.012), (wide + 0.004, 0.0), (wide, 0.012), (0.05, 0.016)]
        brass.append(move(lathe(collar, around), (0.0, 0.0, z)))
    neck = [(0.05, 0.745), (0.075, 0.76), (0.09, 0.79), (0.095, 0.84), (0.05, 0.86)]
    brass.append(lathe(neck, around))
    return brass, white


def save(name):
    """The file as art/models/NAME/NAME.blend, where tools/export_assets.py finds it."""
    here = os.path.dirname(os.path.abspath(__file__))
    out = os.path.normpath(os.path.join(here, "..", "..", "art", "models", name, name + ".blend"))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=out)
    print("%s: saved %s" % (name, out))
