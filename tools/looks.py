#!/usr/bin/env python3
"""The game's look held to a baseline: a fixed set of shots taken by the game itself
(`last_one_dry --shot`), each compared with the same shot taken before, pixel by pixel.

    python tools/looks.py                  # take every shot into looks-out/now, compare with the baseline
    python tools/looks.py --only titanic   # the shots whose names hold a word
    python tools/looks.py --accept         # the shots just taken become the baseline
    python tools/looks.py --list           # the shots, and what each is

Uses the GPU: run it alone (one GPU process at a time). Needs a release build
(`cargo build --release -p last_one_dry`) and Pillow (tools/requirements.txt).

The baseline is looks/baseline, tracked in git (its PNGs in LFS), so every checkout compares
with the same accepted shots. While it holds none, looks-out/baseline (untracked, from before)
is used instead, with a warning; --accept always writes looks/baseline.

For every shot it writes the picture, a difference picture where it moved (looks-out/diff),
and in looks-out/report.md a line: how much of the frame changed (pixels off by more than
`--tolerance` in any channel) and how far on average. The shots are deterministic, so by
default a single pixel changed marks a shot CHANGED (`--fail P` allows P percent); the run
ends on "looks: SAME" or "looks: CHANGED n of m". A contact sheet of every shot taken goes to
looks-out/sheet.png. A changed look is not wrong in itself: look at the pictures, then
--accept the ones meant.
"""

import argparse
import os
import subprocess
import sys
import time

from PIL import Image, ImageChops, ImageDraw, ImageStat

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "looks", "baseline")
EXE = os.path.join(ROOT, "target", "release", "last_one_dry.exe" if os.name == "nt" else "last_one_dry")

# Name, the arguments after `--shot PATH`, and what it shows. The match is stepped `--ticks`
# ticks on the seed given, so a shot shows the same moment of the same match every time.
SHOTS = [
    ("titanic-menu", ["--ship", "titanic"], "her from outside, before a match"),
    ("titanic-deck", ["--ship", "titanic", "--ticks", "200"], "the boat deck from seat 0's eyes"),
    ("titanic-outside-sinking", ["--ship", "titanic", "--ticks", "9000", "--outside"], "her down by the head, from outside"),
    ("titanic-engine-room", ["--ship", "titanic", "--ticks", "200", "--room", "engine room"], "an engine room: lamps, fittings"),
    ("titanic-smoking", ["--ship", "titanic", "--ticks", "200", "--room", "smoking"], "the smoking room: panelling, lamps"),
    ("titanic-near-seat", ["--ship", "titanic", "--ticks", "300", "--near", "3"], "a person close up"),
    ("titanic-crowd", ["--ship", "titanic", "--seats", "128", "--ticks", "300", "--outside"], "Crowd mode from outside"),
    ("steamer-deck", ["--ship", "steamer", "--ticks", "200"], "the steamer from seat 0's eyes"),
    ("steamer-late", ["--ship", "steamer", "--ticks", "4000", "--outside"], "the steamer late in her sinking"),
    ("trawler-hold", ["--ship", "trawler", "--ticks", "200", "--room", "fish hold"], "the trawler's fish hold"),
    ("tug-deck", ["--ship", "tug", "--seats", "6", "--ticks", "200"], "the tug"),
    ("barque-deck", ["--ship", "barque", "--ticks", "200"], "the barque"),
    ("ferry-car-deck", ["--ship", "ferry", "--ticks", "200"], "the ferry"),
    ("freighter-deck", ["--ship", "freighter", "--ticks", "200"], "the freighter"),
    ("small-titanic-deck", ["--ship", "small_titanic", "--ticks", "200"], "the small Titanic"),
    ("titanic-dusk", ["--ship", "titanic", "--ticks", "200", "--sun", "4"], "the boat deck at dusk"),
    ("titanic-night", ["--ship", "titanic", "--ticks", "9000", "--outside", "--time=night"], "her down by the head at night, every lamp lit"),
]


def take(name, args, out):
    path = os.path.join(out, name + ".png")
    started = time.time()
    run = subprocess.run([EXE, "--shot", path, *args], cwd=ROOT, capture_output=True, text=True,
                         encoding="utf-8", errors="replace", timeout=600)
    if run.returncode != 0 or not os.path.exists(path):
        tail = "\n".join((run.stdout + run.stderr).strip().splitlines()[-6:])
        return None, f"failed ({run.returncode}): {tail}"
    return path, f"{time.time() - started:.1f} s"


def compare(now, before, tolerance):
    """Every pixel: the share of the frame off by more than `tolerance` in any channel, the
    mean difference, and the shot dimmed with what moved in red."""
    a = Image.open(now).convert("RGB")
    b = Image.open(before).convert("RGB")
    if a.size != b.size:
        return None, None, None, None
    diff = ImageChops.difference(a, b)
    r, g, bl = diff.split()
    mask = ImageChops.lighter(r, ImageChops.lighter(g, bl)).point(lambda v: 255 if v > tolerance else 0)
    off = mask.histogram()[255]
    mean = sum(ImageStat.Stat(diff).mean) / 3
    shown = Image.blend(a, Image.new("RGB", a.size, (0, 0, 0)), 0.6)
    shown.paste(Image.new("RGB", a.size, (255, 40, 40)), (0, 0), mask)
    return 100.0 * off / (a.size[0] * a.size[1]), off, mean, shown


