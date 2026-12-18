#!/usr/bin/env python3
"""Pack the scanned sets this repo packs itself, from their Poly Haven sources, into
assets/textures/SET/ (ADR 0069).

    python tools/pack_textures.py              # every set of SETS
    python tools/pack_textures.py panelling    # some
    python tools/pack_textures.py --list       # the sets it packs, one a line

Most of the ship's sets are the Unity port's, packed there (its tools/fetch_textures.py) and
converted here (tools/convert_textures.py). A set named in SETS below is packed here instead,
the same way but for what its row says, and tools/convert_textures.py leaves it alone. Each is
a Poly Haven texture (polyhaven.com, CC0), recorded in assets/SOURCES.md. For each this writes

    base_color.jpg  base colour, sRGB
    normal.jpg      tangent-space normal, OpenGL (+Y), glTF's convention
    orm.png         R occlusion, G roughness, B metallic

from the source's diffuse, nor_gl and arm maps and nothing else: no map is painted or
generated. What a row can ask of a set:

    size    the edge of the packed maps, in pixels
    turn    a quarter turn, so the scan's seams run the way the ship's do (the normals turn too)
    plain   (level, swing, top): the base colour as its luminance about LEVEL (0..1), SWING of
            the scan's own swing about its mean kept, its lights rolled off to TOP, so a
            paint's or a polish's colour is the material's tint and the scan gives its figure
    matte   no metal in the ORM: a painted or polished surface is its finish

Needs Pillow (tools/requirements.txt) and, the first time, the network: downloads are kept in
--cache (default target/texture-fetch) and fetched once. The requests carry a generic
User-Agent and nothing of this project. tools/export_assets.py runs it with the other sets.
"""

import argparse
import math
import os
import sys
import urllib.request

from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, ".."))

AGENT = "texture-fetch/1.0"
SOURCE = "https://dl.polyhaven.org/file/ph-assets/Textures/jpg/{res}/{name}/{name}_{map}_{res}.jpg"

# set in assets/textures: (Poly Haven asset, size, options)
SETS = {
    # The Unity port packed it plain at a fifth of its swing: a wash with no figure under the
    # mahogany and oak tints. Here the scan's grain and its mouldings' shade are kept.
    "panelling": ("wooden_panels", 2048, {"plain": (0.86, 0.55, 1.0), "matte": True}),
    # The same scan a quarter turn round: its panels stand, 0.42 m wide and 1.05 m high (ADR 0217).
    "panelling_tall": (
        "wooden_panels",
        2048,
        {"plain": (0.86, 0.55, 1.0), "matte": True, "turn": True},
    ),
}


def fetch(cache, name, which, res):
    """One map of a Poly Haven texture, downloaded once into the cache."""
    path = os.path.join(cache, f"{name}_{which}_{res}.jpg")
    if not os.path.exists(path):
        url = SOURCE.format(res=res, name=name, map=which)
        request = urllib.request.Request(url, headers={"User-Agent": AGENT})
        with urllib.request.urlopen(request) as answer, open(path + ".part", "wb") as out:
            out.write(answer.read())
        os.replace(path + ".part", path)
        print("fetched", url)
    return Image.open(path)


def sized(image, size):
    return image if image.size == (size, size) else image.resize((size, size), Image.LANCZOS)


def mean(band):
    histogram = band.histogram()
    return sum(level * count for level, count in enumerate(histogram)) / max(1, sum(histogram))


def plain(base, level, swing, top):
    """A base colour as its luminance about a level, SWING of its swings kept and its lights
    rolled off softly to TOP: a finish to tint, the scan giving its figure."""
    grey = base.convert("L")
    centre = max(1.0, mean(grey))

    def shade(value):
        light = level * (1.0 + swing * (value - centre) / centre)
        if light > level and top > level:
            light = level + (top - level) * math.tanh((light - level) / (top - level))
        return max(0, min(255, int(255.0 * light + 0.5)))

    grey = grey.point(shade)
    return Image.merge("RGB", (grey, grey, grey))


def turned(image):
    return image.transpose(Image.ROTATE_90)


def turned_normal(normal):
    """A normal map a quarter turn round with its picture: what pointed right points up."""
    red, green, blue = turned(normal).split()
    return Image.merge("RGB", (ImageChops.invert(green), red, blue))


def pack(cache, out, name, source, size, options):
    res = "2k" if size > 1024 else "1k"
    base = sized(fetch(cache, source, "diff", res).convert("RGB"), size)
    normal = sized(fetch(cache, source, "nor_gl", res).convert("RGB"), size)
    arm = sized(fetch(cache, source, "arm", res).convert("RGB"), size)
    if options.get("turn"):
        base, normal, arm = turned(base), turned_normal(normal), turned(arm)
    if "plain" in options:
        base = plain(base, *options["plain"])
    occlusion, roughness, metal = arm.split()
    if options.get("matte"):
        metal = Image.new("L", arm.size, 0)
    # Six bits of occlusion and of roughness are all a scan's noise holds, and pack far smaller.
    step = lambda value: (value // 4) * 4 + 2  # noqa: E731
    folder = os.path.join(out, name)
    os.makedirs(folder, exist_ok=True)
    for entry in os.listdir(folder):
        os.remove(os.path.join(folder, entry))
    base.save(os.path.join(folder, "base_color.jpg"), quality=92, subsampling=0)
    normal.save(os.path.join(folder, "normal.jpg"), quality=95, subsampling=0)
    # Stepped as the Unity port's packing stepped its mask (smoothness, then turned to roughness
    # here), so a set packed in either place comes out the same ORM.
    rough = ImageChops.invert(ImageChops.invert(roughness).point(step))
    Image.merge("RGB", (occlusion.point(step), rough, metal.point(step))).save(
        os.path.join(folder, "orm.png"), optimize=True
    )
    print("textures: %s - packed from %s at %d" % (name, source, size))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--out", default=os.path.join(REPO, "assets", "textures"))
    parser.add_argument("--cache", default=os.path.join(REPO, "target", "texture-fetch"))
    parser.add_argument("--list", action="store_true", help="print the set names and stop")
    parser.add_argument("only", nargs="*", help="the sets to pack; all of them when none is named")
    args = parser.parse_args()
    if args.list:
        print("\n".join(sorted(SETS)))
        return 0
    missing = [name for name in args.only if name not in SETS]
    if missing:
        print("textures: FAIL - not packed here: " + ", ".join(missing), file=sys.stderr)
        return 1
    os.makedirs(args.cache, exist_ok=True)
    for name, (source, size, options) in SETS.items():
        if not args.only or name in args.only:
            pack(args.cache, args.out, name, source, size, options)
    return 0


if __name__ == "__main__":
    sys.exit(main())
