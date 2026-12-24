"""What the art pipeline's scripts share, in plain Python (no Blender, no Pillow).

- GLB reading and writing (`read_glb`, `write_glb`).
- The materials of the game, as glTF 2.0 metallic-roughness: every model finish and figure
  slot as the Unity port drew it (`Assets/Game/Editor/SceneAuthoring.cs` paints and finishes,
  `FigureAuthoring.cs` figure materials), over the texture sets `tools/convert_textures.py`
  writes to `assets/textures/SET/`. The `.blend` files' own materials are stand-ins "to judge
  form by" (`tools/models/kit.py` in the Unity repo); the game's look was these.
- The fittings' baked wear (ADR 0068): where each model's cell lies in the one atlas its second
  UV set addresses (`WEAR_CELLS`, `wear_cell`).
- `stats`: node names, triangles, bounding boxes, materials and texture sets of a GLB, for
  `assets/manifest.json` and `tools/check_gltf.py`.

Colours below are copied from the C# as written there: sRGB, as Unity's `Color` in a linear
project is. glTF factors are linear, so `linear()` converts them.
"""

import json
import os
import struct

GLB_MAGIC = 0x46546C67
CHUNK_JSON = 0x4E4F534A
CHUNK_BIN = 0x004E4942

# The conventional file names of a converted set (tools/convert_textures.py).
BASE = "base_color"
NORMAL = "normal"
ORM = "orm"
EMISSIVE = "emissive"

# ---------------------------------------------------------------------------- baked wear
# The fittings' baked wear (ADR 0068): one picture for every model, assets/textures/WEAR_SET/
# WEAR_MAP.png, WEAR_SIZE pixels square, linear: R occlusion (1 open), G edge wear (1 a sharp
# convex edge), B grime (1 the bottom of a hollow). Each model bakes its own square cell
# (tools/export_gltf.py) and its meshes' second UV set (TEXCOORD_1) addresses the atlas whole.
WEAR_SET = "fittings_wear"
WEAR_MAP = "wear"
WEAR_SIZE = 4096
# What a texel reads where nothing is baked: open, unworn, clean. The cell at the top left is
# kept so, since a vertex with no second UV reads (0, 0).
WEAR_NEUTRAL = (255, 0, 0)
# model: (left, top, edge) of its cell in pixels from the atlas's top left. A cell is sized to
# the model's area and how near it is seen; the icebergs have none (ice is lit its own way).
WEAR_CELLS = {
    "cabins": (512, 0, 512),
    "props": (1024, 0, 512),
    "sails": (1536, 0, 512),
    "vents": (0, 512, 512),
    "masts": (512, 512, 512),
    "stairs": (1024, 512, 512),
    "mooring": (1536, 512, 512),
    "ports": (0, 1024, 512),
    "propeller": (512, 1024, 512),
    "anchors": (1024, 1024, 512),
    "corridors": (1536, 1024, 512),
    "rigging": (0, 1536, 512),
    "lamps": (512, 1536, 512),
    "titanic": (1536, 1536, 512),
    "lifts": (1024, 1536, 512),
    "machinery": (2048, 0, 2048),
    "gear": (0, 2048, 1024),
    "furniture": (1024, 2048, 1024),
    "holds": (0, 3072, 1024),
    "public": (1024, 3072, 1024),
    "boats": (2048, 2048, 1024),
    "deck": (3072, 2048, 1024),
    "service": (2048, 3072, 1024),
    "doors": (3072, 3072, 1024),
}
WEAR_NEUTRAL_CELL = (0, 0, 512)
# A ramp in the middle of the neutral cell (ADR 0404): R rises to the right, B downward, both
# from 0 to 1 between its insets. These models read it at each corner, and have no cell: they are
# of fine carving, so their hollows lie between corners a few millimetres apart.
WEAR_RAMP = (128, 128, 256)
WEAR_RAMP_INSET = 8
WEAR_BY_CORNER = frozenset(("salons", "staircase", "workrooms"))


def wear_cell(model):
    """A model's cell in the wear atlas, (left, top, edge) in pixels, or None where it has none."""
    return WEAR_CELLS.get(model)


def wear_place(model):
    """Where a model's second UVs lie in the atlas: its cell, or the ramp; None where it has none."""
    return WEAR_RAMP if model in WEAR_BY_CORNER else wear_cell(model)


def wear_ramp_uv(open_, hollow):
    """The place on the ramp that reads so open and so deep in a hollow, as the atlas's glTF UV."""
    left, top, edge = WEAR_RAMP
    run = edge - 1 - 2 * WEAR_RAMP_INSET
    along, down = (
        min(max(value, 0.0), 1.0) * run + WEAR_RAMP_INSET + 0.5 for value in (open_, hollow)
    )
    return (left + along) / WEAR_SIZE, (top + down) / WEAR_SIZE


def wear_ramp():
    """The ramp's pixels, row by row."""
    edge = WEAR_RAMP[2]
    run = edge - 1 - 2 * WEAR_RAMP_INSET
    level = [round(255 * min(max((k - WEAR_RAMP_INSET) / run, 0.0), 1.0)) for k in range(edge)]
    return [(open_, 0, hollow) for hollow in level for open_ in level]


