"""The HUD's brass, rendered in Blender: the clinometer's bezel and enamel face and a gauge's
frame, each a picture seen square on with nothing behind it. tools/hud_art.py runs this and cuts
what it renders down to assets/ui; on its own:

    blender -b --factory-startup -P tools/models/hud.py -- OUT_DIR

Cycles on the CPU, a fixed seed and no denoiser, so a machine makes the same picture twice. The
dial's zones are the rules' own angles, read from data/rules/brawl.json.
"""

import json
import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from kit import clear  # noqa: E402

OUT = sys.argv[sys.argv.index("--") + 1]
RULES = os.path.join(HERE, "..", "..", "data", "rules", "brawl.json")

SAMPLES = 256

# What is drawn in: colour (linear), metallic, roughness.
BRASS = ("Brass", (0.88, 0.64, 0.26), 1.0, 0.20)
SATIN = ("Satin", (0.72, 0.50, 0.19), 1.0, 0.42)
SHADE = ("Shade", (0.030, 0.018, 0.008), 0.0, 0.6)
SKY = ("Sky", (0.020, 0.036, 0.066), 0.0, 0.5)
SEA = ("Sea", (0.004, 0.044, 0.064), 0.0, 0.5)
IVORY = ("Ivory", (0.88, 0.81, 0.66), 0.0, 0.5)
AMBER = ("Amber", (0.62, 0.25, 0.02), 0.0, 0.5)
RED = ("Red", (0.42, 0.024, 0.014), 0.0, 0.5)

# Of the dial's radius: where its face ends, and the ring its scale is painted on.
FACE = 0.845
BAND = (0.775, 0.822)
TICKS = 0.755
# Degrees: past it the scale stops.
MOST = 60.0

# Of a gauge's 64 pixels of height, 4.0 across 512: `hud.rs` fills the glass between its caps.
CAP = 18.0
UNIT = 4.0 / 512.0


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
        if not metallic:
            # Under glass, which throws the window back by itself (`glass.png`).
            shader.inputs["Specular IOR Level"].default_value = 0.0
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


def bead(outer, inner, high, foot=0.0, steps=14):
    """A half-round moulding's section between two radii."""
    middle, half = (outer + inner) * 0.5, (outer - inner) * 0.5
    return [
        (
            middle + half * math.cos(math.pi * k / steps),
            foot + (high - foot) * math.sin(math.pi * k / steps),
        )
        for k in range(steps + 1)
    ]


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


def round_at(radius, deg):
    a = math.radians(deg)
    return (radius * math.cos(a), radius * math.sin(a))


def arc(name, from_deg, to_deg, look, z):
    """A run of the scale's painted band."""
    steps = max(2, int(abs(to_deg - from_deg)))
    degs = [from_deg + (to_deg - from_deg) * k / steps for k in range(steps + 1)]
    outline = [round_at(BAND[1], d) for d in degs] + [round_at(BAND[0], d) for d in reversed(degs)]
    slab(name, outline, look, z)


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


def dial(grip_deg, stand_deg):
    """Radius 1, its horizon level; the middle left bare for the hull that turns over it."""
    turned("Lip", [(0.998, 0.0), (0.998, 0.03), (0.985, 0.045), (0.955, 0.045)], SHADE)
    turned("Bezel", bead(0.972, 0.868, 0.115, 0.02), BRASS)
    turned("Groove", [(0.880, 0.05), (0.872, 0.012), (0.860, 0.012), (0.856, 0.03)], SHADE)
    turned("Sight", bead(0.868, FACE - 0.012, 0.050, 0.0, 8), SATIN)
    slab("Sky", half_disc(FACE, True), SKY, 0.004)
    slab("Sea", half_disc(FACE, False), SEA, 0.004)
    for x in (-1.0, 1.0):
        ends = [(x * 0.08, -0.010), (x * 0.66, -0.010), (x * 0.66, 0.010), (x * 0.08, 0.010)]
        slab("Horizon", ends, SATIN, 0.008)
    for side in (0.0, 180.0):
        tick(side, 0.675, BAND[1], 0.040, IVORY, 0.012)
        for way in (-1.0, 1.0):
            arc("Steep", side + way * grip_deg, side + way * stand_deg, AMBER, 0.010)
            arc("Past", side + way * (stand_deg + 1.6), side + way * MOST, RED, 0.010)
            for off in (15.0, 30.0, 45.0, 60.0):
                tick(side + way * off, 0.690, TICKS, 0.026, IVORY, 0.012)


def rounded(low, high, radius, sides=12):
    """A box's outline, its corners round."""
    points = []
    for x, y, start in (
        (high[0] - radius, high[1] - radius, 0.0),
        (low[0] + radius, high[1] - radius, 90.0),
        (low[0] + radius, low[1] + radius, 180.0),
        (high[0] - radius, low[1] + radius, 270.0),
    ):
        for k in range(sides + 1):
            across, up = round_at(radius, start + 90.0 * k / sides)
            points.append((x + across, y + up))
    return points


