#!/usr/bin/env python3
"""Convert the Unity port's HDRP texture sets into glTF-style maps under assets/textures/SET/.

    python tools/convert_textures.py                 # every set
    python tools/convert_textures.py deck_planks ice # some
    python tools/convert_textures.py --list          # the sets it knows, one a line

Sources (read only), in the Unity repo (--unity, default ../sinking_ship_unity beside this repo's
main checkout):

- Assets/Art/Textures/SET/SET_{base,normal,mask}.*  the ship's scanned Poly Haven sets, packed by
  that repo's tools/fetch_textures.py: base colour sRGB, normal OpenGL (+Y, Poly Haven's nor_gl
  map), and HDRP's mask map (R metallic, G occlusion, B detail mask, A smoothness).
- Assets/Art/Figures/{person,woman}/Textures/SET_*  the figures' maps, packed for HDRP the same
  way by tools/figures/textures.py (normals OpenGL there too); written here as figure_SET.
- Assets/Art/Figures/HandsGlow.png  where a skin's hands are (an emissive mask): figure_hands_glow.
- Assets/Art/Signs/letters.png  the sign letters' glyph atlas: letters.

A set this repo packs itself from its scan (tools/pack_textures.py's SETS, ADR 0069) is left
to that tool: not listed here, not converted.

For each set it writes

    base_color.jpg|png  the base colour, sRGB, the source's bytes as they are (a JPEG is not
                        decoded and encoded again; a PNG keeps its alpha)
    normal.jpg|png      tangent-space normal in glTF's convention (+Y up, OpenGL): the sources
                        are OpenGL already, so the bytes are kept; a set listed in DIRECTX would
                        have its green channel inverted
    orm.png             glTF's occlusion/roughness/metal: R occlusion (mask G), G roughness
                        (1 - mask A, smoothness), B metallic (mask R); the detail mask is dropped
    emissive.png        figure_hands_glow only
    detail_hdrp.png     an HDRP detail map kept as it is (R albedo, G normal y, B smoothness,
                        A normal x): macro, ripples - glTF has no detail maps; the engine may use it
    trail.png           smoke's flip-book of puffs, kept as it is

Needs Pillow (pip install --user pillow). Pure Python otherwise; one process converts the sets
it is given in turn (tools/export_assets.py runs several side by side).
"""

import argparse
import os
import shutil
import sys

from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, ".."))
sys.path.insert(0, HERE)
from pack_textures import SETS as PACKED_HERE  # noqa: E402

# Sets whose normals are DirectX (-Y) and must be flipped into glTF's +Y. None: Poly Haven's nor_gl
# maps (fetch_textures.py) and tools/figures/textures.py are both OpenGL.
DIRECTX = set()


def default_unity():
    """../sinking_ship_unity beside the main checkout (this may run from a worktree inside it)."""
    probe = REPO
    for _ in range(6):
        candidate = os.path.join(os.path.dirname(probe), "sinking_ship_unity")
        if os.path.isdir(os.path.join(candidate, "Assets", "Art")):
            return candidate
        probe = os.path.dirname(probe)
    return os.path.join(os.path.dirname(REPO), "sinking_ship_unity")


def sources(unity):
    """{set name: {map kind: source path}} of every set the Unity repo has."""
    art = os.path.join(unity, "Assets", "Art")
    found = {}
    folder = os.path.join(art, "Textures")
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if not os.path.isdir(path) or name in PACKED_HERE:
            continue
        maps = {}
        for entry in sorted(os.listdir(path)):
            stem, extension = os.path.splitext(entry)
            if extension.lower() not in (".jpg", ".png") or not stem.startswith(name + "_"):
                continue
            maps[stem[len(name) + 1 :]] = os.path.join(path, entry)
        if maps:
            found[name] = maps
    for figure in ("person", "woman"):
        folder = os.path.join(art, "Figures", figure, "Textures")
        if not os.path.isdir(folder):
            continue
        for entry in sorted(os.listdir(folder)):
            stem, extension = os.path.splitext(entry)
            if extension.lower() not in (".jpg", ".png"):
                continue
            texture_set, _, kind = stem.rpartition("_")
            found.setdefault("figure_" + texture_set, {})[kind] = os.path.join(folder, entry)
    glow = os.path.join(art, "Figures", "HandsGlow.png")
    if os.path.exists(glow):
        found["figure_hands_glow"] = {"emissive": glow}
    letters = os.path.join(art, "Signs", "letters.png")
    if os.path.exists(letters):
        found["letters"] = {"base": letters}
    return found


def check_not_pointer(path):
    with open(path, "rb") as handle:
        head = handle.read(64)
    if head.startswith(b"version https://git-lfs"):
        raise RuntimeError(
            "%s is a Git LFS pointer, not the file: git lfs pull in the Unity repo" % path
        )


def copy_as(source, folder, stem):
    """The source's bytes under a new name, its extension kept; checked to decode."""
    extension = os.path.splitext(source)[1].lower()
    target = os.path.join(folder, stem + extension)
    with Image.open(source) as image:
        image.verify()
    shutil.copyfile(source, target)
    return target


def normal_map(source, folder, flip):
    if not flip:
        return copy_as(source, folder, "normal")
    with Image.open(source) as image:
        red, green, blue = image.convert("RGB").split()
        target = os.path.join(folder, "normal.png")
        Image.merge("RGB", (red, ImageChops.invert(green), blue)).save(target, optimize=True)
    return target


def orm_map(source, folder):
    """HDRP mask (R metal, G occlusion, B detail mask, A smoothness) -> glTF ORM (R occl, G rough, B metal)."""
    with Image.open(source) as image:
        if image.mode != "RGBA":
            image = image.convert("RGBA")
        metal, occlusion, _detail, smoothness = image.split()
        target = os.path.join(folder, "orm.png")
        Image.merge("RGB", (occlusion, ImageChops.invert(smoothness), metal)).save(
            target, optimize=True
        )
    return target


def convert(name, maps, out):
    folder = os.path.join(out, name)
    os.makedirs(folder, exist_ok=True)
    for entry in os.listdir(folder):
        os.remove(os.path.join(folder, entry))
    written = []
    for kind, source in sorted(maps.items()):
        check_not_pointer(source)
        if kind == "base":
            written.append(copy_as(source, folder, "base_color"))
        elif kind == "normal":
            written.append(normal_map(source, folder, name in DIRECTX))
        elif kind == "mask":
            written.append(orm_map(source, folder))
        elif kind == "emissive":
            written.append(copy_as(source, folder, "emissive"))
        elif kind == "detail":
            written.append(copy_as(source, folder, "detail_hdrp"))
        else:
            written.append(copy_as(source, folder, kind))
    size = sum(os.path.getsize(path) for path in written)
    print(
        "textures: %s - %s (%.1f MB)"
        % (name, ", ".join(os.path.basename(path) for path in written), size / 1e6)
    )
    return written


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--unity", default=default_unity())
    parser.add_argument("--out", default=os.path.join(REPO, "assets", "textures"))
    parser.add_argument("--list", action="store_true", help="print the set names and stop")
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    found = sources(args.unity)
    if args.list:
        print("\n".join(sorted(found)))
        return 0
    missing = [name for name in args.only if name not in found]
    if missing:
        here = [name for name in missing if name in PACKED_HERE]
        said = (
            "packed by tools/pack_textures.py: " + ", ".join(here)
            if here
            else "no such set: " + ", ".join(missing)
        )
        print("textures: FAIL - " + said, file=sys.stderr)
        return 1
    for name in sorted(found):
        if not args.only or name in args.only:
            convert(name, found[name], args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
