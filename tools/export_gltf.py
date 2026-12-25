"""Export one .blend of the Unity port's art to a .glb: run inside Blender 4.5, headless.

    blender -b --factory-startup MODEL.blend -P tools/export_gltf.py -- --out assets/models/MODEL.glb
    blender -b --factory-startup FIGURE.blend -P tools/export_gltf.py -- --out assets/figures/FIGURE.glb \
        --person .../person.blend --library .../UAL1_Standard.fbx

tools/export_assets.py runs it for every file; the textures must be converted first
(tools/convert_textures.py), since every material's maps are looked up in assets/textures.

What it writes (glTF 2.0, +Y up, metres, right-handed; Blender's point (x, y, z) is glTF's
(x, z, -y), so a part standing out of a wall toward Blender's -Y stands out toward glTF's +Z):

A model (a file of parts, the Unity repo's tools/models/kit.py) - every mesh under a part's
Empty, as the Unity repo's tools/export_model.py writes its FBX: in its part's space (the Empty
is the pivot, wherever it stands in the file), its modifiers applied, with normals, tangents and
UVs (metres: a model's UVs are laid a metre to a unit), and a second UV set laid over the whole
model once, into which its wear is baked (--wear, below). The scene holds a node PART per part, at
the origin with no turn or scale, and under it a node PART.FINISH holding the mesh PART.FINISH:
the names the Unity side placed models by (ModelKit, Fittings). A part shown again in an
assembly (an Empty named "preview …") is left out, as Unity's export left it.

A figure (a rigged MakeHuman person, the Unity repo's tools/figures) - the armature "Rig" and
every mesh under it (the LOD1 meshes too, each its own node, and the face's shape keys as morph
targets), skinned with up to 4 joints a vertex as Unity's import took them, at rest in its
T-pose, looking along glTF's +Z; and the 14 moves the game plays (FigureMove,
FigureAuthoring.Clips) and the film's 15, each an animation named for its move: the person's own keyed takes, and
for the rest the Quaternius Universal Animation Library's, retargeted onto this figure's rig
here (Unity did it at run time through its humanoid rig).

Baked wear (ADR 0068, a model given --wear TILE.png and a cell in gltf_art.WEAR_CELLS): every
mesh is unwrapped a second time (Smart UV Project, a part's share of the cell falling off with
its area so a lamp is not starved by a turbine), and Cycles bakes into the cell's tile what the
part's own shape does to it: R how open each point is to the sky about it (ambient occlusion,
WEAR_REACH metres), G how near a sharp convex edge it is (the Bevel node's turn of the normal,
where no hollow is), B how deep in a hollow (occlusion a few centimetres out). Each part is baked
alone, as it is drawn alone. The second UVs are then written as the whole atlas's
(tools/export_assets.py puts the tiles together), TEXCOORD_1 in the GLB.

Wear by the corner (ADR 0404, the models of gltf_art.WEAR_BY_CORNER, which have no cell): R and B
are worked out at each corner of every narrow face by rays cast off it, and the corner's second UV
is the place on the atlas's ramp that reads so.

Materials: every material is replaced by the game's (tools/gltf_art.py: the Unity materials of
each finish or figure slot), metallic-roughness over the converted sets, referenced as files
next to the GLB (../textures/SET/MAP), not embedded: the 23 models and 7 figures share 40-odd
sets, so one copy each on disk, a GLB of geometry alone, and the engine's own cache bakes what
it loads. An unknown material is an error.
"""

import argparse
import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gltf_art  # noqa: E402

# Each FigureMove (Assets/Game/FigureMove.cs, in order) and where its clip comes from: the
# person's own take of that name, else the library's (FigureAuthoring.Clips).
MOVES = [
    ("Idle", "Idle_Loop"),
    ("Walk", "Walk_Loop"),
    ("Run", "Jog_Fwd_Loop"),
    ("Jump", "Jump_Start"),
    ("Fall", "Jump_Loop"),
    ("Land", "Jump_Land"),
    ("Stagger", "Hit_Chest"),
    ("Windup", None),
    ("Shove", "Push_Loop"),
    ("Brace", "Push_Loop"),
    ("Crawl", "Crouch_Fwd_Loop"),
    ("Climb", None),
    ("Tread", "Swim_Idle_Loop"),
    ("Swim", "Swim_Fwd_Loop"),
    # The film's alone (ADR 0369): the library's, then the person's own (tools/figures/film_moves.py).
    ("Talk", "Idle_Talking_Loop"),
    ("Formal", "Walk_Formal_Loop"),
    ("Sit", "Sitting_Idle_Loop"),
    ("SitTalk", "Sitting_Talking_Loop"),
    ("Sprint", "Sprint_Loop"),
    ("Crouch", "Crouch_Idle_Loop"),
    ("Peer", None),
    ("Ring", None),
    ("Shout", None),
    ("Point", None),
    ("Steer", None),
    ("Shield", None),
    ("Cling", None),
    ("Shovel", None),
    ("Fiddle", None),
    ("Cello", None),
    ("Wade", None),
    ("Hasten", None),
    ("Flee", None),
    ("Scramble", None),
    ("Hold", None),
    ("Clasp", None),
    ("Huddle", None),
    ("Lend", None),
    ("Give", None),
    ("LetGo", None),
    ("Cower", None),
    ("Watch", None),
    ("Hang", None),
    ("Dangle", None),
    ("Hooked", None),
    ("Clutches", None),
    ("Topple", "Death01"),
    ("Kneel", "Fixing_Kneeling"),
    ("Lantern", "Idle_Torch_Loop"),
    # Done once (tools/figures/film_acts.py).
    ("Hails", None),
    ("Pins", None),
    ("Proud", None),
    ("Weathers", None),
    ("Anchors", None),
    ("Towed", None),
    ("Embraced", None),
    ("Embraces", None),
    ("Bars", None),
    ("Barred", None),
    ("InTheBoat", None),
    ("OverTheRail", None),
    ("Bereft", None),
    ("Keeps", None),
    ("Flinches", None),
    ("Pitched", None),
    ("Slips", None),
    ("Orders", None),
    ("Beckons", None),
    ("Rises", None),
    ("Bows", None),
    ("Lays", None),
    ("Rows", None),
    ("HandFlat", None),
    ("HandWraps", None),
    ("HandFist", None),
    ("HandPinches", None),
]