def is_lfs_pointer(path):
    with open(path, "rb") as f:
        return f.read(40).startswith(b"version https://git-lfs")


def baseline_dir(out):
    """looks/baseline once it holds a shot, else the untracked looks-out/baseline of before."""
    if os.path.isdir(BASELINE) and any(n.endswith(".png") for n in os.listdir(BASELINE)):
        return BASELINE
    old = os.path.join(out, "baseline")
    print(f"warning: {os.path.relpath(BASELINE, ROOT)} is empty; comparing with {old} "
          "(untracked: --accept to fill the tracked one)")
    return old


def sheet(paths, out):
    if not paths:
        return
    w, h, cols = 480, 270, 4
    rows = (len(paths) + cols - 1) // cols
    canvas = Image.new("RGB", (w * cols, h * rows), (20, 20, 20))
    draw = ImageDraw.Draw(canvas)
    for i, (name, path) in enumerate(paths):
        im = Image.open(path).convert("RGB").resize((w, h))
        x, y = (i % cols) * w, (i // cols) * h
        canvas.paste(im, (x, y))
        draw.rectangle([x, y + h - 18, x + w, y + h], fill=(0, 0, 0))
        draw.text((x + 4, y + h - 16), name, fill=(255, 255, 255))
    canvas.save(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", help="the shots whose names hold this word")
    parser.add_argument("--accept", action="store_true", help="the shots just taken become the baseline")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--out", default=os.path.join(ROOT, "looks-out"))
    parser.add_argument("--tolerance", type=int, default=24, help="a channel off by more than this counts (0-255)")
    parser.add_argument("--fail", type=float, default=0.0,
                        help="percent of the frame that may change before a shot is marked (default: none)")
    args = parser.parse_args()

    shots = [s for s in SHOTS if not args.only or args.only in s[0]]
    if args.list:
        for name, a, what in shots:
            print(f"{name:26} {what}   ({' '.join(a)})")
        return 0
    now_dir, diff_dir = (os.path.join(args.out, d) for d in ("now", "diff"))
    if args.accept:
        os.makedirs(BASELINE, exist_ok=True)
        for name, _, _ in shots:
            src = os.path.join(now_dir, name + ".png")
            if os.path.exists(src):
                os.replace(src, os.path.join(BASELINE, name + ".png"))
                print(f"accepted {name}")
        print(f"into {os.path.relpath(BASELINE, ROOT)}: commit it with the change it shows")
        return 0
    if not os.path.exists(EXE):
        print(f"no game at {EXE}: cargo build --release -p last_one_dry")
        return 2
    for d in (now_dir, diff_dir):
        os.makedirs(d, exist_ok=True)
    base_dir = baseline_dir(args.out)
    lines = ["# Looks", "", f"{time.strftime('%Y-%m-%d %H:%M')}", "",
             "| shot | took | changed | mean off | |", "|---|---:|---:|---:|---|"]
    taken, changed, failed = [], 0, 0
    for name, a, what in shots:
        path, took = take(name, a, now_dir)
        if path is None:
            failed += 1
            print(f"{name}: {took}")
            lines.append(f"| {name} | FAILED | | | {took.splitlines()[-1] if took else ''} |")
            continue
        taken.append((name, path))
        before = os.path.join(base_dir, name + ".png")
        if not os.path.exists(before):
            print(f"{name}: {took}, no baseline")
            lines.append(f"| {name} | {took} | | | no baseline |")
            continue
        if is_lfs_pointer(before):
            print(f"{name}: the baseline is an LFS pointer: git lfs pull")
            return 2
        share, off, mean, shown = compare(path, before, args.tolerance)
        if share is None:
            lines.append(f"| {name} | {took} | | | another size |")
            changed += 1
            continue
        shown.save(os.path.join(diff_dir, name + ".png"))
        mark = "CHANGED" if off and share >= args.fail else ""
        changed += bool(mark)
        print(f"{name}: {took}, {share:.2f}% changed ({off} px), mean {mean:.2f} {mark}")
        lines.append(f"| {name} | {took} | {share:.2f}% ({off} px) | {mean:.2f} | {mark} |")
    sheet(taken, os.path.join(args.out, "sheet.png"))
    with open(os.path.join(args.out, "report.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    if failed:
        print(f"looks: FAILED {failed} of {len(shots)}")
        return 1
    if changed:
        print(f"looks: CHANGED {changed} of {len(shots)}")
        return 1
    print("looks: SAME")
    return 0


if __name__ == "__main__":
    sys.exit(main())
