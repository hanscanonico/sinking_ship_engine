#!/usr/bin/env python3
"""The game's look held to a baseline: a fixed set of shots taken by the game itself
(`last_one_dry --shot`), each compared with the same shot taken before, pixel by pixel.

    python tools/looks.py                  # take every shot into looks-out/now, compare with the baseline
    python tools/looks.py --only titanic   # the shots whose names hold a word
    python tools/looks.py --go-on          # after a run cut off: only the shots it did not take
    python tools/looks.py --accept         # the changed shots just taken become the baseline
    python tools/looks.py --list           # the shots, and what each is
    python tools/looks.py --compare-only   # compare the shots already in looks-out/now (CPU, no game)

Builds the game first, by the `play` profile (ADR 0360: the pictures are `release`'s to the
pixel), and takes the shots with a copy of it, so building on meanwhile is safe; `--exe PATH`
takes them with a game already built. A ship's shots come from one launch, which loads her once
(ADR 0365); one that differs from the baseline is taken again by a launch of its own, and that
picture is the one kept and compared. Uses the GPU and needs Pillow (tools/requirements.txt).
--compare-only needs neither the GPU nor the game: it redoes the report from the shots last taken.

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

Each changed shot gets a line more: the pixels over the tolerance, their box, the largest
channel difference and in how many separate regions; and a close-up, looks-out/close/NAME.png:
the box (padded) as baseline | new | difference amplified, at most 1200 px wide, cheap to
look at. Changes scattered over the frame are said so, and the densest part is shown.
"""

import argparse
import hashlib
import os
import subprocess
import sys
import time
from dataclasses import dataclass

import built_game
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "looks", "baseline")

# Name, the arguments after `--shot PATH`, and what it shows. The match is stepped `--ticks`
# ticks on the seed given, so a shot shows the same moment of the same match every time.
SHOTS = [
    ("titanic-menu", ["--ship", "titanic"], "her from outside, before a match"),
    ("titanic-deck", ["--ship", "titanic", "--ticks", "200"], "the boat deck from seat 0's eyes"),
    (
        "titanic-outside-sinking",
        ["--ship", "titanic", "--ticks", "9000", "--outside"],
        "her down by the head, from outside",
    ),
    (
        "titanic-boats",
        ["--ship", "titanic", "--ticks", "200", "--eye", "46.5,10.6,8.2,30,9.4,12.2"],
        "her boats under their davits, the houses beside them",
    ),
    (
        "titanic-engine-room",
        ["--ship", "titanic", "--ticks", "200", "--room", "engine room"],
        "an engine room: lamps, fittings",
    ),
    (
        "titanic-smoking",
        ["--ship", "titanic", "--ticks", "200", "--eye", "-46.5,7.12,-8.6,-62,6.4,0"],
        "the first-class smoking room: leather, stained glass, its hearth far off",
    ),
    (
        "titanic-dining",
        ["--ship", "titanic", "--ticks", "200", "--room", "first-class dining"],
        "the dining saloon: loose tables laid, chairs, her carpet",
    ),
    (
        "titanic-restaurant",
        ["--ship", "titanic", "--ticks", "200", "--room", "restaurant"],
        "the restaurant: its wall mirrors showing the room",
    ),
    (
        "titanic-lifts",
        ["--ship", "titanic", "--ticks", "330", "--eye", "40.6,-1.6,1.3,37.6,-1.9,0"],
        "the first class's lifts on D deck: their front, a car behind its gate",
    ),
    (
        "titanic-staircase",
        ["--ship", "titanic", "--ticks", "200", "--eye", "28.2,7.12,5.6,34.6,6.9,-0.6"],
        "the grand staircase on A deck: its oak, its clock, the lino",
    ),
    (
        "titanic-lounge",
        ["--ship", "titanic", "--ticks", "200", "--eye", "-14.4,7.12,-8.2,1,6.6,4"],
        "the first-class lounge: carved oak, a panelled plaster deckhead",
    ),
    (
        "titanic-reception",
        ["--ship", "titanic", "--ticks", "200", "--eye", "17.8,-1.57,-12.6,29,-2.1,0"],
        "the reception room on D deck: white panels, strapwork, the staircase beyond",
    ),
    (
        "titanic-corridor",
        ["--ship", "titanic", "--ticks", "200", "--eye", "-34.8,4.37,-3.7,6,4,-3.7"],
        "a first-class corridor on B deck, from end to end",
    ),
    (
        "titanic-near-seat",
        ["--ship", "titanic", "--ticks", "360", "--near", "7"],
        "a person close up",
    ),
    (
        "titanic-crowd",
        ["--ship", "titanic", "--seats", "128", "--ticks", "300", "--outside"],
        "Crowd mode from outside",
    ),
    ("steamer-deck", ["--ship", "steamer", "--ticks", "200"], "the steamer from seat 0's eyes"),
    (
        "steamer-late",
        ["--ship", "steamer", "--ticks", "4000", "--outside"],
        "the steamer late in her sinking",
    ),
    (
        "trawler-hold",
        ["--ship", "trawler", "--ticks", "200", "--room", "fish hold"],
        "the trawler's fish hold",
    ),
    (
        "tug-deck",
        ["--ship", "tug", "--seats", "6", "--ticks", "200", "--eye", "-11,1.7,-2.5,-4,1.6,0"],
        "the tug: her towing deck and the door into her casing",
    ),
    ("barque-deck", ["--ship", "barque", "--ticks", "200"], "the barque"),
    ("ferry-car-deck", ["--ship", "ferry", "--ticks", "200"], "the ferry"),
    ("freighter-deck", ["--ship", "freighter", "--ticks", "200"], "the freighter"),
    (
        "freighter-flooding",
        ["--ship", "freighter", "--ticks", "3150", "--room", "engine"],
        "the water inside her, its edge on a floor",
    ),
    (
        "titanic-dusk",
        ["--ship", "titanic", "--ticks", "200", "--sun", "4"],
        "the boat deck at dusk",
    ),
    (
        "titanic-night",
        ["--ship", "titanic", "--ticks", "9000", "--outside", "--time=night"],
        "her down by the head at night, every lamp lit",
    ),
]


