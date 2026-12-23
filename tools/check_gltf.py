#!/usr/bin/env python3
"""Check the exported GLBs: pure Python, reads each file's JSON chunk (and the binary's length).

    python tools/check_gltf.py                    # every assets/models/*.glb and assets/figures/*.glb
    python tools/check_gltf.py assets/models/lamps.glb

Each file must be a GLB of glTF 2.0 whose
- buffers, buffer views and accessors stay inside the binary chunk;
- materials are all metallic-roughness (pbrMetallicRoughness, factors in range), every
  texture index is a texture, and every image is a file that exists (or a buffer view);
- extensions used are declared, and none is required;
- meshes are triangles with positions and normals, and a primitive with a normal map has UVs;
- bounding box is plausible in metres: a model's whole box between 1 cm and 300 m, every part's
  under 150 m; a figure stands between 1.4 m and 2.2 m tall;
- model is laid out as the Unity side knew it: nodes PART (no translation, turn or scale) over
  nodes PART.FINISH holding meshes PART.FINISH;
- model with a cell in the wear atlas (gltf_art.WEAR_CELLS, ADR 0068), or on its ramp
  (WEAR_BY_CORNER, ADR 0404), has a second UV set on every mesh, every corner of it inside that
  place, and the atlas is there at its size; another model has no second UV set;
- figure is skinned: one skin with joints, every skinned primitive with JOINTS_0 and WEIGHTS_0,
  and an animation for every FigureMove, each channel driving a joint.
Ends on "check: PASS" or "check: FAIL" with every problem found.
"""

import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, ".."))
sys.path.insert(0, HERE)
import gltf_art  # noqa: E402

MOVES = [
    "Idle",
    "Walk",
    "Run",
    "Jump",
    "Fall",
    "Land",
    "Stagger",
    "Windup",
    "Shove",
    "Brace",
    "Crawl",
    "Climb",
    "Tread",
    "Swim",
]
KNOWN_EXTENSIONS = {"KHR_texture_transform", "KHR_materials_emissive_strength"}
COMPONENT_BYTES = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}


def floats(doc, binary, index, width):
    """An accessor of float vectors WIDTH wide, as a list of tuples."""
    accessor = doc["accessors"][index]
    if accessor["componentType"] != 5126 or gltf_art.COMPONENTS[accessor["type"]] != width:
        raise ValueError("accessor %d is not float x%d" % (index, width))
    view = doc["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride") or 4 * width
    return [
        struct.unpack_from("<%df" % width, binary, start + stride * at)
        for at in range(accessor["count"])
    ]


