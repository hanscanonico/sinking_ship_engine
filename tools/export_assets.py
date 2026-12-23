#!/usr/bin/env python3
"""Re-export the Unity port's art for the engine: textures, models and figures, then check them.

    python tools/export_assets.py                    # everything
    python tools/export_assets.py lamps doors person # some models, figures or texture sets by name
    python tools/export_assets.py models             # a whole kind: models, figures, textures
    python tools/export_assets.py --jobs 3 --blender "C:/Program Files/Blender Foundation/Blender 4.5/blender.exe"

1. Texture sets (tools/convert_textures.py, plain Python + Pillow; the few packed here from their
   scans, tools/pack_textures.py, fetched once into target/texture-fetch) -> assets/textures/SET/,
   all of them when nothing is named or when assets/textures is empty, else only the sets named.
2. Each model's and figure's .blend (tools/export_gltf.py inside headless Blender 4.5) ->
   assets/models/NAME.glb and assets/figures/NAME.glb; those with a source in this repo from it
   (art/models/NAME/NAME.blend, built by tools/models/NAME.py; art/figures/NAME/NAME.blend, the
   port's reworked by tools/figures/rework.py, ADR 0333). A model with a cell in the wear atlas
   (gltf_art.WEAR_CELLS, ADR 0068) bakes its wear there too, into target/wear/NAME.png, and the
   tiles baked are set into assets/textures/fittings_wear/wear.png, the rest of it kept.
3. tools/check_gltf.py over every GLB there, and assets/manifest.json written again from them.

Up to --jobs (6) processes at a time, each step's in parallel. Each job's output is kept in
target/export-logs/NAME.log. Ends on "export: PASS", or "export: FAIL" with what failed.
Sources are only read: the Unity repo (--unity, default ../sinking_ship_unity beside the main
checkout) is never written to.
"""

import argparse
import concurrent.futures
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, ".."))
sys.path.insert(0, HERE)
import gltf_art  # noqa: E402
from convert_textures import default_unity  # noqa: E402
from convert_textures import sources as texture_sources  # noqa: E402
from pack_textures import SETS as PACKED_HERE  # noqa: E402
from PIL import Image  # noqa: E402

BLENDER_45 = r"C:\Program Files\Blender Foundation\Blender 4.5\blender.exe"
ASSETS = os.path.join(REPO, "assets")
LOGS = os.path.join(REPO, "target", "export-logs")
WEAR_TILES = os.path.join(REPO, "target", "wear")
WEAR_ATLAS = os.path.join(ASSETS, "textures", gltf_art.WEAR_SET, gltf_art.WEAR_MAP + ".png")


def find_blender(given):
    if given:
        return given
    if os.path.exists(BLENDER_45):
        return BLENDER_45
    if os.environ.get("BLENDER"):
        return os.environ["BLENDER"]
    raise SystemExit(
        "export: FAIL - no Blender: give --blender (4.5 LTS, which the Unity repo used)"
    )


def blends(unity, kind):
    """{name: .blend path} of every model or figure the Unity repo has."""
    folder = os.path.join(unity, "Assets", "Art", kind)
    found = {}
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name, "Source~", name + ".blend")
        if os.path.exists(path):
            found[name] = path
    return found


def made_here(kind):
    """{name: .blend path} of every model or figure with its source here (art/KIND/NAME/NAME.blend)."""
    folder = os.path.join(REPO, "art", kind)
    found = {}
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        path = os.path.join(folder, name, name + ".blend")
        if os.path.exists(path):
            found[name] = path
    return found


def check_blend(path):
    with open(path, "rb") as handle:
        head = handle.read(64)
    if head.startswith(b"version https://git-lfs"):
        raise RuntimeError("%s is a Git LFS pointer: git lfs pull in the Unity repo" % path)
    if not (head.startswith(b"BLENDER") or head[:2] == b"\x28\xb5" or head[:2] == b"\x1f\x8b"):
        raise RuntimeError("%s is no .blend" % path)


def run(name, command):
    """One job: its output to its log; (name, ok, seconds, tail of the log)."""
    os.makedirs(LOGS, exist_ok=True)
    log = os.path.join(LOGS, name + ".log")
    started = time.time()
    environment = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")
    with open(log, "w", encoding="utf-8", errors="replace") as out:
        out.write(" ".join('"%s"' % part if " " in part else part for part in command) + "\n")
        out.flush()
        result = subprocess.run(
            command, check=False, stdout=out, stderr=subprocess.STDOUT, cwd=REPO, env=environment
        )
    with open(log, encoding="utf-8", errors="replace") as handle:
        lines = handle.read().splitlines()
    ok = result.returncode == 0 and not any(
        line.startswith("export: FAIL") or line.startswith("textures: FAIL") for line in lines
    )
    if ok and command[-1].endswith(".glb"):
        ok = os.path.exists(command[-1])
    said = [line for line in lines if line.startswith(("export:", "textures:"))]
    return name, ok, time.time() - started, said if ok else lines[-25:]