def wear_uv(cell, u, v):
    """A point of a cell's own unit square (v up, as Blender lays it) as the atlas's glTF UV (v down)."""
    left, top, edge = cell
    return (left + u * edge) / WEAR_SIZE, (top + (1.0 - v) * edge) / WEAR_SIZE


# ---------------------------------------------------------------------------- GLB I/O


def read_glb(path):
    """(json dict, bin bytes or None) of a .glb file."""
    with open(path, "rb") as handle:
        data = handle.read()
    magic, version, length = struct.unpack_from("<III", data, 0)
    if magic != GLB_MAGIC:
        raise ValueError("%s: not a GLB (magic %08x)" % (path, magic))
    if version != 2:
        raise ValueError("%s: GLB version %d, not 2" % (path, version))
    if length != len(data):
        raise ValueError("%s: GLB header says %d bytes, file has %d" % (path, length, len(data)))
    offset = 12
    doc = None
    binary = None
    while offset < length:
        chunk_length, chunk_type = struct.unpack_from("<II", data, offset)
        body = data[offset + 8 : offset + 8 + chunk_length]
        if chunk_type == CHUNK_JSON:
            doc = json.loads(body.decode("utf-8"))
        elif chunk_type == CHUNK_BIN and binary is None:
            binary = body
        offset += 8 + chunk_length
    if doc is None:
        raise ValueError("%s: GLB has no JSON chunk" % path)
    return doc, binary


def write_glb(path, doc, binary):
    """A .glb of a glTF dict and its binary chunk (each padded to 4 bytes, as the spec asks)."""
    text = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    text += b" " * (-len(text) % 4)
    chunks = struct.pack("<II", len(text), CHUNK_JSON) + text
    if binary:
        binary = bytes(binary) + b"\0" * (-len(binary) % 4)
        chunks += struct.pack("<II", len(binary), CHUNK_BIN) + binary
    header = struct.pack("<III", GLB_MAGIC, 2, 12 + len(chunks))
    temporary = path + ".part"
    with open(temporary, "wb") as handle:
        handle.write(header + chunks)
    os.replace(temporary, path)


# ---------------------------------------------------------------------------- a figure's weight
# Slots whose strands the game combs itself (`figure_shading.rs`): it never reads their tangents.
COMBED = frozenset(("Locks",))
FLOAT, BYTE = 5126, 5121


def in_bytes(weights):
    """Rows of joints' weights as bytes that add up to 255, the largest taking what rounding left."""
    import numpy as np

    share = weights / np.maximum(weights.sum(axis=1, keepdims=True), 1e-9)
    made = np.rint(share * 255.0).astype(np.int32)
    rows = np.arange(len(made))
    made[rows, made.argmax(axis=1)] += 255 - made.sum(axis=1)
    return made.astype(np.uint8)


def slim(doc, binary):
    """A figure's document less what no one reads, its weights in bytes. Gives back its new binary."""
    import numpy as np

    accessors, views = doc["accessors"], doc["bufferViews"]
    slots = [m.get("name") for m in doc.get("materials", [])]
    fresh = {}

    def read(view):
        return binary[view.get("byteOffset", 0) :][: view["byteLength"]]

    for mesh in doc["meshes"]:
        for part in mesh["primitives"]:
            if slots[part["material"]] in COMBED:
                part["attributes"].pop("TANGENT", None)
                for target in part.get("targets", []):
                    target.pop("NORMAL", None)
            at = part["attributes"].get("WEIGHTS_0")
            if at is None or accessors[at]["componentType"] != FLOAT:
                continue
            told = accessors[at]
            data = read(views[told["bufferView"]])[told.get("byteOffset", 0) :]
            rows = np.frombuffer(data, "<f4", told["count"] * 4).reshape(-1, 4)
            fresh[at] = in_bytes(rows).tobytes()
            told.update(componentType=BYTE, normalized=True)
            for key in ("min", "max", "byteOffset"):
                told.pop(key, None)

    kept, made, whole = {}, [], bytearray()

    def view_of(index, data=None):
        view = {k: v for k, v in views[index].items() if k != "byteOffset"}
        data = read(views[index]) if data is None else data
        whole.extend(b"\0" * (-len(whole) % 4))
        made.append({**view, "byteOffset": len(whole), "byteLength": len(data)})
        whole.extend(data)
        return len(made) - 1

    seen = {}

    def moved(at):
        if at not in kept:
            told = dict(accessors[at])
            if "bufferView" in told:
                own = told["bufferView"]
                if at in fresh:
                    told["bufferView"] = view_of(own, fresh[at])
                else:
                    if own not in seen:
                        seen[own] = view_of(own)
                    told["bufferView"] = seen[own]
            if "sparse" in told:
                sparse = json.loads(json.dumps(told["sparse"]))
                for half in ("indices", "values"):
                    sparse[half]["bufferView"] = view_of(sparse[half]["bufferView"])
                told["sparse"] = sparse
            kept[at] = (len(kept), told)
        return kept[at][0]

    for mesh in doc["meshes"]:
        for part in mesh["primitives"]:
            part["attributes"] = {k: moved(v) for k, v in part["attributes"].items()}
            if "indices" in part:
                part["indices"] = moved(part["indices"])
            if "targets" in part:
                part["targets"] = [{k: moved(v) for k, v in t.items()} for t in part["targets"]]
    for skin in doc.get("skins", []):
        skin["inverseBindMatrices"] = moved(skin["inverseBindMatrices"])
    for clip in doc.get("animations", []):
        for sampler in clip["samplers"]:
            sampler.update(input=moved(sampler["input"]), output=moved(sampler["output"]))
    doc["accessors"] = [told for _, told in kept.values()]
    doc["bufferViews"] = made
    doc["buffers"] = [{"byteLength": len(whole)}]
    return bytes(whole)