def corners(doc, binary, index):
    accessor = doc["accessors"][index]
    view = doc["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    code = {5121: "B", 5123: "H", 5125: "I"}[accessor["componentType"]]
    return struct.unpack_from("<%d%s" % (accessor["count"], code), binary, start)


def parts_in_sheet(doc, binary, primitive):
    """Each part of a mesh that hangs together in space: how wide and high it lies in its sheet."""
    places = floats(doc, binary, primitive["attributes"]["POSITION"], 3)
    sheet = floats(doc, binary, primitive["attributes"]["TEXCOORD_0"], 2)
    used = corners(doc, binary, primitive["indices"])
    first = {}
    root = [
        first.setdefault(tuple(round(c, 5) for c in place), at) for at, place in enumerate(places)
    ]

    def find(at):
        while root[at] != at:
            root[at] = root[root[at]]
            at = root[at]
        return at

    for at in range(0, len(used), 3):
        for other in used[at + 1 : at + 3]:
            root[find(other)] = find(used[at])
    boxes = {}
    for at in set(used):
        box = boxes.setdefault(find(at), [1.0, 1.0, 0.0, 0.0])
        u, v = sheet[at]
        box[:] = min(box[0], u), min(box[1], v), max(box[2], u), max(box[3], v)
    return [(box[2] - box[0], box[3] - box[1]) for box in boxes.values()]


def png_size(path):
    """A PNG's width and height from its header, or None where it is no PNG."""
    with open(path, "rb") as handle:
        head = handle.read(24)
    if len(head) < 24 or head[:8] != b"\x89PNG\r\n\x1a\n" or head[12:16] != b"IHDR":
        return None
    return struct.unpack(">II", head[16:24])


def check_wear(doc, binary, model, say):
    """A model's second UV set against its cell of the wear atlas."""
    cell = gltf_art.wear_place(model)
    low = high = None
    for mesh in doc.get("meshes", []):
        for primitive in mesh.get("primitives", []):
            index = primitive.get("attributes", {}).get("TEXCOORD_1")
            if cell is None:
                if index is not None:
                    say(
                        "mesh %s has a second UV set, and its model no cell in the wear atlas"
                        % mesh.get("name")
                    )
                continue
            if index is None:
                say("mesh %s has no second UV set for its wear" % mesh.get("name"))
                continue
            try:
                corners = floats(doc, binary, index, 2)
            except (ValueError, struct.error, KeyError) as error:
                say("mesh %s: its second UV set is unreadable: %s" % (mesh.get("name"), error))
                continue
            for u, v in corners:
                low = (u, v) if low is None else (min(low[0], u), min(low[1], v))
                high = (u, v) if high is None else (max(high[0], u), max(high[1], v))
    if cell is None or low is None:
        return
    left, top, edge = (value / gltf_art.WEAR_SIZE for value in cell)
    if low[0] < left or low[1] < top or high[0] > left + edge or high[1] > top + edge:
        say(
            "its second UVs run (%.4f, %.4f) to (%.4f, %.4f), outside its cell (%.4f, %.4f) + %.4f"
            % (low + high + (left, top, edge))
        )
    atlas = os.path.join(REPO, "assets", "textures", gltf_art.WEAR_SET, gltf_art.WEAR_MAP + ".png")
    if not os.path.isfile(atlas):
        say("no wear atlas at %s" % os.path.relpath(atlas, REPO).replace(os.sep, "/"))
    elif png_size(atlas) != (gltf_art.WEAR_SIZE, gltf_art.WEAR_SIZE):
        say("the wear atlas is %s, not %d square" % (png_size(atlas), gltf_art.WEAR_SIZE))


def check(path):
    problems = []
    say = problems.append
    try:
        doc, binary = gltf_art.read_glb(path)
    except Exception as error:
        return ["unreadable: %s" % error]
    folder = os.path.dirname(os.path.abspath(path))
    figure = os.path.basename(os.path.dirname(os.path.abspath(path))) == "figures"

    if doc.get("asset", {}).get("version") != "2.0":
        say("asset.version is not 2.0")
    if doc.get("extensionsRequired"):
        say("extensions required: %s" % doc["extensionsRequired"])
    declared = set(doc.get("extensionsUsed", []))
    unknown = declared - KNOWN_EXTENSIONS
    if unknown:
        say("unexpected extensions: %s" % sorted(unknown))

    # Buffers, views, accessors.
    buffers = doc.get("buffers", [])
    binary_length = len(binary or b"")
    for index, buffer in enumerate(buffers):
        if "uri" in buffer:
            say("buffer %d is an external file; a GLB keeps its data inside" % index)
        elif buffer.get("byteLength", 0) > binary_length:
            say(
                "buffer %d is %d bytes, the binary chunk %d"
                % (index, buffer.get("byteLength", 0), binary_length)
            )
    views = doc.get("bufferViews", [])
    for index, view in enumerate(views):
        buffer = buffers[view["buffer"]] if view.get("buffer", -1) < len(buffers) else None
        if buffer is None:
            say("buffer view %d has no buffer" % index)
        elif view.get("byteOffset", 0) + view["byteLength"] > buffer["byteLength"]:
            say("buffer view %d runs past its buffer" % index)
    accessors = doc.get("accessors", [])
    for index, accessor in enumerate(accessors):
        if "bufferView" not in accessor:
            continue
        view = views[accessor["bufferView"]]
        size = COMPONENT_BYTES[accessor["componentType"]] * gltf_art.COMPONENTS[accessor["type"]]
        stride = view.get("byteStride", size)
        end = accessor.get("byteOffset", 0) + stride * (accessor["count"] - 1) + size
        if end > view["byteLength"]:
            say("accessor %d runs past its buffer view" % index)

    # Materials and textures.
    images = doc.get("images", [])
    for index, image in enumerate(images):
        if "uri" in image:
            if image["uri"].startswith("data:"):
                continue
            target = os.path.normpath(os.path.join(folder, image["uri"]))
            if not os.path.isfile(target):
                say("image %d: %s does not resolve" % (index, image["uri"]))
        elif "bufferView" not in image:
            say("image %d has neither uri nor buffer view" % index)
    textures = doc.get("textures", [])
    for index, texture in enumerate(textures):
        if texture.get("source", -1) >= len(images) or texture.get("source", -1) < 0:
            say("texture %d has no image" % index)
    materials = doc.get("materials", [])
    if not materials:
        say("no materials")
    transform_used = False
    for material in materials:
        name = material.get("name", "?")
        pbr = material.get("pbrMetallicRoughness")
        if pbr is None:
            say("material %s is not metallic-roughness" % name)
            continue
        for key in ("metallicFactor", "roughnessFactor"):
            if not 0.0 <= pbr.get(key, 1.0) <= 1.0:
                say("material %s: %s out of range" % (name, key))
        if any(not 0.0 <= value <= 1.0 for value in pbr.get("baseColorFactor", [1, 1, 1, 1])):
            say("material %s: baseColorFactor out of range" % name)
        refs = [
            pbr.get("baseColorTexture"),
            pbr.get("metallicRoughnessTexture"),
            material.get("normalTexture"),
            material.get("occlusionTexture"),
            material.get("emissiveTexture"),
        ]
        for ref in refs:
            if ref is None:
                continue
            if not 0 <= ref.get("index", -1) < len(textures):
                say("material %s points at no texture" % name)
            if "KHR_texture_transform" in ref.get("extensions", {}):
                transform_used = True
        if (
            "KHR_materials_emissive_strength" in material.get("extensions", {})
            and "KHR_materials_emissive_strength" not in declared
        ):
            say("material %s uses an undeclared extension" % name)
    if transform_used and "KHR_texture_transform" not in declared:
        say("KHR_texture_transform used, not declared")

    # Meshes.
    for mesh in doc.get("meshes", []):
        for primitive in mesh.get("primitives", []):
            attributes = primitive.get("attributes", {})
            if primitive.get("mode", 4) != 4:
                say("mesh %s: a primitive is not triangles" % mesh.get("name"))
            for key in ("POSITION", "NORMAL"):
                if key not in attributes:
                    say("mesh %s has no %s" % (mesh.get("name"), key))
            material = (
                materials[primitive["material"]]
                if "material" in primitive and primitive["material"] < len(materials)
                else None
            )
            if material is None:
                say("mesh %s: a primitive has no material" % mesh.get("name"))
            elif material.get("normalTexture") and "TEXCOORD_0" not in attributes:
                say("mesh %s: normal-mapped without UVs" % mesh.get("name"))

    # Size and layout.
    summary = gltf_art.stats(doc)
    box = summary["bbox"]
    if box is None:
        say("no geometry")
    else:
        extent = [box[1][axis] - box[0][axis] for axis in range(3)]
        if figure:
            if not 1.4 <= extent[1] <= 2.2:
                say("a figure %.2f m tall" % extent[1])
        else:
            if max(extent) > 300.0 or max(extent) < 0.01:
                say("whole box %s m: no plausible size in metres" % [round(e, 3) for e in extent])
            for part in summary["meshes"]:
                if (
                    part["bbox"]
                    and max(part["bbox"][1][a] - part["bbox"][0][a] for a in range(3)) > 150.0
                ):
                    say("part %s over 150 m" % part["node"])
    nodes = doc.get("nodes", [])
    if not figure:
        check_wear(doc, binary, os.path.splitext(os.path.basename(path))[0], say)
        parents = {}
        for index, node in enumerate(nodes):
            for child in node.get("children", []):
                parents[child] = index
        for index, node in enumerate(nodes):
            moved = (
                any(abs(value) > 1e-6 for value in node.get("translation", [0, 0, 0]))
                or any(
                    abs(a - b) > 1e-6
                    for a, b in zip(node.get("rotation", [0, 0, 0, 1]), [0, 0, 0, 1])
                )
                or any(abs(value - 1.0) > 1e-6 for value in node.get("scale", [1, 1, 1]))
                or "matrix" in node
            )
            if moved:
                say(
                    "node %s is moved, turned or scaled: parts are written in their own space"
                    % node.get("name")
                )
            if "mesh" in node:
                name = node.get("name", "")
                mesh_name = doc["meshes"][node["mesh"]].get("name")
                parent = nodes[parents[index]].get("name") if index in parents else None
                if (
                    name.count(".") != 1
                    or parent is None
                    or not name.startswith(parent + ".")
                    or mesh_name != name
                ):
                    say(
                        "mesh node %s (mesh %s, under %s) is not PART.FINISH under PART"
                        % (name, mesh_name, parent)
                    )
    else:
        skins = doc.get("skins", [])
        if len(skins) != 1 or not skins[0].get("joints"):
            say("a figure has %d skins; one with joints wanted" % len(skins))
        joints = set(skins[0].get("joints", [])) if skins else set()
        for node in nodes:
            if "mesh" in node:
                if "skin" not in node:
                    say("mesh node %s is not skinned" % node.get("name"))
                for primitive in doc["meshes"][node["mesh"]]["primitives"]:
                    if (
                        "JOINTS_0" not in primitive["attributes"]
                        or "WEIGHTS_0" not in primitive["attributes"]
                    ):
                        say("mesh %s lacks joints or weights" % node.get("name"))
        for mesh in doc["meshes"]:
            for primitive in mesh["primitives"]:
                material = doc["materials"][primitive["material"]].get("name")
                if material == gltf_art.BUN_MATERIAL and any(
                    wide > gltf_art.BUN_SHEET and high > gltf_art.BUN_SHEET
                    for wide, high in parts_in_sheet(doc, binary, primitive)
                ):
                    say(
                        "mesh %s: a bun wrapped in its hair's whole sheet (ADR 0211)" % mesh["name"]
                    )
        animations = {animation.get("name"): animation for animation in doc.get("animations", [])}
        missing = [move for move in MOVES if move not in animations]
        if missing:
            say("no animation for %s" % ", ".join(missing))
        for name, animation in animations.items():
            channels = animation.get("channels", [])
            if not channels:
                say("animation %s is empty" % name)
            for channel in channels:
                if channel.get("target", {}).get("node") not in joints:
                    say("animation %s drives a node that is no joint" % name)
                    break
    return problems


def main():
    paths = sys.argv[1:]
    if not paths:
        for kind in ("models", "figures"):
            folder = os.path.join(REPO, "assets", kind)
            if os.path.isdir(folder):
                paths += [
                    os.path.join(folder, entry)
                    for entry in sorted(os.listdir(folder))
                    if entry.endswith(".glb")
                ]
    if not paths:
        print("check: FAIL - no GLB to check")
        return 1
    failures = 0
    for path in paths:
        problems = check(path)
        name = os.path.relpath(path, REPO).replace(os.sep, "/")
        if problems:
            failures += 1
            print("check: %s - %d problems" % (name, len(problems)))
            for problem in problems[:20]:
                print("    " + problem)
        else:
            print("check: %s ok" % name)
    if failures:
        print("check: FAIL - %d of %d files" % (failures, len(paths)))
        return 1
    print("check: PASS - %d files" % len(paths))
    return 0


if __name__ == "__main__":
    sys.exit(main())