def cushion(name, low, high, tall, radius, look, steps=8):
    """A swelled block over a box of the picture, its corners and its edges round."""
    swell = min(high[0] - low[0], high[1] - low[1]) * 0.5 - 1e-4
    bm = bmesh.new()
    rings = []
    for k in range(steps + 1):
        a = math.pi * 0.5 * k / steps
        inset, up = swell * (1.0 - math.cos(a)), tall * math.sin(a)
        outline = rounded(
            (low[0] + inset, low[1] + inset),
            (high[0] - inset, high[1] - inset),
            max(radius - inset, 5e-5),
        )
        rings.append([bm.verts.new((x, y, up)) for x, y in outline])
    for lower, upper in zip(rings, rings[1:]):
        for k in range(len(lower)):
            after = (k + 1) % len(lower)
            bm.faces.new((lower[k], lower[after], upper[after], upper[k]))
    bm.faces.new(rings[-1])
    add(name, bm, look, 60.0)


def rail(name, along, y, wide, high, look, steps=12):
    """A half-round bar along X."""
    bm = bmesh.new()
    rows = [
        [
            bm.verts.new((x, y + s * wide * 0.5, high * h))
            for s, h in (
                (math.cos(math.pi * k / steps), math.sin(math.pi * k / steps))
                for k in range(steps + 1)
            )
        ]
        for x in along
    ]
    for k in range(steps):
        bm.faces.new((rows[0][k], rows[0][k + 1], rows[1][k + 1], rows[1][k]))
    add(name, bm, look)


def gauge():
    """A sight glass: two rails between two turned caps, the glass open, its quarters marked."""
    half_w, half_h = 2.0, 32.0 * UNIT
    inner = half_w - CAP * UNIT
    along = (-inner - 0.03, inner + 0.03)
    for way in (-1.0, 1.0):
        rail("Under", along, way * (half_h - 8.5 * UNIT), 10.0 * UNIT, 0.035, SHADE)
        rail("Rail", along, way * (half_h - 8.5 * UNIT), 8.0 * UNIT, 0.070, BRASS)
        for name, near, far, short, tall, radius, look in (
            ("Foot", 0.0, CAP, 0.0, 0.04, 0.10, SHADE),
            ("Collar", 0.5, 7.0, 3.0, 0.095, 0.02, BRASS),
            ("Cap", 5.5, CAP - 1.0, 1.0, 0.13, 0.09, BRASS),
        ):
            ends = sorted(way * (inner + off * UNIT) for off in (near, far))
            high = half_h - short * UNIT
            cushion(name, (ends[0], -high), (ends[1], high), tall, radius, look)
    for share in (-0.5, 0.0, 0.5):
        at = inner * share
        tall = 0.21 if share == 0.0 else 0.17
        ends = [(at - 0.016, 0.09), (at + 0.016, 0.09), (at + 0.016, tall), (at - 0.016, tall)]
        slab("Mark", [(x, y - half_h) for x, y in ends], IVORY, 0.03)


def light_it():
    """A dark saloon to be mirrored: its light high to the left, its lamps' glow low to the right."""
    world = bpy.data.worlds.new("Room")
    world.use_nodes = True
    tree = world.node_tree
    back = next(n for n in tree.nodes if n.type == "BACKGROUND")
    way = tree.nodes.new("ShaderNodeTexCoord")
    dot = tree.nodes.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    dot.inputs[1].default_value = Vector((-0.42, 0.80, 0.42)).normalized()
    ramp = tree.nodes.new("ShaderNodeValToRGB")
    stops = ramp.color_ramp.elements
    stops[0].position, stops[0].color = 0.0, (0.34, 0.20, 0.10, 1.0)
    stops[1].position, stops[1].color = 1.0, (1.0, 0.96, 0.88, 1.0)
    for at, colour in (
        (0.16, (0.10, 0.055, 0.03, 1.0)),
        (0.46, (0.16, 0.12, 0.09, 1.0)),
        (0.66, (0.42, 0.37, 0.31, 1.0)),
        (0.84, (0.95, 0.90, 0.80, 1.0)),
    ):
        stops.new(at).color = colour
    shift = tree.nodes.new("ShaderNodeMapRange")
    shift.inputs["From Min"].default_value = -1.0
    tree.links.new(way.outputs["Generated"], dot.inputs[0])
    tree.links.new(dot.outputs["Value"], shift.inputs["Value"])
    tree.links.new(shift.outputs["Result"], ramp.inputs["Fac"])
    tree.links.new(ramp.outputs["Color"], back.inputs["Color"])
    back.inputs["Strength"].default_value = 1.0
    bpy.context.scene.world = world
    data = bpy.data.lights.new("Window", "AREA")
    data.size = 1.6
    data.energy = 190.0
    data.color = (1.0, 0.96, 0.90)
    made = bpy.data.objects.new("Window", data)
    made.location = (-2.6, 3.6, 3.4)
    made.rotation_euler = (-Vector(made.location)).to_track_quat("-Z", "Y").to_euler()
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


with open(RULES, encoding="utf-8") as told:
    rules = json.load(told)

clear()
dial(rules["grip_angle_deg"], rules["stand_limit_deg"])
light_it()
render(os.path.join(OUT, "dial.png"), 2.0, (1024, 1024))

clear()
gauge()
light_it()
render(os.path.join(OUT, "gauge.png"), 4.0, (2048, 256))