def arguments():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(prog="export_gltf.py")
    parser.add_argument("--out", required=True)
    parser.add_argument(
        "--textures", default=os.path.join(os.path.dirname(HERE), "assets", "textures")
    )
    parser.add_argument("--person", help="the person's .blend, whose own takes every figure plays")
    parser.add_argument("--library", help="the animation library's FBX (UAL1_Standard.fbx)")
    parser.add_argument(
        "--wear", help="a model's tile of the wear atlas, written as a PNG; none, no second UVs"
    )
    parser.add_argument(
        "--wear-samples", type=int, default=WEAR_SAMPLES, help="Cycles samples a texel of the bake"
    )
    return parser.parse_args(argv)


def object_mode():
    if bpy.context.object and bpy.context.object.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")


def triangulate(mesh):
    """Every face a triangle, as Unity's FBX export wrote them (use_triangles), so tangents can be
    worked out on every face; shape keys, UVs, smoothing and sharp edges come through."""
    if all(len(polygon.vertices) == 3 for polygon in mesh.polygons):
        return
    made = bmesh.new()
    made.from_mesh(mesh)
    bmesh.ops.triangulate(made, faces=made.faces[:], quad_method="BEAUTY", ngon_method="BEAUTY")
    made.to_mesh(mesh)
    made.free()
    mesh.update()


def select_only(objects, active):
    for obj in bpy.context.view_layer.objects:
        obj.select_set(False)
    for obj in objects:
        obj.hide_set(False)
        obj.hide_viewport = False
        obj.select_set(True)
    bpy.context.view_layer.objects.active = active


# ---------------------------------------------------------------------------- models


def prepare_model():
    """New objects in part space, named as the Unity side knew them; the originals renamed aside."""
    graph = bpy.context.evaluated_depsgraph_get()
    sources = []
    for obj in list(bpy.data.objects):
        if obj.type != "MESH" or obj.parent is None or obj.parent.type != "EMPTY":
            continue
        if obj.parent.name.startswith("preview"):
            continue
        name = obj.name
        if name.count(".") != 1 or not name.startswith(obj.parent.name + "."):
            raise RuntimeError("a part's mesh is named PART.FINISH: " + name)
        sources.append(obj)
    if not sources:
        raise RuntimeError("no part's mesh in this file")
    made = []
    parts = {}
    meshes = []
    for obj in sources:
        part, name = obj.parent.name, obj.name
        data = bpy.data.meshes.new_from_object(obj.evaluated_get(graph))
        data.transform(obj.parent.matrix_world.inverted() @ obj.matrix_world)
        triangulate(data)
        meshes.append((obj, part, name, data))
    for obj, _part, name, _data in meshes:
        obj.name = "source of " + name
        obj.data.name = "source of " + name
    for empty in {obj.parent for obj in sources}:
        empty.name = "source of " + empty.name
    for _obj, part, name, data in meshes:
        if part not in parts:
            pivot = bpy.data.objects.new(part, None)
            bpy.context.scene.collection.objects.link(pivot)
            parts[part] = pivot
            made.append(pivot)
        data.name = name
        copy = bpy.data.objects.new(name, data)
        bpy.context.scene.collection.objects.link(copy)
        copy.parent = parts[part]
        made.append(copy)
        if copy.name != name or data.name != name or parts[part].name != part:
            raise RuntimeError("a name was taken: %s / %s" % (copy.name, data.name))
    return made


# ---------------------------------------------------------------------------- baked wear

WEAR_UV = "wear"
# Faces turned from each other by more than this are unwrapped apart.
WEAR_SPLIT = math.radians(66.0)
# A part's texels go as its area to this power less than one: a part a hundred times the area
# of another gets a quarter of its texels a square metre.
WEAR_SHARE = -0.3
# Texels between islands, and what the bake spreads an island's edge by (fewer, so no island
# is written over by its neighbour's spread). A model is some thousand islands: a wider gap
# takes most of its cell (at 8 texels the cabins filled a hundredth of theirs).
WEAR_GAP = 3
WEAR_SPREAD = 1
# How far occlusion looks, metres; how wide an edge's wear and how far a hollow's grime reach, in
# texels of the part and held between these metres.
WEAR_REACH = 1.0
WEAR_EDGE_TEXELS = 1.8
WEAR_EDGE_METRES = (0.006, 0.05)
WEAR_HOLLOW = 2.5
# The turn of the normal at the very edge of a right angle is 1 - cos 45: scaled to 1 there.
WEAR_EDGE_GAIN = 3.4
WEAR_SAMPLES = 64


