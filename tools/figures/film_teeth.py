"""The film's teeth and tongue: MakeHuman's own pictures, with the light a mouth leaves on them.

    python tools/figures/film_teeth.py TEETH_PNG TONGUE_PNG

Those are `teeth/teeth_base/teeth.png` and `tongue/tongue01/tongue01_diffuse.png` of MakeHuman's
system assets (CC0, assets/SOURCES.md).
Its teeth are painted dark in every hollow and stand on black, which shows between them as soon as
a mouth opens close to the lens. The light is ours to cast: each tooth is left an even ivory with
a little of its own grain, the gums keep their colour, and both are spread out over the black. Then
each is darkened by how deep in the mouth it stands on the person (`assets/figures/person.glb`): the
engine casts no shadow of a lip, and a back tooth as bright as a front one is a fang at its corner.
So is the tongue, sooner: it lies under the palate, and is wet flesh, redder than it is painted.

Needs Pillow and numpy (tools/requirements.txt).
"""

import json
import os
import struct
import sys

import numpy as np
from PIL import Image, ImageFilter

SIZE = 512
# Gamma rgb: a tooth's enamel at its edge, and toward its root.
ENAMEL = np.array([0.93, 0.905, 0.855])
ROOT = np.array([0.90, 0.845, 0.745])
GUMS = np.array([0.66, 0.36, 0.34])
# How much of the picture's own light and dark is kept, on a tooth and on the gums.
TOOTH_GRAIN = 0.10
GUM_GRAIN = 0.45
# Red over green, of a whole piece of the picture, from which it is gum.
GUM_FROM = 0.14
# And of the texels about one.
GUM_NEAR = 0.07
ASSETS = os.path.join(os.path.dirname(__file__), "..", "..", "assets")
TARGET = os.path.join(ASSETS, "textures", "figure_teeth", "base_color.png")
TONGUE = os.path.join(ASSETS, "textures", "figure_tongue", "base_color.png")
TONGUE_SIZE = 256
PERSON = os.path.join(ASSETS, "figures", "person.glb")
# Metres behind the foremost tooth, and the light that is left there between the lips.
DEEP = (0.0, 0.004, 0.009, 0.016, 0.030)
LEFT = (0.92, 0.80, 0.42, 0.16, 0.05)
# The same of the tongue, and times its picture's own colour.
TONGUE_DEEP = (0.004, 0.012, 0.022, 0.038, 0.055)
TONGUE_LEFT = (0.32, 0.26, 0.15, 0.06, 0.02)
FLESH = np.array([0.88, 0.62, 0.62])
# Of a lower tooth's light, what the lip and the teeth over it leave; and the line between the rows:
# its height at the foremost tooth, and how much higher for each metre in.
UNDER_LIP = 0.36
BITE, BITE_RISES = 1.5232, 0.17