# ---------------------------------------------------------------------------- colours


def linear(channel):
    """One sRGB channel as linear light (the exact sRGB curve)."""
    if channel <= 0.04045:
        return channel / 12.92
    return ((channel + 0.055) / 1.055) ** 2.4


def factor(rgb, alpha=1.0):
    return [round(linear(value), 6) for value in rgb[:3]] + [alpha]


# The named colours of SceneAuthoring.cs and SignAuthoring.cs.
WHITE = (1.0, 0.99, 0.95)
DARK_IRON = (0.22, 0.22, 0.235)
INK = (0.035, 0.04, 0.06)
RED_INK = (0.5, 0.04, 0.035)

# SceneAuthoring: how many metres a tile of the slow blotches is, and of the tarnish on bare metal.
MACRO_METRES = 13.7
TARNISH_METRES = 0.06
TARNISH_COLOUR = 0.15
TARNISH_POLISH = 0.1
ICE_METRES = 3.0
FIRE_NITS = 8.0  # FurnaceFires.Nits

# ---------------------------------------------------------------------------- material recipes
# Each recipe is a dict the builder below turns into a glTF material:
#   set, metres      a texture set of assets/textures and how wide one tile is, in metres
#                    (model UVs are metres: tools/models/kit.py box_uv), or no set
#   colour, alpha    the tint over the set, or the colour of a plain paint (sRGB)
#   smooth           HDRP smoothness of a plain paint (roughness = 1 - smoothness)
#   metal            metallic of a plain paint
#   normal           normal map strength
#   blend / cutoff   alpha blending, or alpha cut at a level
#   two_sided        drawn from both sides
#   emissive, nits   a colour glowing at so many nits
#   unity            the Unity material it reproduces
#   lost             what HDRP drew that glTF core cannot say (kept in extras for the engine)
#   detail           HDRP detail map over it (the slow blotches or a tarnish): kept in extras


def surface(texture_set, metres, colour, normal, blotches, unity, **more):
    """SceneAuthoring.Surface: a scanned set under a tint, tiled so many metres, its slow blotches."""
    recipe = dict(
        set=texture_set, metres=metres, colour=colour, normal=normal, unity=unity, lost=[]
    )
    if blotches > 0.0:
        recipe["detail"] = dict(
            set="macro",
            map="detail_hdrp.png",
            metres=MACRO_METRES,
            albedo=blotches,
            smoothness=round(blotches * 0.6, 4),
        )
        recipe["lost"].append(
            "HDRP detail map (slow blotches against tiling, macro set at %.1f m, albedo %.2f)"
            % (MACRO_METRES, blotches)
        )
    recipe.update(more)
    return recipe


def paint(colour, smooth, unity):
    """SceneAuthoring.Paint: a colour and how smooth, nothing metal."""
    return dict(colour=colour, smooth=smooth, metal=0.0, unity=unity, lost=[])


def metal(colour, smooth, unity, lost=()):
    """SceneAuthoring.Metal: bare polished metal under a fine tarnish."""
    return dict(
        colour=colour,
        smooth=smooth,
        metal=1.0,
        unity=unity,
        detail=dict(
            set="macro",
            map="detail_hdrp.png",
            metres=TARNISH_METRES,
            albedo=TARNISH_COLOUR,
            smoothness=TARNISH_POLISH,
        ),
        lost=["HDRP detail map (tarnish, macro set at %.2f m)" % TARNISH_METRES] + list(lost),
    )


def glass(colour, alpha, unity):
    """SceneAuthoring.Glass: see-through, smooth, unbent."""
    return dict(
        colour=colour,
        alpha=alpha,
        smooth=0.97,
        metal=0.0,
        blend=True,
        unity=unity,
        lost=[
            "HDRP preserve-specular transparency (reflections kept at full strength however clear)"
        ],
    )