def wear_edit(meshes, operate):
    """Run an operator on every face of the meshes' wear UVs, in edit mode."""
    select_only(meshes, meshes[0])
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    operate()
    bpy.ops.object.mode_set(mode="OBJECT")


def wear_uvs(mesh):
    layer = mesh.uv_layers[WEAR_UV]
    flat = [0.0] * (2 * len(layer.data))
    layer.data.foreach_get("uv", flat)
    return flat


def wear_area(mesh):
    """A mesh's area on its wear UVs, in the unit square's units."""
    flat = wear_uvs(mesh)
    total = 0.0
    for polygon in mesh.polygons:
        loops = list(polygon.loop_indices)
        ax, ay = flat[2 * loops[0]], flat[2 * loops[0] + 1]
        for first, second in zip(loops[1:], loops[2:]):
            total += (
                abs(
                    (flat[2 * first] - ax) * (flat[2 * second + 1] - ay)
                    - (flat[2 * second] - ax) * (flat[2 * first + 1] - ay)
                )
                * 0.5
            )
    return total


def lay_wear(meshes, edge):
    """A second UV set on every mesh: the model unwrapped once into the unit square, no face over
    another, each part's share by its area (WEAR_SHARE). Gives {part: texels a metre}."""
    parts = {}
    for obj in meshes:
        data = obj.data
        if not data.uv_layers:
            raise RuntimeError("%s has no UVs for its paint" % obj.name)
        if WEAR_UV in data.uv_layers:
            raise RuntimeError("%s has a UV set named %s already" % (obj.name, WEAR_UV))
        data.uv_layers.new(name=WEAR_UV)
        data.uv_layers[0].active_render = True
        data.uv_layers.active = data.uv_layers[WEAR_UV]
        parts.setdefault(obj.parent.name, []).append(obj)

    def unwrap():
        bpy.ops.uv.smart_project(
            angle_limit=WEAR_SPLIT,
            island_margin=0.0,
            area_weight=0.0,
            correct_aspect=False,
            scale_to_bounds=False,
        )
        bpy.ops.uv.average_islands_scale()

    wear_edit(meshes, unwrap)
    areas = {
        part: sum(polygon.area for obj in objs for polygon in obj.data.polygons)
        for part, objs in parts.items()
    }
    for part, objs in parts.items():
        share = max(areas[part], 1e-6) ** WEAR_SHARE
        for obj in objs:
            flat = [value * share for value in wear_uvs(obj.data)]
            obj.data.uv_layers[WEAR_UV].data.foreach_set("uv", flat)

    def pack():
        bpy.ops.uv.pack_islands(
            rotate=True, scale=True, margin_method="FRACTION", margin=WEAR_GAP / edge
        )

    wear_edit(meshes, pack)
    # Held in from the cell's own edge, so no island touches the next model's cell.
    inset = 2.0 / edge
    density = {}
    for part, objs in parts.items():
        covered = 0.0
        for obj in objs:
            flat = [inset + value * (1.0 - 2.0 * inset) for value in wear_uvs(obj.data)]
            if min(flat) < 0.0 or max(flat) > 1.0:
                raise RuntimeError("%s was packed outside its cell" % obj.name)
            obj.data.uv_layers[WEAR_UV].data.foreach_set("uv", flat)
            covered += wear_area(obj.data)
        density[part] = edge * math.sqrt(covered / max(areas[part], 1e-9))
    return parts, density