def pool(jobs, width):
    failed = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=width) as executor:
        futures = [executor.submit(run, name, command) for name, command in jobs]
        for future in concurrent.futures.as_completed(futures):
            name, ok, seconds, lines = future.result()
            print("%s %s (%.0f s)" % ("ok  " if ok else "FAIL", name, seconds), flush=True)
            for line in lines:
                if ok and "lost in glTF" in line:
                    continue
                print("     " + line, flush=True)
            if not ok:
                failed.append(name)
    return failed


def wear_tile(name):
    return os.path.join(WEAR_TILES, name + ".png")


def set_wear(models):
    """The models' tiles just baked set into the wear atlas, each in its cell; the atlas as it
    was elsewhere, or neutral where there was none. Gives the models set in."""
    size = gltf_art.WEAR_SIZE
    if os.path.exists(WEAR_ATLAS):
        with Image.open(WEAR_ATLAS) as old:
            atlas = old.convert("RGB")
        if atlas.size != (size, size):
            raise RuntimeError(
                "%s is %s, not %d square: bake every model again" % (WEAR_ATLAS, atlas.size, size)
            )
    else:
        atlas = Image.new("RGB", (size, size), gltf_art.WEAR_NEUTRAL)
    done = []
    for name in models:
        cell = gltf_art.wear_cell(name)
        if cell is None or not os.path.exists(wear_tile(name)):
            continue
        left, top, edge = cell
        with Image.open(wear_tile(name)) as tile:
            if tile.size != (edge, edge):
                raise RuntimeError(
                    "%s is %s, its cell %d square" % (wear_tile(name), tile.size, edge)
                )
            atlas.paste(tile.convert("RGB"), (left, top))
        done.append(name)
    left, top, edge = gltf_art.WEAR_NEUTRAL_CELL
    plain = Image.new("RGB", (edge, edge), gltf_art.WEAR_NEUTRAL)
    ramp = Image.new("RGB", (gltf_art.WEAR_RAMP[2],) * 2)
    ramp.putdata(gltf_art.wear_ramp())
    plain.paste(ramp, gltf_art.WEAR_RAMP[:2])
    box = (left, top, left + edge, top + edge)
    drawn = atlas.crop(box).tobytes() != plain.tobytes()
    atlas.paste(plain, (left, top))
    if done or drawn or not os.path.exists(WEAR_ATLAS):
        os.makedirs(os.path.dirname(WEAR_ATLAS), exist_ok=True)
        atlas.save(WEAR_ATLAS, optimize=True)
    return done