MODEL_FINISHES = {
    # Finish (tools/models/kit.py, Assets/Game/Finish.cs) -> the Unity material of that finish.
    "Iron": surface("painted_iron", 1.0, DARK_IRON, 1.0, 0.0, "Steel"),
    "White": surface("painted_iron", 1.0, WHITE, 1.0, 0.0, "Rail"),
    "Brass": metal((0.86, 0.62, 0.28), 0.78, "Brass"),
    "Glass": glass((0.82, 0.92, 0.88), 0.10, "Glass"),
    "Opal": paint((0.86, 0.84, 0.78), 0.85, "Opal"),
    "Glow": paint((0.9, 0.88, 0.8), 0.9, "Bulb"),
    "Wood": surface("joinery", 2.4, (0.62, 0.56, 0.52), 1.0, 0.2, "Wood"),
    # Our own (ADR 0392): the first class's carved oak, a mid brown as the Olympic's was found.
    "Oak": surface("oak", 1.2, (0.665, 0.485, 0.31), 0.8, 0.15, "none"),
    # And her grand staircases' (ADR 0404): their steps' linoleum, the bronze boy.
    "Lino": paint((0.81, 0.765, 0.68), 0.5, "none"),
    "Bronze": dict(paint((0.485, 0.374, 0.26), 0.62, "none"), metal=0.6),
    # And her halls' figured cloth (tools/weave_brocade.py).
    "Brocade": surface("brocade", 0.46, (1.0, 1.0, 1.0), 1.0, 0.0, "none"),
    # And the smoking room's stained glass, lit by the day or the lamps behind it (kit.rs).
    "PaleGlass": paint((0.735, 0.695, 0.585), 0.8, "none"),
    "AmberGlass": paint((0.68, 0.45, 0.19), 0.8, "none"),
    "SeaGlass": paint((0.25, 0.47, 0.505), 0.8, "none"),
    # And her restaurant's lamp shades, lit as they are.
    "RoseSilk": paint((0.86, 0.6, 0.54), 0.25, "none"),
    "Tread": surface("hold_planks", 0.9, (0.85, 0.8, 0.75), 1.0, 0.0, "Tread"),
    "Dark": paint((0.012, 0.016, 0.02), 0.96, "Pane"),
    "Plate": surface("chequer_plate", 0.5, (0.75, 0.75, 0.75), 1.0, 0.6, "EngineFloor"),
    "Canvas": surface("canvas", 1.0, (0.86, 0.82, 0.70), 1.0, 0.3, "Canvas"),
    # Ice is laid triplanar in object space, ICE_METRES to a tile (SceneAuthoring.Ice); here on
    # the berg's box UVs (metres) at the same size.
    "Ice": surface("ice", ICE_METRES, (0.86, 0.93, 1.0), 0.25, 0.0, "Ice", triplanar=True),
    "Linen": surface("canvas", 0.6, WHITE, 0.6, 0.0, "Linen"),
    "Baize": surface("canvas", 0.4, (0.13, 0.36, 0.17), 0.5, 0.0, "Baize"),
    "Upholstery": surface("tweed", 0.25, (0.42, 0.07, 0.08), 0.7, 0.0, "Upholstery"),
    "Leather": surface("canvas", 0.8, (0.36, 0.19, 0.11), 0.25, 0.4, "Leather"),
    "Bore": paint((0.006, 0.007, 0.008), 0.1, "Bore"),
    "Shard": glass((0.66, 0.84, 0.78), 0.62, "Shard"),
    "Bright": metal((0.52, 0.52, 0.53), 0.5, "Bright"),
    "Coal": paint((0.018, 0.018, 0.02), 0.45, "Coal"),
    "Fire": dict(
        colour=tuple(value * 0.3 for value in (1.0, 0.3, 0.04)),
        smooth=0.1,
        metal=0.0,
        emissive=(1.0, 0.3, 0.04),
        nits=FIRE_NITS,
        unity="Fire",
        lost=["emission in physical nits (FurnaceFires wavers it at run time)"],
    ),
    "Signal": paint((0.42, 0.035, 0.03), 0.55, "Signal"),
    "Lane": paint((0.78, 0.64, 0.06), 0.35, "Lane"),
    "Mirror": metal(
        (0.9, 0.9, 0.88),
        0.96,
        "Mirror",
        lost=["no screen-space reflection on it (Silvered): mirrors the room's probe"],
    ),
    "Serge": surface("tweed", 0.25, (0.16, 0.19, 0.3), 0.7, 0.0, "Serge"),
    "Letters": dict(
        set="letters",
        colour=INK,
        smooth=0.55,
        metal=0.0,
        cutoff=0.5,
        clamp=True,
        unity="Letters",
        lost=[],
    ),
    "Faience": surface("wall_tile", 1.27, (0.2, 0.36, 0.6), 1.0, 0.1, "Faience"),
    "Celadon": surface("wall_tile", 1.27, (0.24, 0.5, 0.4), 1.0, 0.1, "Celadon"),
    # Our own (tools/paint_pictures.py): the mesh's UVs address its cell of the atlas.
    "Painting": dict(
        set="paintings",
        colour=(1.0, 1.0, 1.0),
        smooth=0.2,
        metal=0.0,
        clamp=True,
        unity="none",
        lost=[],
    ),
    # Our own (tools/weave_tapestry.py): the reception room's, laid once over its mesh's UVs.
    "Tapestry": dict(
        set="tapestry",
        colour=(1.0, 1.0, 1.0),
        smooth=0.05,
        metal=0.0,
        clamp=True,
        unity="none",
        lost=[],
    ),
    # Our own (tools/varnish_violin.py): the film's fiddles, each part laid on its place in it.
    "Varnish": dict(
        set="varnish",
        colour=(1.0, 1.0, 1.0),
        smooth=0.68,
        metal=0.0,
        clamp=True,
        unity="none",
        lost=[],
    ),
    "Silver": dict(colour=(0.9, 0.87, 0.81), smooth=0.7, metal=0.55, unity="none", lost=[]),
    "Hemp": surface("canvas", 0.35, (0.60, 0.47, 0.31), 1.0, 0.0, "Canvas"),
    # The one glass seen through (ADR 0385): a pane in a hole, one face thick.
    "Clear": glass((0.82, 0.92, 0.88), 0.06, "none"),
    "Daylight": dict(
        colour=(0.012, 0.016, 0.02),
        smooth=0.96,
        metal=0.0,
        unity="Daylight",
        lost=[
            "Pane.shadergraph: the sky's light the way the pane looks out (a dark smooth pane stands in)"
        ],
    ),
    "RedLetters": dict(
        set="letters",
        colour=RED_INK,
        smooth=0.55,
        metal=0.0,
        cutoff=0.5,
        clamp=True,
        unity="RedLetters",
        lost=[],
    ),
    "Tarpaulin": surface("canvas", 0.5, (0.3, 0.3, 0.25), 1.5, 0.6, "Tarpaulin"),
    "Damask": surface("damask", 0.28, (1.0, 0.99, 0.96), 1.6, 0.0, "Damask"),
    "Lamplit": dict(
        colour=(0.012, 0.016, 0.02),
        smooth=0.96,
        metal=0.0,
        unity="Lamplit",
        lost=[
            "LitPane.shadergraph: a lit room seen through the pane (a dark smooth pane stands in)"
        ],
    ),
}
for _name, _recipe in MODEL_FINISHES.items():
    if _recipe.get("triplanar"):
        _recipe["lost"].append(
            "HDRP triplanar object-space mapping (%.0f m to a tile): mapped on the mesh's metre UVs instead"
            % ICE_METRES
        )