def wear_material(image):
    """What the bake reads off each point: occlusion, edge and hollow as R, G and B of its glow."""
    material = bpy.data.materials.new("wear bake")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    new, link = tree.nodes.new, tree.links.new

    def attribute(name):
        node = new("ShaderNodeAttribute")
        node.attribute_type = "OBJECT"
        node.attribute_name = name
        return node.outputs["Fac"]

    def occlusion(distance, samples):
        node = new("ShaderNodeAmbientOcclusion")
        node.samples = samples
        node.inside = False
        node.only_local = False
        if isinstance(distance, float):
            node.inputs["Distance"].default_value = distance
        else:
            link(distance, node.inputs["Distance"])
        return node.outputs["AO"]

    def maths(operation, first, second, clamp=False):
        node = new("ShaderNodeMath")
        node.operation = operation
        node.use_clamp = clamp
        for socket, value in zip(node.inputs, (first, second)):
            if isinstance(value, float):
                socket.default_value = value
            else:
                link(value, socket)
        return node.outputs[0]

    bevel = new("ShaderNodeBevel")
    bevel.samples = 6
    link(attribute("wear_edge"), bevel.inputs["Radius"])
    geometry = new("ShaderNodeNewGeometry")
    turn = new("ShaderNodeVectorMath")
    turn.operation = "DOT_PRODUCT"
    link(bevel.outputs["Normal"], turn.inputs[0])
    link(geometry.outputs["True Normal"], turn.inputs[1])
    hollow = maths("SUBTRACT", 1.0, occlusion(attribute("wear_hollow"), 4))
    edge = maths(
        "MULTIPLY", maths("SUBTRACT", 1.0, turn.outputs["Value"]), WEAR_EDGE_GAIN, clamp=True
    )
    # An edge in a hollow is no worn edge: a concave corner turns the normal as a convex one does.
    convex = maths(
        "MULTIPLY", edge, maths("SUBTRACT", 1.0, maths("MULTIPLY", hollow, 4.0, clamp=True))
    )
    # Nor one shut in, which nothing rubs: a face lying under another turns its normal all over.
    open_to = occlusion(WEAR_REACH, 4)
    convex = maths("MULTIPLY", convex, maths("MULTIPLY", open_to, 2.0, clamp=True))
    colour = new("ShaderNodeCombineColor")
    link(open_to, colour.inputs[0])
    link(convex, colour.inputs[1])
    link(hollow, colour.inputs[2])
    glow = new("ShaderNodeEmission")
    link(colour.outputs[0], glow.inputs["Color"])
    out = new("ShaderNodeOutputMaterial")
    link(glow.outputs[0], out.inputs["Surface"])
    target = new("ShaderNodeTexImage")
    target.image = image
    tree.nodes.active = target
    return material


def bake_wear(made, cell, path, samples):
    """Lay the model's second UVs, bake its wear into its cell's tile at PATH, and leave the
    UVs as the whole atlas's."""
    edge = cell[2]
    meshes = [obj for obj in made if obj.type == "MESH"]
    parts, density = lay_wear(meshes, edge)

    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.cycles.seed = 0
    image = bpy.data.images.new("wear tile", edge, edge, alpha=False, is_data=True)
    image.generated_color = tuple(value / 255.0 for value in gltf_art.WEAR_NEUTRAL) + (1.0,)
    image.pixels.foreach_set(
        [value / 255.0 for value in gltf_art.WEAR_NEUTRAL + (255,)] * (edge * edge)
    )
    material = wear_material(image)

    # Each part stood well apart and flat-faced: baked alone, its edges where its faces meet.
    seen = {obj for obj in bpy.data.objects if not obj.hide_render}
    for obj in bpy.data.objects:
        obj.hide_render = True
    stand, copies = 0.0, []
    for part in sorted(parts):
        objs = parts[part]
        reach = (
            max(abs(value) for obj in objs for corner in obj.bound_box for value in corner)
            + 2.0 * WEAR_REACH
        )
        metres = min(
            max(WEAR_EDGE_TEXELS / density[part], WEAR_EDGE_METRES[0]), WEAR_EDGE_METRES[1]
        )
        for obj in objs:
            data = obj.data.copy()
            data.shade_flat()
            if "custom_normal" in data.attributes:
                data.attributes.remove(data.attributes["custom_normal"])
            data.materials.clear()
            data.materials.append(material)
            data.uv_layers.active = data.uv_layers[WEAR_UV]
            copy = bpy.data.objects.new("wear of " + obj.name, data)
            bpy.context.scene.collection.objects.link(copy)
            copy.location = (stand + reach, 0.0, 0.0)
            # What is seen through shuts nothing in: a lamp's glass leaves its brass in the open.
            copy.visible_shadow = not gltf_art.MODEL_FINISHES[obj.name.split(".")[1]].get(
                "blend", False
            )
            copy["wear_edge"] = metres
            copy["wear_hollow"] = metres * WEAR_HOLLOW
            copies.append(copy)
        stand += 2.0 * reach
    bake = scene.render.bake
    bake.use_clear = False
    bake.margin = WEAR_SPREAD
    bake.margin_type = "EXTEND"
    bake.use_selected_to_active = False
    bake.target = "IMAGE_TEXTURES"
    select_only(copies, copies[0])
    bpy.context.view_layer.update()
    bpy.ops.object.bake(type="EMIT")

    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    image.filepath_raw = path
    image.file_format = "PNG"
    image.save()
    for copy in copies:
        data = copy.data
        bpy.data.objects.remove(copy)
        bpy.data.meshes.remove(data)
    bpy.data.materials.remove(material)
    bpy.data.images.remove(image)
    for obj in bpy.data.objects:
        obj.hide_render = obj not in seen

    # The exporter turns v over (glTF's runs down): written here so it comes out the atlas's.
    for obj in meshes:
        flat = wear_uvs(obj.data)
        for index in range(0, len(flat), 2):
            u, v = gltf_art.wear_uv(cell, flat[index], flat[index + 1])
            flat[index], flat[index + 1] = u, 1.0 - v
        obj.data.uv_layers[WEAR_UV].data.foreach_set("uv", flat)
        obj.data.uv_layers.active = obj.data.uv_layers[0]
    texels = sorted(density.values())
    print(
        "export: wear - %d parts in a %d px cell, %.0f to %.0f texels a metre, %d samples - %s"
        % (len(parts), edge, texels[0], texels[-1], samples, path)
    )


