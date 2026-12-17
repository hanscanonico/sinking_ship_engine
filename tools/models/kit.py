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
    "Silver": dict(color=(0.9, 0.87, 0.81), metallic=0.55, roughness=0.3),
    "Hemp": dict(color=(0.32, 0.19, 0.08), metallic=0.0, roughness=0.9),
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


def mesh(owner, finish_name, bm, sharp_deg=35.0, uv=True, inward=False):
    """A bmesh as the mesh of a part in a finish: smooth but across edges sharper than sharp_deg, laid
    out in metres (uv=False keeps the layout its pieces were given, a wood's grain). Its faces are
    turned to face out of it, or into it when inward: the inside of a pipe or a cowl, seen from within."""
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.00002)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if inward:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    limit = math.radians(sharp_deg)
    for face in bm.faces:
        face.smooth = True
    for edge in bm.edges:
        if len(edge.link_faces) == 2:
            edge.smooth = edge.calc_face_angle(0.0) < limit
    if uv:
        box_uv(bm)
    data = bpy.data.meshes.new(owner.name + "." + finish_name)
    bm.to_mesh(data)
    bm.free()
    data.materials.append(finish(finish_name))
    made = bpy.data.objects.new(owner.name + "." + finish_name, data)
    bpy.context.scene.collection.objects.link(made)
    made.parent = owner
    return made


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
                bm.faces.new((lower[0], upper[step], upper[after]))
            elif len(upper) == 1:
                bm.faces.new((lower[step], lower[after], upper[0]))
            else:
                bm.faces.new((lower[step], lower[after], upper[after], upper[step]))
    turn(bm, axis)
    return bm


def turn(bm, axis):
    """A form made along Z laid along another axis: X, Y, -Y, -Z."""
    turns = {
        "Z": Matrix.Identity(4),
        "-Z": Matrix.Rotation(math.pi, 4, "X"),
        "X": Matrix.Rotation(math.pi / 2, 4, "Y"),
        "Y": Matrix.Rotation(-math.pi / 2, 4, "X"),
        "-Y": Matrix.Rotation(math.pi / 2, 4, "X"),
    }
    bmesh.ops.transform(bm, matrix=turns[axis], verts=bm.verts)


def move(bm, by=(0.0, 0.0, 0.0), matrix=None):
    bmesh.ops.transform(
        bm, matrix=matrix if matrix is not None else Matrix.Translation(by), verts=bm.verts
    )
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
    return bm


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