# Figure material slots, by the slot's first word (FigureLook.SetOf), as FigureAuthoring makes them.
# Texture sets of the figures are assets/textures/figure_NAME; their UVs are unwrapped (not metres)
# except the tweeds, which Unity tiles at 1/metres like a model's paint.
TINT_NOTE = "multiplied at run time by the seat's FigureLook.Tint(slot)"


def cloth(texture_set, unity):
    return dict(
        set=texture_set, colour=(1.0, 1.0, 1.0), normal=1.0, unity=unity, lost=[], tint=True
    )


def flat(texture_set, smooth, cut, unity):
    recipe = dict(
        set=texture_set,
        colour=(1.0, 1.0, 1.0),
        smooth=smooth,
        metal=0.0,
        unity=unity,
        lost=[],
        tint=True,
    )
    if cut:
        recipe.update(cutoff=0.4, two_sided=True)
        recipe["lost"].append("HDRP double-sided normal mode Mirror (glTF flips back faces)")
    return recipe


def tweed(metres, unity, two_sided=False):
    return dict(
        set="tweed",
        metres=metres,
        colour=(1.0, 1.0, 1.0),
        normal=1.0,
        two_sided=two_sided,
        unity=unity,
        lost=[],
        tint=True,
    )


def plain(smooth, unity, two_sided=False):
    return dict(
        colour=(0.5, 0.5, 0.5),
        smooth=smooth,
        metal=0.0,
        two_sided=two_sided,
        unity=unity,
        lost=[],
        tint=True,
    )


