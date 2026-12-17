"""The HUD's brass, rendered in Blender: the clinometer's bezel and enamel face and a gauge's
frame, each a picture seen square on with nothing behind it. tools/hud_art.py runs this and cuts
what it renders down to assets/ui; on its own:

    blender -b --factory-startup -P tools/models/hud.py -- OUT_DIR

Cycles on the CPU, a fixed seed and no denoiser, so a machine makes the same picture twice.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from kit import clear  # noqa: E402

OUT = sys.argv[sys.argv.index("--") + 1]

SAMPLES = 256

# What is drawn in: colour (linear), metallic, roughness.
BRASS = ("Brass", (0.80, 0.53, 0.20), 1.0, 0.24)
WORN = ("Worn", (0.55, 0.35, 0.13), 1.0, 0.42)
SKY = ("Sky", (0.010, 0.014, 0.022), 0.0, 0.22)
SEA = ("Sea", (0.008, 0.032, 0.045), 0.0, 0.22)
IVORY = ("Ivory", (0.86, 0.80, 0.66), 0.0, 0.4)
RED = ("Red", (0.42, 0.045, 0.03), 0.0, 0.35)


def material(look):
    name, colour, metallic, roughness = look
    made = bpy.data.materials.get(name)
    if made is None:
        made = bpy.data.materials.new(name)
        made.use_nodes = True
        shader = next(n for n in made.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        shader.inputs["Base Color"].default_value = (*colour, 1.0)
        shader.inputs["Metallic"].default_value = metallic
        shader.inputs["Roughness"].default_value = roughness
    return made


def add(name, bm, look, sharp_deg=40.0):
    limit = math.radians(sharp_deg)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    for face in bm.faces:
        face.smooth = True
    for edge in bm.edges:
        if len(edge.link_faces) == 2:
            edge.smooth = edge.calc_face_angle(0.0) < limit
    data = bpy.data.meshes.new(name)
    bm.to_mesh(data)
    bm.free()
    data.materials.append(material(look))
    made = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(made)
    return made


def turned(name, profile, look, sides=256):
    """A ring of (radius, height) points turned round Z."""
    bm = bmesh.new()
    rings = []
    for step in range(sides):
        a = 2.0 * math.pi * step / sides
        rings.append([bm.verts.new((r * math.cos(a), r * math.sin(a), z)) for r, z in profile])
    for step in range(sides):
        here, after = rings[step], rings[(step + 1) % sides]
        for k in range(len(profile) - 1):
            bm.faces.new((here[k], here[k + 1], after[k + 1], after[k]))
    return add(name, bm, look)


def slab(name, outline, look, z, deep=0.004):
    """A flat shape with its edge, face up at z."""
    bm = bmesh.new()
    top = [bm.verts.new((x, y, z)) for x, y in outline]
    foot = [bm.verts.new((x, y, z - deep)) for x, y in outline]
    bm.faces.new(top)
    for k in range(len(outline)):
        after = (k + 1) % len(outline)
        bm.faces.new((top[k], foot[k], foot[after], top[after]))
    return add(name, bm, look)


def half_disc(radius, upper, sides=96):
    start = 0.0 if upper else math.pi
    return [
        (
            radius * math.cos(start + math.pi * k / sides),
            radius * math.sin(start + math.pi * k / sides),
        )
        for k in range(sides + 1)
    ]


def tick(at_deg, inner, outer, width, look, z):
    a = math.radians(at_deg)
    along, across = Vector((math.cos(a), math.sin(a))), Vector((-math.sin(a), math.cos(a)))
    h = width * 0.5
    corners = [
        along * inner - across * h,
        along * outer - across * h,
        along * outer + across * h,
        along * inner + across * h,
    ]
    slab("Tick", [tuple(c) for c in corners], look, z)


def screw(at_deg, radius):
    a = math.radians(at_deg)
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(
        bm,
        u_segments=32,
        v_segments=16,
        radius=0.030,
        matrix=Matrix.Translation((radius * math.cos(a), radius * math.sin(a), 0.098))
        @ Matrix.Diagonal((1.0, 1.0, 0.55, 1.0)),
    )
    add("Screw", bm, WORN)


def dial():
    """Radius 1, its horizon level; the middle left bare for the hull that turns over it."""
    turned(
        "Bezel",
        [
            (0.985, 0.0),
            (0.990, 0.045),
            (0.975, 0.080),
            (0.945, 0.100),
            (0.905, 0.104),
            (0.880, 0.092),
            (0.868, 0.064),
            (0.852, 0.056),
            (0.842, 0.040),
            (0.838, 0.006),
        ],
        BRASS,
    )
    slab("Sky", half_disc(0.845, True), SKY, 0.004)
    slab("Sea", half_disc(0.845, False), SEA, 0.004)
    slab("Horizon", [(-0.56, -0.006), (0.56, -0.006), (0.56, 0.006), (-0.56, 0.006)], WORN, 0.008)
    for side in (0.0, 180.0):
        tick(side, 0.62, 0.82, 0.034, BRASS, 0.012)
        for step in range(1, 9):
            off = step * 7.5
            for way in (side + off, side - off):
                if step % 2:
                    tick(way, 0.75, 0.80, 0.016, IVORY, 0.012)
                else:
                    # Past 30 degrees feet let go of a deck.
                    tick(way, 0.69, 0.80, 0.030, RED if off > 30.0 else IVORY, 0.012)
    for at in (45.0, 135.0, 225.0, 315.0):
        screw(at, 0.925)


def rounded(half_w, half_h, radius, sides=24):
    points = []
    for cx, cy, start in (
        (half_w - radius, half_h - radius, 0.0),
        (radius - half_w, half_h - radius, 90.0),
        (radius - half_w, radius - half_h, 180.0),
        (half_w - radius, radius - half_h, 270.0),
    ):
        for k in range(sides + 1):
            a = math.radians(start + 90.0 * k / sides)
            points.append((cx + radius * math.cos(a), cy + radius * math.sin(a)))
    return points


def frame(half_w, half_h, rim):
    """A brass frame round a window, the window open."""
    section = [(0.0, 0.0), (0.06, 0.55), (0.30, 0.95), (0.62, 1.0), (0.86, 0.72), (1.0, 0.0)]
    bm = bmesh.new()
    rings = []
    for share, up in section:
        inset = rim * share
        radius = half_h - inset
        rings.append(
            [
                bm.verts.new((x, y, up * rim * 0.8))
                for x, y in rounded(half_w - inset, half_h - inset, radius)
            ]
        )
    for outer, inner in zip(rings, rings[1:]):
        for k in range(len(outer)):
            after = (k + 1) % len(outer)
            bm.faces.new((outer[k], outer[after], inner[after], inner[k]))
    add("Frame", bm, BRASS, 60.0)


def light_it():
    """A dark room with a wide window high to the left and a low warm one to the right."""
    world = bpy.data.worlds.new("Room")
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.35, 0.40, 0.50, 1.0)
    back.inputs["Strength"].default_value = 0.35
    bpy.context.scene.world = world
    for name, at, size, power, colour in (
        ("Window", (-2.6, 3.4, 3.2), 3.0, 260.0, (1.0, 0.97, 0.92)),
        ("Lamp", (3.4, -2.2, 1.6), 1.6, 60.0, (1.0, 0.72, 0.42)),
    ):
        data = bpy.data.lights.new(name, "AREA")
        data.size = size
        data.energy = power
        data.color = colour
        made = bpy.data.objects.new(name, data)
        made.location = at
        made.rotation_euler = (-Vector(at)).to_track_quat("-Z", "Y").to_euler()
        bpy.context.scene.collection.objects.link(made)


def render(path, across, size):
    scene = bpy.context.scene
    data = bpy.data.cameras.new("Eye")
    data.type = "ORTHO"
    data.ortho_scale = across
    eye = bpy.data.objects.new("Eye", data)
    eye.location = (0.0, 0.0, 5.0)
    scene.collection.objects.link(eye)
    scene.camera = eye
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = False
    scene.cycles.seed = 1
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


clear()
dial()
light_it()
render(os.path.join(OUT, "dial.png"), 2.0, (1024, 1024))

clear()
frame(2.0, 0.25, 0.085)
light_it()
render(os.path.join(OUT, "gauge.png"), 4.0, (2048, 256))