# The game's exit code when another GPU process holds the lock (ADR 0070), and how long a shot
# waits for it, looking again every GPU_AGAIN seconds: another session's shots, not a failure.
GPU_HELD, GPU_WAIT, GPU_AGAIN = 3, 900, 5
waits = []  # s: how long each launch waited for its place


def launched(exe, args, timeout):
    """The game run to its end, once the GPU has a place for it."""
    started = time.time()
    while True:
        waited = time.time() - started
        run = subprocess.run(
            [exe, *args],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
        )
        if run.returncode != GPU_HELD or time.time() - started > GPU_WAIT:
            waits.append(waited)
            return run
        if waited < GPU_AGAIN:
            why = (run.stdout + run.stderr).strip().splitlines()[-1:]
            print("waiting for a place on the GPU:", *why, flush=True)
        time.sleep(GPU_AGAIN)


def made_of(exe):
    """What the pictures come from, as one line: the game, and what it reads beside it."""
    with open(exe, "rb") as f:
        seen = hashlib.file_digest(f, "sha256")
    for top in ("data", "assets"):
        for folder, folders, files in os.walk(os.path.join(ROOT, top)):
            folders.sort()
            for name in sorted(files):
                path = os.path.join(folder, name)
                at = os.stat(path)
                seen.update(f"{path} {at.st_size} {at.st_mtime_ns}\n".encode())
    return seen.hexdigest()


def kept_from(stamp, made, shots, now_dir):
    """The shots the last run took before it was cut off, by name; none if the game is another."""
    try:
        with open(stamp, encoding="utf-8") as f:
            same = f.read().strip() == made
    except OSError:
        same = False
    if not same:
        print("--go-on: the last run was of another game, or of none: every shot taken")
        return {}
    kept = {}
    for name, _, _ in shots:
        path = os.path.join(now_dir, name + ".png")
        try:
            if os.stat(path).st_mtime_ns >= os.stat(stamp).st_mtime_ns:
                load(path)  # one cut off half written does not open
                kept[name] = "kept"
        except (OSError, SyntaxError):
            continue
    print(f"--go-on: {len(kept)} of {len(shots)} kept from the last run")
    return kept