# How far a corner looks about it, metres: for what shuts it in, and for the hollow it lies in.
CORNER_REACH = 0.30
CORNER_HOLLOW = 0.035
CORNER_RAYS = 36
# A face broader than the first is shaded less, one broader than the second not at all.
CORNER_BROAD = (0.10, 0.30)
# A corner of a long face looks from so far in from its end, and one of a face between so broad
# from nearer its middle: it shades the whole face, not its crease alone.
CORNER_LONG, CORNER_IN = 0.15, 0.10
CORNER_MIDDLE = (0.03, 0.10)
CORNER_STEPS = 24
# Too dark, or lit, for a hollow to show.
CORNER_PLAIN = (".Iron", ".Glow", ".Clear", ".Glass")
# Kept clean: plaster, a dial, a swept floor.
CORNER_CLEAN = (".White", ".Lino")


def rays(count):
    """Ways out of a face, as many the way it looks as light falls on it."""
    found = []
    for k in range(count):
        share = (k + 0.5) / count
        turn = math.pi * (3.0 - math.sqrt(5.0)) * k
        flat = math.sqrt(share)
        found.append((flat * math.cos(turn), flat * math.sin(turn), math.sqrt(1.0 - share)))
    return found


def between(value, low, high):
    """0 at the first, 1 at the second, held there."""
    return min(max((value - low) / (high - low), 0.0), 1.0)


class Shut:
    """How shut in the places of a part are."""

    ways = rays(CORNER_RAYS)

    def __init__(self, objs):
        points, faces = [], []
        for obj in objs:
            if gltf_art.MODEL_FINISHES[obj.name.split(".")[1]].get("blend", False):
                continue
            base = len(points)
            points += [vert.co.copy() for vert in obj.data.vertices]
            faces += [[base + index for index in polygon.vertices] for polygon in obj.data.polygons]
        self.tree = BVHTree.FromPolygons(points, faces) if faces else None
        self.seen = {}

    def at(self, place, normal):
        """How shut in, and how deep in a hollow, 0 to 1; None inside another piece."""
        key = tuple(round(value, 4) for value in (*place, *normal))
        if key not in self.seen:
            self.seen[key] = self.look(place, normal)
        return self.seen[key]

    def look(self, place, normal):
        across = normal.orthogonal().normalized()
        over = normal.cross(across)
        start = place + normal * 0.0015
        far = near = 0.0
        buried = 0
        for x, y, z in self.ways:
            way = across * x + over * y + normal * z
            _, faces, _, off = self.tree.ray_cast(start, way, CORNER_REACH)
            if off is None:
                continue
            if faces.dot(way) > 0.0:
                buried += 1
                continue
            far += 1.0 - (off / CORNER_REACH) ** 2
            near += max(1.0 - off / CORNER_HOLLOW, 0.0)
        clear = len(self.ways) - buried
        return (far / clear, near / clear) if clear * 3 >= len(self.ways) else None


def shade_corners(made):
    """A second UV set on every mesh, each corner's on the ramp by how open it is and how deep in a hollow."""
    parts = {}
    for obj in made:
        if obj.type == "MESH":
            parts.setdefault(obj.parent.name, []).append(obj)
    count = 0
    for objs in parts.values():
        shut = Shut(objs)
        for obj in objs:
            data = obj.data
            plain = shut.tree is None or obj.name.endswith(CORNER_PLAIN)
            layer = data.uv_layers.new(name=WEAR_UV)
            data.uv_layers[0].active_render = True
            flat = [0.0] * (2 * len(data.loops))
            for polygon in data.polygons:
                corners = [data.vertices[index].co for index in polygon.vertices]
                edges = [b - a for a, b in zip(corners, corners[1:] + corners[:1])]
                # The faces are triangles by now: a quad's half runs along its longer leg.
                leg = sorted(edges, key=lambda edge: edge.length)[-2]
                long, ahead = leg.length, leg.normalized()
                broad = 2.0 * polygon.area / max(long, 1e-6)
                share = 0.0 if plain else 1.0 - between(broad, *CORNER_BROAD)
                middle = 0.5 * between(broad, *CORNER_MIDDLE)
                for loop, co in zip(polygon.loop_indices, corners):
                    dark = None
                    if share > 0.0:
                        normal = data.corner_normals[loop].vector
                        way_in = polygon.center - co
                        along = way_in.dot(ahead)
                        place = co + (way_in - ahead * along) * middle
                        if long > CORNER_LONG:
                            place = place + ahead * min(max(0.4 * along, -CORNER_IN), CORNER_IN)
                        dark = shut.at(place, normal) or shut.at(polygon.center, normal)
                    if dark and obj.name.endswith(CORNER_CLEAN):
                        dark = (dark[0], 0.0)
                    # In steps, so faces that meet at a corner mostly share it.
                    far, near = (
                        round(CORNER_STEPS * share * value) / CORNER_STEPS
                        for value in dark or (0.0, 0.0)
                    )
                    u, v = gltf_art.wear_ramp_uv(1.0 - far, near)
                    flat[2 * loop], flat[2 * loop + 1] = u, 1.0 - v
            layer.data.foreach_set("uv", flat)
            data.uv_layers.active = data.uv_layers[0]
        count += len(shut.seen)
    print("export: wear by the corner - %d places in %d parts" % (count, len(parts)))