FIGURE_SLOTS = {
    "Eyes": flat("figure_eyes", 0.85, False, "FigureEyes"),
    "Brows": flat("figure_brows", 0.2, True, "FigureBrows"),
    "Hair": flat("figure_hair", 0.32, True, "FigureHair"),
    "Suit": cloth("figure_suit", "FigureSuit"),
    "Hand": cloth("figure_hand", "FigureHand"),
    "Jacket": cloth("figure_jacket", "FigureJacket"),
    "Boots": cloth("figure_boots", "FigureBoots"),
    "Shoes": cloth("figure_shoes", "FigureShoes"),
    "Cap": tweed(0.16, "FigureCap"),
    "Braces": tweed(0.05, "FigureBraces"),
    "HairUp": flat("figure_hair_up", 0.32, True, "FigureHairUp"),
    "HairCrop": flat("figure_hair_crop", 0.32, True, "FigureHairCrop"),
    "HairSlick": flat("figure_hair_slick", 0.45, True, "FigureHairSlick"),
    "Moustache": flat("figure_hair", 0.32, True, "FigureMoustache"),
    "Blouse": cloth("figure_blouse", "FigureBlouse"),
    "Skirt": tweed(0.22, "FigureSkirt", two_sided=True),
    "Hat": tweed(0.04, "FigureHat"),
    "Ribbon": plain(0.62, "FigureRibbon"),
    "Stockings": plain(0.38, "FigureStockings"),
    "Waistcoat": tweed(0.08, "FigureWaistcoat"),
    "Bowler": tweed(0.04, "FigureBowler"),
    "Hatband": plain(0.55, "FigureHatband"),
    "Collar": plain(0.45, "FigureCollar", two_sided=True),
    "Tie": plain(0.6, "FigureTie"),
    "Buttons": plain(0.5, "FigureButtons"),
    # The film's alone (ADR 0369).
    "Greatcoat": tweed(0.16, "FigureGreatcoat"),
    "Peaked": tweed(0.10, "FigurePeaked"),
    "PeakedBand": tweed(0.03, "FigurePeakedBand"),
    "Knitted": tweed(0.05, "FigureKnitted"),
    "Muffler": tweed(0.06, "FigureMuffler", two_sided=True),
    "Lifebelt": tweed(0.03, "FigureLifebelt", two_sided=True),
    "Patent": plain(0.86, "FigurePatent"),
    "Gilt": dict(plain(0.66, "FigureGilt"), metal=1.0),
    "Locks": plain(0.45, "FigureLocks", two_sided=True),
    "Teeth": dict(flat("figure_teeth", 0.66, False, "FigureTeeth"), colour=(0.80, 0.77, 0.73)),
    "Tongue": flat("figure_tongue", 0.6, False, "FigureTongue"),
}
# The six skins a body may wear (FigureLook.Skin's order) and the Unity material of each.
SKINS = [
    ("figure_skin_young", "FigureSkinYoung"),
    ("figure_skin_middle", "FigureSkin"),
    ("figure_skin_old", "FigureSkinOld"),
    ("figure_skin_woman_young", "FigureSkinWomanYoung"),
    ("figure_skin_woman_middle", "FigureSkinWoman"),
    ("figure_skin_woman_old", "FigureSkinWomanOld"),
]


def skin(texture_set):
    unity = dict(SKINS).get(texture_set, "FigureSkin")
    return dict(
        set=texture_set,
        colour=(1.0, 1.0, 1.0),
        smooth=0.36,
        metal=0.0,
        unity=unity,
        emissive_set="figure_hands_glow",
        skins=[name for name, _ in SKINS],
        lost=[
            "HDRP subsurface scattering (skin diffusion profile, mask 0.6)",
            "hands' glow: emissive map HandsGlow at black, lit at run time by SeatCharge",
        ],
    )


BUN_MATERIAL = "HairUp"
BUN_SHEET = 0.85  # a part over this much of its sheet both ways is the bun's ball (ADR 0211)
BUN_HAIR = (0.235, 0.22, 0.375, 0.615)  # hair with no gap in that sheet: left, top, right, bottom


def figure_recipe(slot, skin_set=None):
    if slot == "Skin":
        return skin(skin_set or "figure_skin_middle")
    first = slot.split(".", 1)[0]
    if first not in FIGURE_SLOTS:
        raise KeyError("no figure material for slot %r (FigureAuthoring has none)" % slot)
    return FIGURE_SLOTS[first]


# ---------------------------------------------------------------------------- building materials


class TextureTable:
    """The images, samplers and textures of a glTF document, each made once."""

    def __init__(self, doc, glb_dir, textures_dir):
        self.doc = doc
        self.glb_dir = glb_dir
        self.textures_dir = textures_dir
        doc["images"] = []
        doc["textures"] = []
        doc["samplers"] = []
        self.images = {}
        self.samplers = {}
        self.textures = {}
        self.sets = set()

    def file(self, texture_set, stem):
        folder = os.path.join(self.textures_dir, texture_set)
        for extension in (".png", ".jpg"):
            path = os.path.join(folder, stem + extension)
            if os.path.exists(path):
                return path
        raise FileNotFoundError(
            "no %s map in %s: run tools/convert_textures.py first" % (stem, folder)
        )

    def texture(self, texture_set, stem, clamp=False):
        path = self.file(texture_set, stem)
        self.sets.add(texture_set)
        uri = os.path.relpath(path, self.glb_dir).replace(os.sep, "/")
        if uri not in self.images:
            mime = "image/png" if uri.endswith(".png") else "image/jpeg"
            self.images[uri] = len(self.doc["images"])
            self.doc["images"].append(
                {"uri": uri, "mimeType": mime, "name": texture_set + "/" + stem}
            )
        wrap = 33071 if clamp else 10497  # CLAMP_TO_EDGE or REPEAT
        if wrap not in self.samplers:
            self.samplers[wrap] = len(self.doc["samplers"])
            self.doc["samplers"].append(
                {"magFilter": 9729, "minFilter": 9987, "wrapS": wrap, "wrapT": wrap}
            )
        key = (self.images[uri], self.samplers[wrap])
        if key not in self.textures:
            self.textures[key] = len(self.doc["textures"])
            self.doc["textures"].append({"source": key[0], "sampler": key[1]})
        return self.textures[key]