def value(args, flag):
    return args[args.index(flag) + 1] if flag in args else None


def ship_and_seats(args):
    """What a launch is made for: another count of seats makes all its people anew."""
    return value(args, "--ship"), value(args, "--seats")


def take_together(exe, shots, out):
    """One ship's shots from one launch: how long each took, by name. One missing was not taken
    (a game from before `--shots`, or one that stopped): it is for `take`."""
    ship = value(shots[0][1], "--ship")
    # Those of one moment side by side: the match is made once for them all.
    shots = sorted(shots, key=lambda s: int(value(s[1], "--ticks") or -1))
    paths = {name: os.path.join(out, name + ".png") for name, _, _ in shots}
    for path in paths.values():
        if os.path.exists(path):
            os.remove(path)
    listed = os.path.join(out, "shots.txt")
    with open(listed, "w", encoding="utf-8") as f:
        f.writelines("\t".join(["--shot", paths[name], *a]) + "\n" for name, a, _ in shots)
    before = time.time()
    try:
        launched(exe, ["--shots", listed, "--ship", ship], 600 + 60 * len(shots))
    except subprocess.TimeoutExpired:
        print(f"the {ship}'s launch went on too long: the rest one by one")
    took = {}
    for name, path in paths.items():
        if os.path.exists(path):
            done = os.path.getmtime(path)
            took[name] = f"{done - before:.1f} s"
            before = done
    return took


def take(exe, name, args, out):
    path = os.path.join(out, name + ".png")
    started = time.time()
    run = launched(exe, ["--shot", path, *args], 600)
    if run.returncode != 0 or not os.path.exists(path):
        tail = "\n".join((run.stdout + run.stderr).strip().splitlines()[-6:])
        return None, f"failed ({run.returncode}): {tail}"
    return path, f"{time.time() - started:.1f} s"


CELL = 16  # px: changes closer than a cell are one region
CLOSE_WIDTH, CLOSE_HEIGHT, GAP, LABEL, GAIN = 1200, 640, 8, 16, 8


@dataclass
class Diff:
    """Two shots of one size compared. Boxes are (x0, y0, x1, y1), x1 and y1 past the end."""

    off: int  # pixels off by more than the tolerance in any channel
    share: float  # their percent of the frame
    mean: float  # the mean difference, all channels
    max_delta: int  # the largest difference in any channel of any pixel
    box: tuple | None  # around every pixel off; None when none is
    regions: int  # separate groups of them, cells of CELL px touching
    scattered: bool  # over a quarter of the frame, in several regions
    focus: tuple | None  # what the close-up shows: the box, or its densest part if scattered
    delta: Image.Image  # L: the largest channel difference, per pixel
    mask: Image.Image  # L: 255 where off, else 0


def diff_images(now, before, tolerance):
    """`now` and `before` (RGB) compared pixel by pixel; None when their sizes differ."""
    if now.size != before.size:
        return None
    diff = ImageChops.difference(now, before)
    r, g, b = diff.split()
    delta = ImageChops.lighter(r, ImageChops.lighter(g, b))
    mask = delta.point(lambda v: 255 if v > tolerance else 0)
    off = mask.histogram()[255]
    w, h = now.size
    box = mask.getbbox()
    cells = mask.reduce(CELL)  # a cell with any pixel off is above 0
    regions = count_regions(cells)
    scattered = bool(box) and regions > 1 and (box[2] - box[0]) * (box[3] - box[1]) * 4 > w * h
    focus = densest(mask, cells) if scattered else box
    return Diff(
        off,
        100.0 * off / (w * h),
        sum(ImageStat.Stat(diff).mean) / 3,
        delta.getextrema()[1],
        box,
        regions,
        scattered,
        focus,
        delta,
        mask,
    )


def count_regions(cells):
    """Groups of non-zero cells touching (sides or corners)."""
    gw, gh = cells.size
    on = cells.tobytes()
    seen = bytearray(gw * gh)
    regions = 0
    for start in range(gw * gh):
        if not on[start] or seen[start]:
            continue
        regions += 1
        seen[start] = 1
        stack = [start]
        while stack:
            i = stack.pop()
            x, y = i % gw, i // gw
            for ny in range(max(y - 1, 0), min(y + 2, gh)):
                for nx in range(max(x - 1, 0), min(x + 2, gw)):
                    j = ny * gw + nx
                    if on[j] and not seen[j]:
                        seen[j] = 1
                        stack.append(j)
    return regions