# ---------------------------------------------------------------------------- figures


def rest_figure(rig):
    if rig.animation_data is None:
        rig.animation_data_create()
    rig.animation_data.action = None
    for bone in rig.pose.bones:
        bone.location = (0.0, 0.0, 0.0)
        bone.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
        bone.rotation_euler = (0.0, 0.0, 0.0)
        bone.scale = (1.0, 1.0, 1.0)


def bone_named(armature, name):
    bone = armature.data.bones.get(name)
    if bone is None:
        lowered = name.lower()
        bone = next((b for b in armature.data.bones if b.name.lower() == lowered), None)
    return bone


def yaw_between(source, target):
    """The turn about Z that faces the source's rig the way the target's faces: by its shoulders."""

    def across(armature):
        left, right = bone_named(armature, "upperarm_l"), bone_named(armature, "upperarm_r")
        line = armature.matrix_world @ left.head_local - armature.matrix_world @ right.head_local
        return math.atan2(line.y, line.x)

    return across(target) - across(source)


def hips_height(armature):
    return (armature.matrix_world @ bone_named(armature, "pelvis").head_local).z


def rotation_of(matrix):
    return matrix.to_3x3().normalized().to_quaternion()


def retarget(source, action, target, name):
    """A new action of the target's, the source's action played on it, frame by frame.

    Each bone the two rigs share by name turns in the world as the source's turns from its rest
    (both rigs rest in a T-pose), carried round to the way the target faces; the pelvis moves as
    the source's does from its rest, scaled by their hips' heights. Not their roots: no clip moves
    its root (presentation.md). Keyed on every frame from 0, the source's rate."""
    scene = bpy.context.scene
    source.animation_data_create()
    source.animation_data.action = action
    if (
        hasattr(source.animation_data, "action_slot")
        and source.animation_data.action_slot is None
        and len(action.slots)
    ):
        source.animation_data.action_slot = action.slots[0]
    start, end = round(action.frame_range[0]), round(action.frame_range[1])
    turn = Matrix.Rotation(yaw_between(source, target), 4, "Z")
    turn_q = turn.to_quaternion()
    scale = hips_height(target) / hips_height(source)
    target_rot = rotation_of(target.matrix_world)

    pairs = []
    for bone in target.data.bones:
        if bone.name.lower() == "root" or bone.parent is None:
            continue
        theirs = bone_named(source, bone.name)
        if theirs is None:
            continue
        rest_theirs = rotation_of(source.matrix_world @ theirs.matrix_local)
        rest_ours = rotation_of(target.matrix_world @ bone.matrix_local)
        pairs.append((bone, theirs, rest_theirs, rest_ours))
    mapped = {
        bone.name: (theirs, rest_theirs, rest_ours)
        for bone, theirs, rest_theirs, rest_ours in pairs
    }
    pelvis = bone_named(target, "pelvis")
    pelvis_theirs = bone_named(source, "pelvis")
    pelvis_rest_theirs = source.matrix_world @ pelvis_theirs.head_local
    pelvis_rest_ours = target.matrix_world @ pelvis.head_local

    order = []

    def walk(bone):
        order.append(bone)
        for child in bone.children:
            walk(child)

    for bone in target.data.bones:
        if bone.parent is None:
            walk(bone)

    frames = []
    for frame in range(start, end + 1):
        scene.frame_set(frame)
        evaluated = source.evaluated_get(bpy.context.evaluated_depsgraph_get())
        world = evaluated.matrix_world
        pose = {}
        keys = {}
        for bone in order:
            rest_rel = (
                bone.parent.matrix_local.inverted() @ bone.matrix_local
                if bone.parent
                else bone.matrix_local.copy()
            )
            above = pose[bone.parent.name] if bone.parent else Matrix.Identity(4)
            fk = above @ rest_rel
            if bone.name in mapped:
                theirs, rest_theirs, rest_ours = mapped[bone.name]
                now = rotation_of(world @ evaluated.pose.bones[theirs.name].matrix)
                wanted = turn_q @ now @ rest_theirs.inverted() @ turn_q.inverted() @ rest_ours
                in_armature = target_rot.inverted() @ wanted
                head = fk.translation
                if bone == pelvis:
                    moved = (
                        world @ evaluated.pose.bones[pelvis_theirs.name].head - pelvis_rest_theirs
                    )
                    head_world = pelvis_rest_ours + (turn @ (moved * scale).to_4d()).to_3d()
                    head = target.matrix_world.inverted() @ head_world
                desired = Matrix.LocRotScale(head, in_armature, None)
                basis = fk.inverted() @ desired
                rotation = basis.to_quaternion()
                location = basis.translation.copy() if bone == pelvis else Vector((0.0, 0.0, 0.0))
                basis = Matrix.LocRotScale(location, rotation, None)
                keys[bone.name] = (rotation, location)
            else:
                basis = Matrix.Identity(4)
            pose[bone.name] = fk @ basis
        frames.append(keys)

    made = bpy.data.actions.new(name)
    target.animation_data_create()
    target.animation_data.action = made
    before = {}
    for index, keys in enumerate(frames):
        for bone_name, (rotation, location) in keys.items():
            # One hemisphere frame to frame, so the keys interpolate the short way.
            last = before.get(bone_name)
            if last is not None and last.dot(rotation) < 0.0:
                rotation = -rotation
            before[bone_name] = rotation
            pose_bone = target.pose.bones[bone_name]
            pose_bone.rotation_quaternion = rotation
            pose_bone.keyframe_insert("rotation_quaternion", frame=index, group=bone_name)
            if bone_name == pelvis.name:
                pose_bone.location = location
                pose_bone.keyframe_insert("location", frame=index, group=bone_name)
    target.animation_data.action = None
    source.animation_data.action = None
    made.use_fake_user = True
    return made, end - start + 1