def manifest(unity):
    """assets/manifest.json from every GLB and texture set on disk."""
    out = {
        "about": "Written by tools/export_assets.py from the GLBs in assets/; see assets/SOURCES.md for provenance.",
        "conventions": {
            "up": "+Y",
            "units": "metres",
            "handedness": "right",
            "blender_to_gltf": "Blender (x, y, z) is glTF (x, z, -y); a model part standing out of a wall toward Blender -Y stands toward +Z",
            "models": "node PART (the part's pivot, identity transform) > node PART.FINISH > mesh PART.FINISH, in part space",
            "figures": "armature Rig with its meshes (PART and PART_LOD1), rest T-pose facing +Z, animations named for each FigureMove",
            "textures": "external files, URIs relative to the GLB: ../textures/SET/{base_color,normal,orm}.*; ORM = R occlusion, G roughness, B metallic",
            "uv": "model UVs are metres; a material's KHR_texture_transform tiles its set extras.tile_metres wide",
            "wear": "a model's TEXCOORD_1 lies in its cell of textures/fittings_wear/wear.png (wear_cells, pixels from the top left): R occlusion, G edge wear, B grime; (0, 0) reads none; a model of wear_by_corner reads the ramp at wear_ramp instead, R rising to the right and B downward",
            "wear_cells": {name: list(cell) for name, cell in sorted(gltf_art.WEAR_CELLS.items())},
            "wear_ramp": list(gltf_art.WEAR_RAMP),
            "wear_by_corner": sorted(gltf_art.WEAR_BY_CORNER),
        },
        "models": {},
        "figures": {},
        "texture_sets": {},
    }
    for kind in ("models", "figures"):
        folder = os.path.join(ASSETS, kind)
        if not os.path.isdir(folder):
            continue
        for entry in sorted(os.listdir(folder)):
            if not entry.endswith(".glb"):
                continue
            path = os.path.join(folder, entry)
            doc, _ = gltf_art.read_glb(path)
            info = {
                "file": kind + "/" + entry,
                "bytes": os.path.getsize(path),
                "source": doc.get("asset", {}).get("extras", {}).get("source"),
            }
            info.update(gltf_art.stats(doc))
            info["lost_in_gltf"] = {
                m["name"]: m["extras"]["lost_in_gltf"]
                for m in doc.get("materials", [])
                if m.get("extras", {}).get("lost_in_gltf")
            }
            out[kind][entry[:-4]] = info
    folder = os.path.join(ASSETS, "textures")
    if os.path.isdir(folder):
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if os.path.isdir(path):
                files = sorted(os.listdir(path))
                out["texture_sets"][name] = {
                    "files": ["textures/%s/%s" % (name, entry) for entry in files],
                    "bytes": sum(os.path.getsize(os.path.join(path, entry)) for entry in files),
                }
    target = os.path.join(ASSETS, "manifest.json")
    with open(target, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(out, handle, indent=1, sort_keys=False)
        handle.write("\n")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--unity", default=default_unity())
    parser.add_argument("--blender")
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument(
        "names", nargs="*", help="models, figures or texture sets; or models, figures, textures"
    )
    args = parser.parse_args()
    started = time.time()
    width = max(1, min(6, args.jobs))

    models = blends(args.unity, "Models")
    ours = made_here("models")
    clash = set(ours) & set(models)
    if clash:
        print("export: in the Unity repo too, ours taken: %s" % ", ".join(sorted(clash)))
    models.update(ours)
    figures = blends(args.unity, "Figures")
    figures.update(made_here("figures"))
    sets = sorted(set(texture_sources(args.unity)) | set(PACKED_HERE))
    names = set(args.names)
    unknown = names - set(models) - set(figures) - set(sets) - {"models", "figures", "textures"}
    if unknown:
        print("export: FAIL - nothing is named %s" % ", ".join(sorted(unknown)))
        return 1
    everything = not names
    want_models = [n for n in models if everything or n in names or "models" in names]
    want_figures = [n for n in figures if everything or n in names or "figures" in names]
    textures_dir = os.path.join(ASSETS, "textures")
    empty = not os.path.isdir(textures_dir) or not os.listdir(textures_dir)
    want_sets = [n for n in sets if everything or empty or n in names or "textures" in names]
    library = os.path.join(args.unity, "Assets", "Art", "Figures", "moves", "UAL1_Standard.fbx")
    person = figures.get("person")

    failed = []
    if want_sets:
        print("export: %d texture sets, %d at a time" % (len(want_sets), width), flush=True)
        python = sys.executable
        jobs = [
            (
                "textures-" + name,
                [python, os.path.join(HERE, "pack_textures.py"), name]
                if name in PACKED_HERE
                else [
                    python,
                    os.path.join(HERE, "convert_textures.py"),
                    "--unity",
                    args.unity,
                    name,
                ],
            )
            for name in want_sets
        ]
        failed += pool(jobs, width)
    if want_models or want_figures:
        blender = find_blender(args.blender)
        jobs = []
        for kind, table, wanted in (
            ("figures", figures, want_figures),
            ("models", models, want_models),
        ):
            for name in wanted:
                check_blend(table[name])
                command = [
                    blender,
                    "-b",
                    "--factory-startup",
                    table[name],
                    "-P",
                    os.path.join(HERE, "export_gltf.py"),
                    "--",
                    "--textures",
                    textures_dir,
                ]
                if kind == "figures":
                    command += ["--library", library, "--person", person]
                elif gltf_art.wear_cell(name):
                    if os.path.exists(wear_tile(name)):
                        os.remove(wear_tile(name))
                    command += ["--wear", wear_tile(name)]
                command += ["--out", os.path.join(ASSETS, kind, name + ".glb")]
                jobs.append((name, command))
        print(
            "export: %d models and %d figures with %s, %d at a time"
            % (len(want_models), len(want_figures), blender, width),
            flush=True,
        )
        failed += pool(jobs, width)
        try:
            baked = set_wear(want_models)
            if baked:
                print(
                    "export: wear of %d models set into %s"
                    % (len(baked), os.path.relpath(WEAR_ATLAS, REPO)),
                    flush=True,
                )
        except RuntimeError as error:
            print("export: FAIL - %s" % error)
            failed.append("wear")

    checker = subprocess.run(
        [sys.executable, os.path.join(HERE, "check_gltf.py")],
        check=False,
        cwd=REPO,
        env=dict(os.environ, PYTHONIOENCODING="utf-8"),
    )
    if checker.returncode != 0:
        failed.append("check_gltf")
    made = manifest(args.unity)
    size = sum(
        info["bytes"] for kind in ("models", "figures") for info in made[kind].values()
    ) + sum(info["bytes"] for info in made["texture_sets"].values())
    print(
        "export: %d models, %d figures, %d animations, %d texture sets, %.1f MB in assets/ (%.0f s)"
        % (
            len(made["models"]),
            len(made["figures"]),
            sum(len(info.get("animations", [])) for info in made["figures"].values()),
            len(made["texture_sets"]),
            size / 1e6,
            time.time() - started,
        )
    )
    if failed:
        print(
            "export: FAIL - %d failed: %s (logs in target/export-logs)"
            % (len(failed), ", ".join(sorted(failed)))
        )
        return 1
    print("export: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