def densest(mask, cells):
    """The box around the pixels off in the window of a quarter of the frame's width and height
    holding the most of them (cells' sums, by prefix sums)."""
    gw, gh = cells.size
    ww, wh = max(1, gw // 4), max(1, gh // 4)
    v = cells.tobytes()
    sums = [[0] * (gw + 1) for _ in range(gh + 1)]
    for y in range(gh):
        row = 0
        for x in range(gw):
            row += v[y * gw + x]
            sums[y + 1][x + 1] = sums[y][x + 1] + row
    best, at = -1, (0, 0)
    for y in range(gh - wh + 1):
        for x in range(gw - ww + 1):
            s = sums[y + wh][x + ww] - sums[y][x + ww] - sums[y + wh][x] + sums[y][x]
            if s > best:
                best, at = s, (x, y)
    x0, y0 = at[0] * CELL, at[1] * CELL
    window = (x0, y0, min(x0 + ww * CELL, mask.size[0]), min(y0 + wh * CELL, mask.size[1]))
    inner = mask.crop(window).getbbox()
    return (x0 + inner[0], y0 + inner[1], x0 + inner[2], y0 + inner[3]) if inner else window


def shown_box(box):
    x0, y0, x1, y1 = box
    return f"{x0},{y0}-{x1 - 1},{y1 - 1} ({x1 - x0}x{y1 - y0})"


def close_up(now, before, d, path, tolerance):
    """d.focus, padded and clamped, as baseline | new | difference (x GAIN, red where over the
    tolerance) side by side, scaled to fit CLOSE_WIDTH x CLOSE_HEIGHT (whole times up, at
    most 8, when small). Writes `path`; returns the picture's size."""
    x0, y0, x1, y1 = d.focus
    pad = max(12, (x1 - x0 + y1 - y0) // 8)
    w, h = now.size
    crop = (max(0, x0 - pad), max(0, y0 - pad), min(w, x1 + pad), min(h, y1 + pad))
    cw, ch = crop[2] - crop[0], crop[3] - crop[1]
    panel_w = (CLOSE_WIDTH - 2 * GAP) // 3
    scale = min(panel_w / cw, (CLOSE_HEIGHT - LABEL) / ch)
    if scale >= 1:
        scale = min(8, int(scale))
    sw, sh = max(1, int(cw * scale)), max(1, int(ch * scale))
    smooth = Image.Resampling.NEAREST if scale >= 1 else Image.Resampling.LANCZOS
    mask = d.mask.crop(crop)
    if scale < 1:  # every pixel off still shows once shrunk
        mask = mask.filter(ImageFilter.MaxFilter(2 * int(0.5 / scale) + 1))
    amp = d.delta.crop(crop).point(lambda v: min(255, v * GAIN)).convert("RGB")
    amp.paste((255, 40, 40), (0, 0), mask)
    panels = [(before, "baseline"), (now, "new"), (None, f"diff x{GAIN}, red over {tolerance}")]
    canvas = Image.new("RGB", (3 * sw + 2 * GAP, LABEL + sh), (20, 20, 20))
    draw = ImageDraw.Draw(canvas)
    for i, (im, label) in enumerate(panels):
        part = im.crop(crop).resize((sw, sh), smooth) if im else amp.resize((sw, sh), smooth)
        canvas.paste(part, (i * (sw + GAP), LABEL))
        draw.text((i * (sw + GAP) + 2, 2), label, fill=(255, 255, 255))
    canvas.save(path)
    return canvas.size


def where(path):
    """`path` from the repository's root when inside it, with forward slashes."""
    path = os.path.abspath(path)
    try:
        rel = os.path.relpath(path, ROOT)
    except ValueError:  # another drive
        rel = ".."
    return (path if rel.startswith("..") else rel).replace(os.sep, "/")


@dataclass
class Checked:
    changed: bool
    say: str | None  # the line printed (None: nothing)
    row: str  # report.md's table row
    detail: str | None = None  # a changed shot's line: box, regions, close-up


def check_shot(name, now_path, before_path, out, tolerance, fail, took):
    """One shot taken (`now_path`) against its baseline: the diff picture into out/diff, a
    close-up into out/close when changed. No game needed."""
    close = os.path.join(out, "close", name + ".png")
    if os.path.exists(close):
        os.remove(close)
    now, before = load(now_path), load(before_path)
    d = diff_images(now, before, tolerance)
    if d is None:
        size = "x".join(map(str, now.size)), "x".join(map(str, before.size))
        return Checked(
            True,
            None,
            f"| {name} | {took} | | | another size |",
            f"  {name}: another size, {size[0]} against the baseline's {size[1]}",
        )
    shown = Image.blend(now, Image.new("RGB", now.size, (0, 0, 0)), 0.6)
    shown.paste(Image.new("RGB", now.size, (255, 40, 40)), (0, 0), d.mask)
    os.makedirs(os.path.join(out, "diff"), exist_ok=True)
    shown.save(os.path.join(out, "diff", name + ".png"))
    mark = "CHANGED" if d.off and d.share >= fail else ""
    say = f"{name}: {took}, {d.share:.2f}% changed ({d.off} px), mean {d.mean:.2f} {mark}"
    row = f"| {name} | {took} | {d.share:.2f}% ({d.off} px) | {d.mean:.2f} | {mark} |"
    if not mark:
        return Checked(False, say, row)
    os.makedirs(os.path.dirname(close), exist_ok=True)
    close_up(now, before, d, close, tolerance)
    regions = f"{d.regions} region" + ("s" if d.regions != 1 else "")
    if d.scattered:
        at = f"{regions} scattered over {shown_box(d.box)}, close-up of the densest part {shown_box(d.focus)}"
    else:
        at = f"{regions}, box {shown_box(d.box)}"
    detail = (
        f"  {name}: {d.off} px over {tolerance} in {at}, max delta {d.max_delta} -> {where(close)}"
    )
    return Checked(True, say, row, detail)


def load(path):
    with Image.open(path) as im:
        return im.convert("RGB")


def is_lfs_pointer(path):
    with open(path, "rb") as f:
        return f.read(40).startswith(b"version https://git-lfs")


def baseline_dir(out):
    """looks/baseline once it holds a shot, else the untracked looks-out/baseline of before."""
    if os.path.isdir(BASELINE) and any(n.endswith(".png") for n in os.listdir(BASELINE)):
        return BASELINE
    old = os.path.join(out, "baseline")
    print(
        f"warning: {os.path.relpath(BASELINE, ROOT)} is empty; comparing with {old} "
        "(untracked: --accept to fill the tracked one)"
    )
    return old


def accept(names, now_dir, tolerance, fail):
    """The shots taken that differ from the baseline, or have none, moved into it. A picture under
    the tolerance stays as it was, so git shows only the looks that changed."""
    os.makedirs(BASELINE, exist_ok=True)
    accepted = 0
    for name in names:
        src, dst = (os.path.join(d, name + ".png") for d in (now_dir, BASELINE))
        if not os.path.exists(src):
            continue
        if os.path.exists(dst) and not is_lfs_pointer(dst):
            d = diff_images(load(src), load(dst), tolerance)
            if d is not None and not (d.off and d.share >= fail):
                print(f"same {name}: left as it was")
                continue
        os.replace(src, dst)
        accepted += 1
        print(f"accepted {name}")
    return accepted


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
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--only", help="the shots whose names hold this word")
    parser.add_argument(
        "--accept", action="store_true", help="the changed shots just taken become the baseline"
    )
    parser.add_argument("--list", action="store_true")
    parser.add_argument(
        "--go-on",
        action="store_true",
        help="keep the shots a run cut off had taken of this very game; take the others",
    )
    parser.add_argument(
        "--compare-only",
        action="store_true",
        help="compare the shots already in OUT/now; take none (no game, no GPU)",
    )
    parser.add_argument(
        "--exe",
        type=os.path.abspath,
        help="the game to take them with (default: built now, from here)",
    )
    parser.add_argument("--out", default=os.path.join(ROOT, "looks-out"))
    parser.add_argument(
        "--tolerance", type=int, default=24, help="a channel off by more than this counts (0-255)"
    )
    parser.add_argument(
        "--fail",
        type=float,
        default=0.0,
        help="percent of the frame that may change before a shot is marked (default: none)",
    )
    args = parser.parse_args()

    shots = [s for s in SHOTS if not args.only or args.only in s[0]]
    if args.list:
        for name, a, what in shots:
            print(f"{name:26} {what}   ({' '.join(a)})")
        return 0
    now_dir, diff_dir = (os.path.join(args.out, d) for d in ("now", "diff"))
    if args.accept:
        accepted = accept([s[0] for s in shots], now_dir, args.tolerance, args.fail)
        print(f"{accepted} into {where(BASELINE)}: commit with the change they show")
        return 0
    exe = None if args.compare_only else args.exe or built_game.fresh("looks")
    if not args.compare_only and not (exe and os.path.exists(exe)):
        print(f"no game at {exe}" if exe else "looks: the game does not build, no shot taken")
        return 2
    for d in (now_dir, diff_dir):
        os.makedirs(d, exist_ok=True)
    base_dir = baseline_dir(args.out)
    lines = [
        "# Looks",
        "",
        f"{time.strftime('%Y-%m-%d %H:%M')}",
        "",
        "| shot | took | changed | mean off | |",
        "|---|---:|---:|---:|---|",
    ]
    taken, changed, failed, details = [], 0, 0, []
    together = {}
    if not args.compare_only:
        stamp, made = os.path.join(now_dir, "taken-of.txt"), made_of(exe)
        together = kept_from(stamp, made, shots, now_dir) if args.go_on else {}
        if not together:
            with open(stamp, "w", encoding="utf-8") as f:
                f.write(made + "\n")
        left = [s for s in shots if s[0] not in together]
        for ship in dict.fromkeys(ship_and_seats(a) for _, a, _ in left):
            hers = [s for s in left if ship_and_seats(s[1]) == ship]
            if len(hers) > 1:
                together |= take_together(exe, hers, now_dir)
    for name, a, _what in shots:
        if args.compare_only:
            path = os.path.join(now_dir, name + ".png")
            path, took = (
                (path, "kept") if os.path.exists(path) else (None, f"not in {where(now_dir)}")
            )
        elif name in together:
            path, took = os.path.join(now_dir, name + ".png"), together[name]
        else:
            path, took = take(exe, name, a, now_dir)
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
        checked = check_shot(name, path, before, args.out, args.tolerance, args.fail, took)
        if checked.changed and name in together:
            # Alone, so that what is accepted owes nothing to the shots before it.
            alone, took = take(exe, name, a, now_dir)
            if alone is None:
                failed += 1
                print(f"{name}: {took}")
                lines.append(f"| {name} | FAILED | | | {took.splitlines()[-1]} |")
                continue
            checked = check_shot(name, path, before, args.out, args.tolerance, args.fail, took)
            if not checked.changed:
                print(f"{name}: changed only after its ship's other shots: something of them stays")
        changed += checked.changed
        if checked.say:
            print(checked.say)
        lines.append(checked.row)
        if checked.detail:
            details.append(checked.detail)
    sheet(taken, os.path.join(args.out, "sheet.png"))
    if details:
        print("changed:")
        print("\n".join(details))
        lines += ["", "## Changed", "", *(f"- {d.strip()}" for d in details)]
    with open(os.path.join(args.out, "report.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    if sum(waits) >= GPU_AGAIN:
        print(f"waited {sum(waits):.0f} s in all for a place on the GPU")
    if failed:
        print(f"looks: FAILED {failed} of {len(shots)}")
        return 1
    if changed:
        print(f"looks: CHANGED {changed} of {len(shots)}")
        return 1
    print("looks: SAME")
    return 0


if __name__ == "__main__":
    # A run cut off has still said what it had found.
    sys.stdout.reconfigure(line_buffering=True)
    built_game.ends_its_games()
    sys.exit(main())