def load_person_rig(path):
    """The person's rig and its own takes, appended from its file."""
    with bpy.data.libraries.load(path, link=False) as (data_from, data_to):
        data_to.objects = ["Rig"]
        data_to.actions = list(data_from.actions)
    rig = data_to.objects[0]
    bpy.context.scene.collection.objects.link(rig)
    return rig, {action.name: action for action in data_to.actions}


def load_library(path):
    before_objects = set(bpy.data.objects)
    before_actions = set(bpy.data.actions)
    bpy.ops.import_scene.fbx(filepath=path)
    objects = [obj for obj in bpy.data.objects if obj not in before_objects]
    rig = next(obj for obj in objects if obj.type == "ARMATURE")
    actions = {
        action.name.rsplit("|", 1)[-1]: action
        for action in bpy.data.actions
        if action not in before_actions
    }
    return rig, objects, actions


KNOT_HIDDEN = "PompadourCapped"  # worn up, its knot all under the hat


def wind_bun(mesh):
    """A bun's ball laid in hair with no gap, its strands wound round it (ADR 0211): its triangles."""
    slot = mesh.materials.find(gltf_art.BUN_MATERIAL)
    if slot < 0 or not mesh.uv_layers:
        return 0
    made = bmesh.new()
    made.from_mesh(mesh)
    made.faces.index_update()
    layer = made.loops.layers.uv.active
    seen = set()
    wound = 0
    for first in made.faces:
        if first.index in seen or first.material_index != slot:
            continue
        island = [first]
        seen.add(first.index)
        for face in island:
            for edge in face.edges:
                for other in edge.link_faces:
                    if other.index not in seen:
                        seen.add(other.index)
                        island.append(other)
        spots = [loop[layer] for face in island for loop in face.loops]
        low_u = min(spot.uv.x for spot in spots)
        low_v = min(spot.uv.y for spot in spots)
        wide = max(spot.uv.x for spot in spots) - low_u
        high = max(spot.uv.y for spot in spots) - low_v
        if wide < gltf_art.BUN_SHEET or high < gltf_art.BUN_SHEET:
            continue
        left, top, right, bottom = gltf_art.BUN_HAIR
        for spot in spots:
            along = (spot.uv.x - low_u) / wide
            around = 1.0 - abs(2.0 * (spot.uv.y - low_v) / high - 1.0)
            spot.uv = (left + (right - left) * around, 1.0 - bottom + (bottom - top) * along)
        wound += len(island)
    if wound:
        made.to_mesh(mesh)
        mesh.update()
    made.free()
    return wound


def prepare_figure(args):
    rig = bpy.data.objects.get("Rig")
    if rig is None or rig.type != "ARMATURE":
        raise RuntimeError("a figure's file has its armature named Rig")
    rest_figure(rig)
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
    meshes = [obj for obj in rig.children if obj.type == "MESH"]
    for obj in meshes:
        if obj.data.users > 1:
            obj.data = obj.data.copy()
        obj.data.name = obj.name
        triangulate(obj.data)
        up = gltf_art.BUN_MATERIAL in obj.data.materials and obj.name != KNOT_HIDDEN
        if up and not wind_bun(obj.data):
            raise RuntimeError("%s has hair worn up and no bun found to wind" % obj.name)

    own = {action.name: action for action in bpy.data.actions}
    is_person = all(move in own for move, theirs in MOVES if theirs is None)
    keep = []
    extra = []  # objects and actions brought in to retarget from, removed before the export
    if not is_person:
        if not args.person:
            raise RuntimeError("this figure has no takes of its own: give --person")
        source, takes = load_person_rig(args.person)
        extra.append(source)
        extra_actions = list(takes.values())
    else:
        source, takes, extra_actions = None, own, []
    library = library_objects = library_actions = None
    needed = [(move, theirs) for move, theirs in MOVES if move not in takes]
    if needed:
        if not args.library:
            raise RuntimeError(
                "the library is needed for %s: give --library" % ", ".join(m for m, _ in needed)
            )
        library, library_objects, library_actions = load_library(args.library)
        extra += library_objects
        extra_actions += list(library_actions.values())

    report = []
    for move, theirs in MOVES:
        if move in takes and is_person:
            keep.append(takes[move])
            report.append("%s (own)" % move)
            continue
        if move in takes:
            action, frames = retarget(source, takes[move], rig, move + ".retargeted")
            report.append("%s (person's, retargeted, %d frames)" % (move, frames))
        else:
            if theirs not in library_actions:
                raise RuntimeError("the library has no %s for %s" % (theirs, move))
            action, frames = retarget(library, library_actions[theirs], rig, move + ".retargeted")
            report.append("%s (library %s, retargeted, %d frames)" % (move, theirs, frames))
        keep.append(action)

    # Only the game's moves leave: everything brought in to retarget from goes.
    for obj in extra:
        data = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        if data is not None and data.users == 0:
            if isinstance(data, bpy.types.Armature):
                bpy.data.armatures.remove(data)
            elif isinstance(data, bpy.types.Mesh):
                bpy.data.meshes.remove(data)
    for action in list(bpy.data.actions):
        if action not in keep:
            bpy.data.actions.remove(action)
    for action in keep:
        if action.name.endswith(".retargeted"):
            wanted = action.name[: -len(".retargeted")]
            clash = bpy.data.actions.get(wanted)
            if clash is not None and clash is not action:
                raise RuntimeError("two actions named " + wanted)
            action.name = wanted
        action.use_fake_user = True
    rest_figure(rig)
    print("export: moves - " + "; ".join(report))
    return rig, meshes


