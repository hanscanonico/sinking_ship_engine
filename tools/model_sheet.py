"""A contact sheet of a model's parts in the game's materials, to judge their form by: run inside
Blender 4.5, headless.

    blender -b --factory-startup -P tools/model_sheet.py -- assets/models/NAME.glb OUT.png \
        [--parts a,b] [--cols N] [--cell 480] [--view -0.75,-1,0.55] [--samples 24]

Each part stands in a cell of its own, brought to one size and named with its size in metres and
its triangles; Blender's -Y (a wall part's front) looks at the eye. The GPU is used for seconds.
"""

import argparse
import math
import os
import sys

import bpy
from mathutils import Vector

CELL = 1.0
FILL = 0.80


def arguments():
    parser = argparse.ArgumentParser(prog="model_sheet.py")
    parser.add_argument("glb")
    parser.add_argument("out")
    parser.add_argument("--parts", default="")
    parser.add_argument("--cols", type=int, default=0)
    parser.add_argument("--cell", type=int, default=480)
    parser.add_argument("--view", default="-0.75,-1,0.55")
    parser.add_argument("--samples", type=int, default=24)
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def empty_file():
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)


def parts_of(asked):
    """{part: its mesh objects}, in the file's order."""
    found = {}
    for obj in bpy.data.objects:
        if obj.type == "MESH":
            name = obj.name.rsplit(".", 1)[0] if obj.parent is None else obj.parent.name
            if not asked or name in asked:
                found.setdefault(name, []).append(obj)
            else:
                obj.hide_render = True
    return found


def box(objects):
    corners = [obj.matrix_world @ Vector(corner) for obj in objects for corner in obj.bound_box]
    low = Vector([min(corner[axis] for corner in corners) for axis in range(3)])
    high = Vector([max(corner[axis] for corner in corners) for axis in range(3)])
    return low, high


def label(words, at, turn, ink):
    data = bpy.data.curves.new("label", "FONT")
    data.body = words
    data.size = 0.052
    data.align_x = "CENTER"
    made = bpy.data.objects.new("label", data)
    made.location, made.rotation_euler = at, turn
    data.materials.append(ink)
    bpy.context.scene.collection.objects.link(made)


def main():
    asked = arguments()
    empty_file()
    bpy.ops.import_scene.gltf(filepath=os.path.abspath(asked.glb))
    parts = parts_of([name for name in asked.parts.split(",") if name])
    count = len(parts)
    cols = asked.cols or math.ceil(math.sqrt(count * 1.4))
    rows = math.ceil(count / cols)

    view = Vector([float(value) for value in asked.view.split(",")]).normalized()
    turn = view.to_track_quat("Z", "Y")
    right, up = turn @ Vector((1, 0, 0)), turn @ Vector((0, 1, 0))

    ink = bpy.data.materials.new("ink")
    ink.use_nodes = True
    tree = ink.node_tree
    tree.nodes.clear()
    glow = tree.nodes.new("ShaderNodeEmission")
    glow.inputs["Color"].default_value = (1.0, 0.85, 0.2, 1.0)
    tree.links.new(glow.outputs[0], tree.nodes.new("ShaderNodeOutputMaterial").inputs["Surface"])

    for index, (name, objects) in enumerate(parts.items()):
        low, high = box(objects)
        spread = [[(high - low)[axis] * abs(way[axis]) for axis in range(3)] for way in (right, up)]
        size = max(sum(spread[0]), sum(spread[1]), 1e-4)
        scale = CELL * FILL / size
        at = right * (index % cols) * CELL - up * (index // cols) * CELL
        holder = bpy.data.objects.new("cell " + name, None)
        bpy.context.scene.collection.objects.link(holder)
        middle = (low + high) / 2
        triangles = 0
        for obj in objects:
            world = obj.matrix_world.copy()
            obj.parent = holder
            obj.matrix_parent_inverse.identity()
            obj.matrix_world = world
            triangles += sum(len(polygon.vertices) - 2 for polygon in obj.data.polygons)
        holder.scale = (scale,) * 3
        holder.location = at + up * 0.04 - middle * scale
        metres = high - low
        words = "%s  %.2f x %.2f x %.2f  %d" % (name, metres.x, metres.y, metres.z, triangles)
        label(words, at - up * 0.475 + view * 2.0, turn.to_euler(), ink)

    scene = bpy.context.scene
    camera = bpy.data.cameras.new("eye")
    camera.type = "ORTHO"
    camera.ortho_scale = max(cols, rows) * CELL
    eye = bpy.data.objects.new("eye", camera)
    scene.collection.objects.link(eye)
    centre = right * (cols - 1) / 2 * CELL - up * (rows - 1) / 2 * CELL
    eye.location, eye.rotation_euler = centre + view * 20.0, turn.to_euler()
    scene.camera = eye

    world = bpy.data.worlds.new("sheet")
    world.use_nodes = True
    sky = next(node for node in world.node_tree.nodes if node.type == "BACKGROUND")
    sky.inputs[0].default_value, sky.inputs[1].default_value = (0.42, 0.46, 0.52, 1.0), 0.8
    scene.world = world
    for energy, away in ((4.5, (-0.9, -0.55, 1.2)), (1.6, (1.0, -0.8, 0.35))):
        data = bpy.data.lights.new("sun", "SUN")
        data.energy, data.angle = energy, 0.1
        lamp = bpy.data.objects.new("sun", data)
        lamp.rotation_euler = Vector(away).to_track_quat("Z", "Y").to_euler()
        scene.collection.objects.link(lamp)

    scene.render.engine = "BLENDER_EEVEE_NEXT"
    scene.eevee.taa_render_samples = asked.samples
    scene.eevee.use_raytracing = True
    scene.view_settings.view_transform = "AgX"
    scene.render.resolution_x, scene.render.resolution_y = cols * asked.cell, rows * asked.cell
    scene.render.filepath = os.path.abspath(asked.out)
    bpy.ops.render.render(write_still=True)
    print("sheet: %d parts, %s" % (count, asked.out))


main()