def tiling(metres):
    """KHR_texture_transform for a set a tile so many metres wide over UVs in metres.

    Blender's exporter writes v' = 1 - v; Unity sampled (u, v)/metres from the bottom left. The
    offset keeps the very same texel at every point, not only the same tile size."""
    scale = 1.0 / metres
    return {
        "KHR_texture_transform": {
            "offset": [0.0, round(1.0 - scale, 6)],
            "scale": [round(scale, 6), round(scale, 6)],
        }
    }


def build_material(name, recipe, table):
    """A glTF material (dict) of a recipe, its textures entered in the table."""
    used = set()
    pbr = {}
    material = {"name": name, "pbrMetallicRoughness": pbr}
    alpha = recipe.get("alpha", 1.0)
    pbr["baseColorFactor"] = factor(recipe.get("colour", (1.0, 1.0, 1.0)), alpha)
    texture_set = recipe.get("set")
    transform = tiling(recipe["metres"]) if recipe.get("metres") else None
    if transform:
        used.add("KHR_texture_transform")

    def ref(stem, **more):
        info = {"index": table.texture(texture_set, stem, clamp=recipe.get("clamp", False))}
        info.update(more)
        if transform:
            info["extensions"] = json.loads(json.dumps(transform))
        return info

    has_orm = False
    if texture_set:
        pbr["baseColorTexture"] = ref(BASE)
        try:
            table.file(texture_set, ORM)
            has_orm = True
        except FileNotFoundError:
            has_orm = False
        if has_orm:
            # HDRP's Lit with a mask map takes metal and smoothness from it (factors 1).
            pbr["metallicRoughnessTexture"] = ref(ORM)
            material["occlusionTexture"] = ref(ORM)
        try:
            table.file(texture_set, NORMAL)
            material["normalTexture"] = ref(NORMAL, scale=recipe.get("normal", 1.0))
        except FileNotFoundError:
            pass
    if has_orm and "smooth" not in recipe:
        pbr["metallicFactor"] = 1.0
        pbr["roughnessFactor"] = 1.0
    else:
        pbr["metallicFactor"] = recipe.get("metal", 0.0)
        pbr["roughnessFactor"] = round(1.0 - recipe.get("smooth", 0.5), 4)
        if has_orm:
            # A set with a mask under a fixed smoothness: keep its occlusion only.
            del pbr["metallicRoughnessTexture"]
    if recipe.get("emissive"):
        material["emissiveFactor"] = [round(linear(value), 6) for value in recipe["emissive"]]
        material["extensions"] = {
            "KHR_materials_emissive_strength": {"emissiveStrength": recipe["nits"]}
        }
        used.add("KHR_materials_emissive_strength")
    if recipe.get("emissive_set"):
        material["emissiveTexture"] = {"index": table.texture(recipe["emissive_set"], EMISSIVE)}
        material["emissiveFactor"] = [0.0, 0.0, 0.0]
    if recipe.get("blend"):
        material["alphaMode"] = "BLEND"
    elif recipe.get("cutoff") is not None:
        material["alphaMode"] = "MASK"
        material["alphaCutoff"] = recipe["cutoff"]
    if recipe.get("two_sided"):
        material["doubleSided"] = True
    extras = {"unity_material": recipe["unity"]}
    if texture_set:
        extras["texture_set"] = texture_set
    if recipe.get("metres"):
        extras["tile_metres"] = recipe["metres"]
    if recipe.get("detail"):
        extras["hdrp_detail"] = recipe["detail"]
    if recipe.get("nits"):
        extras["emissive_nits"] = recipe["nits"]
    if recipe.get("tint"):
        extras["tint"] = TINT_NOTE
    if recipe.get("skins"):
        extras["skins"] = recipe["skins"]
    if recipe.get("lost"):
        extras["lost_in_gltf"] = recipe["lost"]
    material["extras"] = extras
    return material, used


def dress(doc, glb_path, textures_dir, recipe_of):
    """Replace every material of a glTF document by the game's, looked up by name.

    recipe_of(name) gives the recipe or raises KeyError: an unknown material is an error, so
    nothing loses its look in silence. Gives back (texture sets used, lost-in-translation notes)."""
    table = TextureTable(doc, os.path.dirname(os.path.abspath(glb_path)), textures_dir)
    # The stand-in materials' extensions go with them; only what the game's materials use is declared.
    used_extensions = {
        name
        for name in doc.get("extensionsUsed", [])
        if not name.startswith("KHR_materials_") and name != "KHR_texture_transform"
    }
    doc.pop("extensionsRequired", None)
    lost = {}
    materials = []
    for material in doc.get("materials", []):
        name = material.get("name", "")
        recipe = recipe_of(name)
        made, extensions = build_material(name, recipe, table)
        used_extensions |= extensions
        materials.append(made)
        if recipe.get("lost"):
            lost[name] = list(recipe["lost"])
    if materials:
        doc["materials"] = materials
    for key in ("images", "textures", "samplers"):
        if not doc.get(key):
            doc.pop(key, None)
    if used_extensions:
        doc["extensionsUsed"] = sorted(used_extensions)
    return sorted(table.sets), lost