# ---------------------------------------------------------------------------- export


def export(path, objects, active, figure):
    select_only(objects, active)
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    options = dict(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=True,
        export_materials="EXPORT",
        export_image_format="NONE",
        export_extras=False,
        export_cameras=False,
        export_lights=False,
        export_skins=figure,
        export_morph=figure,
        export_animations=figure,
    )
    if figure:
        options.update(
            export_animation_mode="ACTIONS",
            export_force_sampling=True,
            export_frame_step=1,
            export_anim_single_armature=True,
            export_reset_pose_bones=True,
            export_rest_position_armature=True,
            export_def_bones=True,
            export_optimize_animation_size=True,
            export_all_influences=False,
            export_morph_normal=True,
            export_morph_tangent=False,
        )
    bpy.ops.export_scene.gltf(**options)


def source_of(name, figure):
    """Where the .blend exported came from: this repo's art/, or the Unity repo's."""
    kind = "figures" if figure else "models"
    here = os.path.normpath(os.path.join(HERE, "..", "art", kind, name, name + ".blend"))
    if os.path.normcase(os.path.normpath(bpy.data.filepath)) == os.path.normcase(here):
        script = "tools/figures/rework.py" if figure else "tools/models/%s.py" % name
        return "art/%s/%s/%s.blend (%s)" % (kind, name, name, script)
    return "sinking_ship_unity Assets/Art/%s/%s/Source~/%s.blend" % (
        "Figures" if figure else "Models",
        name,
        name,
    )


def main():
    args = arguments()
    object_mode()
    name = os.path.splitext(os.path.basename(bpy.data.filepath))[0]
    figure = bpy.data.objects.get("Rig") is not None
    if figure:
        rig, meshes = prepare_figure(args)
        export(args.out, [rig] + meshes, rig, True)
        skin_set = None
        skin = bpy.data.materials.get("Skin")
        if skin is not None and skin.node_tree is not None:
            for node in skin.node_tree.nodes:
                if node.type == "TEX_IMAGE" and node.image is not None:
                    stem = os.path.splitext(
                        os.path.basename(node.image.filepath.replace("\\", "/"))
                    )[0]
                    if stem.endswith("_base"):
                        skin_set = "figure_" + stem[: -len("_base")]

        def recipe_of(material):
            return gltf_art.figure_recipe(material, skin_set)
    else:
        made = prepare_model()
        cell = gltf_art.wear_cell(name)
        if args.wear and cell:
            bake_wear(made, cell, args.wear, args.wear_samples)
        elif name in gltf_art.WEAR_BY_CORNER:
            shade_corners(made)
        export(args.out, made, made[0], False)

        def recipe_of(material):
            if material not in gltf_art.MODEL_FINISHES:
                raise KeyError("no finish %r (tools/gltf_art.py MODEL_FINISHES)" % material)
            return gltf_art.MODEL_FINISHES[material]

    doc, binary = gltf_art.read_glb(args.out)
    sets, lost = gltf_art.dress(doc, args.out, args.textures, recipe_of)
    doc.setdefault("asset", {})["extras"] = {
        "source": source_of(name, figure),
        "exporter": "tools/export_gltf.py (Blender %s)" % bpy.app.version_string,
        "units": "metres, +Y up",
    }
    if figure:
        binary = gltf_art.slim(doc, binary)
    gltf_art.write_glb(args.out, doc, binary)
    summary = gltf_art.stats(doc)
    print(
        "export: %s - %d mesh nodes, %d triangles, %d materials, %d animations, sets %s - %s"
        % (
            name,
            len(summary["meshes"]),
            summary["triangles"],
            len(summary["materials"]),
            len(summary.get("animations", [])),
            ",".join(sets),
            args.out,
        )
    )
    for material, notes in sorted(lost.items()):
        print("export: lost in glTF - %s: %s" % (material, "; ".join(notes)))


try:
    main()
except Exception as error:  # a failed export must fail the process, which Blender alone does not do
    import traceback

    traceback.print_exc()
    print("export: FAIL - %s" % error)
    sys.stdout.flush()
    os._exit(1)