def spread(colour, known):
    """The known texels' colours carried out over the rest, by ever coarser means."""
    if known.all():
        return colour
    half = tuple(max(side // 2, 1) for side in known.shape)
    if half == known.shape:
        return np.where(known[..., None], colour, colour[known].mean(0))
    tall, wide = half
    blocks = known[: tall * 2, : wide * 2].reshape(tall, 2, wide, 2)
    weight = blocks.sum((1, 3))
    summed = (colour * known[..., None])[: tall * 2, : wide * 2]
    summed = summed.reshape(tall, 2, wide, 2, 3).sum((1, 3))
    coarse = spread(summed / np.maximum(weight, 1)[..., None], weight > 0)
    up = coarse.repeat(2, 0).repeat(2, 1)[: known.shape[0], : known.shape[1]]
    return np.where(known[..., None], colour, up)


def blurred(plane, radius):
    image = Image.fromarray((np.clip(plane, 0, 1) * 255).astype(np.uint8))
    return np.asarray(image.filter(ImageFilter.GaussianBlur(radius))).astype(float) / 255


def pieces(inner):
    """Each texel's piece of the picture, by the first texel found of it; -1 off them all."""
    of = np.full(inner.shape, -1)
    tall, wide = inner.shape
    for start in np.argwhere(inner):
        if of[tuple(start)] >= 0:
            continue
        name = start[0] * wide + start[1]
        of[tuple(start)] = name
        ahead = [tuple(start)]
        while ahead:
            row, column = ahead.pop()
            for down, along in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                near = row + down, column + along
                if 0 <= near[0] < tall and 0 <= near[1] < wide:
                    if inner[near] and of[near] < 0:
                        of[near] = name
                        ahead.append(near)
    return of


def gums(at, inner):
    """1 on a piece that is gum by its mean, 0 on a tooth, one that touches a gum's piece included."""
    step = inner.shape[0] // 512
    small = inner[::step, ::step]
    red = (at[..., 0] - at[..., 1])[::step, ::step]
    near = blurred(red * small, 6) / np.maximum(blurred(small.astype(float), 6), 1e-3)
    of = pieces(small)
    gum = np.zeros(small.shape)
    for one in set(of[small]):
        gum[of == one] = red[of == one].mean() > GUM_FROM
    gum *= near > GUM_NEAR
    return spread(gum[..., None].repeat(3, 2), small)[..., 0].repeat(step, 0).repeat(step, 1)


def cleaned(source):
    at = np.asarray(Image.open(source).convert("RGB")).astype(float) / 255
    light = at.mean(2)
    painted = light > 0.06
    # A seam's texels are half black.
    inner = np.asarray(
        Image.fromarray((painted * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(11))
    )
    inner = inner > 0
    gum = gums(at, inner)
    whole = np.maximum(blurred(inner.astype(float), 24), 1e-3)
    grain = light / np.maximum(blurred(light * inner, 24) / whole, 0.05) - 1
    grain = np.clip(grain, -0.5, 0.5)[..., None]
    warm = np.clip((0.62 - light) / 0.35, 0, 1)[..., None] * 0.6
    tooth = (ENAMEL * (1 - warm) + ROOT * warm) * (1 + TOOTH_GRAIN * grain)
    flesh = GUMS * (1 + GUM_GRAIN * grain)
    colour = tooth * (1 - gum[..., None]) + flesh * gum[..., None]
    return spread(colour, inner)


def told(glb, name):
    """A mesh of a .glb: its places, its uvs and its faces."""
    with open(glb, "rb") as file:
        data = file.read()
    long = struct.unpack("<I", data[12:16])[0]
    scene, held = json.loads(data[20 : 20 + long]), data[28 + long :]

    def read(index):
        of = scene["accessors"][index]
        view = scene["bufferViews"][of["bufferView"]]
        kind = np.dtype({5126: "<f4", 5123: "<u2", 5125: "<u4"}[of["componentType"]])
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[of["type"]]
        step = view.get("byteStride", kind.itemsize * wide)
        start = view.get("byteOffset", 0) + of.get("byteOffset", 0)
        rows = np.lib.stride_tricks.as_strided(
            np.frombuffer(held, np.uint8, offset=start),
            (of["count"], kind.itemsize * wide),
            (step, 1),
        )
        return np.ascontiguousarray(rows).view(kind).reshape(-1, wide)

    mesh = next(mesh for mesh in scene["meshes"] if mesh["name"] == name)["primitives"][0]
    parts = mesh["attributes"]
    return read(parts["POSITION"]), read(parts["TEXCOORD_0"]), read(mesh["indices"]).reshape(-1, 3)


def lower(places, faces, front):
    """Which of the teeth's corners are the lower jaw's: a tooth by its middle, a gum by its own place."""
    names = {}
    one = [names.setdefault(tuple(np.round(at * 2e4).astype(int)), len(names)) for at in places]
    piece = list(range(len(names)))

    def of(corner):
        while piece[corner] != corner:
            piece[corner] = piece[piece[corner]]
            corner = piece[corner]
        return corner

    for face in faces:
        for corner in face[1:]:
            piece[of(one[corner])] = of(one[face[0]])
    pieces_ = np.array([of(corner) for corner in one])
    middles = places.copy()
    for each in set(pieces_):
        if (pieces_ == each).sum() < 500:
            middles[pieces_ == each] = places[pieces_ == each].mean(0)
    return middles[:, 1] < BITE + BITE_RISES * (front - middles[:, 2])


def lips(size, name="Teeth", deep=DEEP, light_left=LEFT):
    """The light left on each texel of the teeth, or the tongue, by the lips before it, 0 to 1."""
    front = told(PERSON, "Teeth")[0][:, 2].max()
    places, uvs, faces = told(PERSON, name)
    light = np.interp(front - places[:, 2], deep, light_left)
    if name == "Teeth":
        light = np.where(lower(places, faces, front), light * UNDER_LIP, light)
    left, known = np.zeros((size, size)), np.zeros((size, size), bool)
    for face in faces:
        corners, lit = uvs[face] * size, light[face]
        low = np.maximum(np.floor(corners.min(0)).astype(int) - 1, 0)
        high = np.minimum(np.ceil(corners.max(0)).astype(int) + 1, size - 1)
        columns, rows = np.meshgrid(np.arange(low[0], high[0] + 1), np.arange(low[1], high[1] + 1))
        across, down = corners[1] - corners[0], corners[2] - corners[0]
        whole = across[0] * down[1] - across[1] * down[0]
        if abs(whole) < 1e-9:
            continue
        x, y = columns + 0.5 - corners[0][0], rows + 0.5 - corners[0][1]
        b = (x * down[1] - y * down[0]) / whole
        c = (across[0] * y - across[1] * x) / whole
        inside = (b > -0.02) & (c > -0.02) & (b + c < 1.02)
        found = (lit[0] + b * (lit[1] - lit[0]) + c * (lit[2] - lit[0]))[inside]
        at = rows[inside], columns[inside]
        left[at] = np.where(known[at], np.minimum(left[at], found), found)
        known[at] = True
    return spread(left[..., None].repeat(3, 2), known)[..., :1]


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    even = Image.fromarray((np.clip(cleaned(sys.argv[1]), 0, 1) * 255).astype(np.uint8))
    even = np.asarray(even.resize((SIZE, SIZE), Image.LANCZOS)) / 255.0
    # The picture is gamma's, the light linear.
    made = np.clip(even * lips(SIZE) ** (1 / 2.2), 0, 1)
    Image.fromarray((made * 255).astype(np.uint8)).save(os.path.normpath(TARGET), optimize=True)
    print("teeth:", os.path.normpath(TARGET))
    flesh = Image.open(sys.argv[2]).convert("RGB").resize((TONGUE_SIZE,) * 2, Image.LANCZOS)
    shade = lips(TONGUE_SIZE, "Tongue", TONGUE_DEEP, TONGUE_LEFT) ** (1 / 2.2)
    made = np.clip(np.asarray(flesh) / 255.0 * FLESH * shade, 0, 1)
    Image.fromarray((made * 255).astype(np.uint8)).save(os.path.normpath(TONGUE), optimize=True)
    print("tongue:", os.path.normpath(TONGUE))


if __name__ == "__main__":
    main()