# ---------------------------------------------------------------------------- statistics

COMPONENTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def _multiply(a, b):
    return [
        [sum(a[row][k] * b[k][column] for k in range(4)) for column in range(4)] for row in range(4)
    ]


def node_matrix(node):
    if "matrix" in node:
        m = node["matrix"]
        return [[m[column * 4 + row] for column in range(4)] for row in range(4)]
    tx, ty, tz = node.get("translation", [0.0, 0.0, 0.0])
    x, y, z, w = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    sx, sy, sz = node.get("scale", [1.0, 1.0, 1.0])
    rotation = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    return [
        [rotation[0][0] * sx, rotation[0][1] * sy, rotation[0][2] * sz, tx],
        [rotation[1][0] * sx, rotation[1][1] * sy, rotation[1][2] * sz, ty],
        [rotation[2][0] * sx, rotation[2][1] * sy, rotation[2][2] * sz, tz],
        [0.0, 0.0, 0.0, 1.0],
    ]


def world_matrices(doc):
    """Each node's matrix in the scene, by node index (parents before children)."""
    nodes = doc.get("nodes", [])
    parent = {}
    for index, node in enumerate(nodes):
        for child in node.get("children", []):
            parent[child] = index
    world = {}

    def of(index):
        if index not in world:
            local = node_matrix(nodes[index])
            world[index] = _multiply(of(parent[index]), local) if index in parent else local
        return world[index]

    for index in range(len(nodes)):
        of(index)
    return world, parent


def _box_corners(low, high):
    for x in (low[0], high[0]):
        for y in (low[1], high[1]):
            for z in (low[2], high[2]):
                yield (x, y, z)


def _transform_box(matrix, low, high):
    points = [
        [sum(matrix[row][k] * (point[k] if k < 3 else 1.0) for k in range(4)) for row in range(3)]
        for point in _box_corners(low, high)
    ]
    return [min(p[axis] for p in points) for axis in range(3)], [
        max(p[axis] for p in points) for axis in range(3)
    ]


def _union(box, other):
    if box is None:
        return [list(other[0]), list(other[1])]
    return [
        [min(box[0][axis], other[0][axis]) for axis in range(3)],
        [max(box[1][axis], other[1][axis]) for axis in range(3)],
    ]


def _round(box):
    return None if box is None else [[round(value, 4) for value in corner] for corner in box]


def stats(doc):
    """What the manifest says of a GLB: its nodes, triangles, box, materials and texture sets."""
    world, parent = world_matrices(doc)
    nodes = doc.get("nodes", [])
    meshes = doc.get("meshes", [])
    accessors = doc.get("accessors", [])
    materials = doc.get("materials", [])
    total_triangles = 0
    whole = None
    parts = []
    for index, node in enumerate(nodes):
        if "mesh" not in node:
            continue
        mesh = meshes[node["mesh"]]
        triangles = 0
        box = None
        used = []
        for primitive in mesh.get("primitives", []):
            mode = primitive.get("mode", 4)
            count = (
                accessors[primitive["indices"]]["count"]
                if "indices" in primitive
                else accessors[primitive["attributes"]["POSITION"]]["count"]
            )
            if mode == 4:
                triangles += count // 3
            position = accessors[primitive["attributes"]["POSITION"]]
            low, high = position.get("min"), position.get("max")
            if low and high:
                # A skinned mesh is drawn by its joints, not its node: its box is its bind pose's.
                matrix = (
                    world[index]
                    if "skin" not in node
                    else [[1.0 if r == c else 0.0 for c in range(4)] for r in range(4)]
                )
                box = _union(box, _transform_box(matrix, low, high))
            if "material" in primitive:
                used.append(materials[primitive["material"]].get("name"))
        total_triangles += triangles
        if box is not None:
            whole = _union(whole, box)
        parts.append(
            {
                "node": node.get("name"),
                "mesh": mesh.get("name"),
                "parent": nodes[parent[index]].get("name") if index in parent else None,
                "triangles": triangles,
                "materials": used,
                "bbox": _round(box),
            }
        )
    sets = sorted(
        {
            m.get("extras", {}).get("texture_set")
            for m in materials
            if m.get("extras", {}).get("texture_set")
        }
        | {img.get("name", "").split("/")[0] for img in doc.get("images", []) if img.get("name")}
    )
    result = {
        "nodes": [
            node.get("name")
            for node in nodes
            if "mesh" in node or "children" in node or "skin" in node
        ],
        "triangles": total_triangles,
        "bbox": _round(whole),
        "materials": [m.get("name") for m in materials],
        "texture_sets": sets,
        "meshes": parts,
    }
    if doc.get("skins"):
        result["joints"] = len(doc["skins"][0].get("joints", []))
    if doc.get("animations"):
        result["animations"] = [
            {
                "name": animation.get("name"),
                "seconds": round(
                    max(
                        (
                            accessors[s["input"]].get("max", [0.0])[0]
                            for s in animation.get("samplers", [])
                        ),
                        default=0.0,
                    ),
                    4,
                ),
            }
            for animation in doc["animations"]
        ]
    return result
