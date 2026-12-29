#!/usr/bin/env python3
"""Lays pictures side by side on one sheet, each named, to be looked at in one read.

    python tools/sheet.py before/deck.png after/deck.png
    python tools/sheet.py "looks-out/now/*.png" --out playtest-out/now.jpg
    python tools/sheet.py playtest-out/{old,new}/rec/eyes#39,41,60          # a film's row under another's
    python tools/sheet.py playtest-out/new/rec/eyes#1405-1441/12            # every 12th frame of a stretch
    python tools/sheet.py a.png@500,450,1300,900 a.png@0.2,0.25,0.65,0.65   # parts of a picture, enlarged

A picture is a file, a glob or a folder. A folder of frames alone gives 12 spread over it; `#`
picks frames by the number in their names: `39`, `39,41`, `60-90`, `60-90/10`, `60-/10` (to the
end). `@left,top,right,bottom` cuts a part out, in pixels or, all four at most 1, in shares of
the picture; `--crop` cuts the same part out of every picture that has none of its own.

The columns are those that show the pictures largest within --width by --height. Folders giving
as many frames each stay in step, one's frames under the other's. A name is what sets a picture's
path apart from the others'; `--bare` leaves names off (a blind review, a picture to publish).

It prints where the sheet is and how large each picture is on it. A picture missing, not
written to its end, or cut outside its edges ends it with exit 2 and no sheet.
"""

import argparse
import glob
import math
import re
import sys
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

DEFAULT_OUT = "playtest-out/sheet.jpg"
# 3,710 patches of 28 px: over 4,784 of them, a picture is shrunk before Claude sees it.
WIDTH, HEIGHT = 1960, 1470
GAP, LABEL, TEXT = 6, 20, 15
ENLARGED_MOST = 4
SPREAD = 12
SMALL = 240
PICTURES = (".jpg", ".jpeg", ".png", ".webp", ".bmp")
GROUND, INK = (20, 20, 20), (255, 255, 255)

CROP = re.compile(r"^(.+)@([\d.]+,[\d.]+,[\d.]+,[\d.]+)$")
FRAMES = re.compile(r"^(.+)#([\d,/-]+)$")
STRETCH = re.compile(r"^(\d+)(?:(-)(\d*)(?:/(\d+))?)?$")


class SheetError(Exception):
    """What was asked for cannot be laid out."""


@dataclass
class Picture:
    path: Path
    crop: tuple | None = None


@dataclass
class Layout:
    cols: int
    cell: int  # a picture's width
    rows: list  # each row's height, its names left out


def crop_of(text):
    try:
        box = tuple(float(v) for v in text.split(","))
    except ValueError:
        box = ()
    if len(box) != 4 or box[0] >= box[2] or box[1] >= box[3]:
        raise SheetError(f"not a part of a picture: {text} (left,top,right,bottom)")
    return box


def number_of(path):
    """The last number in a frame's name: 39 of `000039.jpg`."""
    found = re.findall(r"\d+", path.stem)
    return int(found[-1]) if found else None


def spread(items, most):
    if len(items) <= most:
        return items
    return [items[round(i * (len(items) - 1) / (most - 1))] for i in range(most)]


def frames_of(folder, asked):
    paths = sorted(p for p in folder.iterdir() if p.suffix.lower() in PICTURES)
    if not paths:
        raise SheetError(f"no picture in {folder}")
    if asked is None:
        return spread(paths, SPREAD)
    by_number = {number_of(p): p for p in paths if number_of(p) is not None}
    if not by_number:
        raise SheetError(f"no numbered frame in {folder}")
    first, last = min(by_number), max(by_number)
    taken = []
    for part in asked.split(","):
        stretch = STRETCH.match(part)
        if not stretch:
            raise SheetError(f"not frames: {part} (39, 60-90, 60-90/10 or 60-/10)")
        start, dash, end, step = stretch.groups()
        start = int(start)
        end = int(end) if end else last if dash else start
        numbers = range(start, end + 1, max(1, int(step or 1)))
        missing = [n for n in numbers if n not in by_number]
        if missing or not numbers:
            raise SheetError(f"no frame {(missing or [part])[0]} in {folder} ({first} to {last})")
        taken += [by_number[n] for n in numbers]
    return taken


def pictures_of(arg, crop=None):
    """What one argument names, in order. A path that is there as written is taken as it is."""
    asked = None
    if not Path(arg).exists():
        if found := CROP.match(arg):
            arg, crop = found[1], crop_of(found[2])
        if not Path(arg).exists() and (found := FRAMES.match(arg)):
            arg, asked = found[1], found[2]
    path = Path(arg)
    if path.is_dir():
        paths = frames_of(path, asked)
    elif asked is not None:
        raise SheetError(f"no folder {path}")
    elif path.is_file():
        paths = [path]
    else:
        paths = [Path(p) for p in sorted(glob.glob(arg, recursive=True))]
        paths = [p for p in paths if p.suffix.lower() in PICTURES]
        if not paths:
            raise SheetError(f"no picture {arg}")
    return [Picture(p, crop) for p in paths]


def box_in(size, crop, path):
    """The part in whole pixels."""
    w, h = size
    if max(crop) <= 1:
        crop = (crop[0] * w, crop[1] * h, crop[2] * w, crop[3] * h)
    box = tuple(round(v) for v in crop)
    if box[2] > w or box[3] > h or box[0] == box[2] or box[1] == box[3]:
        raise SheetError(f"{path} is {w}x{h}: {','.join(map(str, box))} is not a part of it")
    return box


def load(picture):
    try:
        with Image.open(picture.path) as im:
            im = im.convert("RGB")
    except OSError as e:
        raise SheetError(f"cannot read {picture.path}: {e}") from e
    return im.crop(box_in(im.size, picture.crop, picture.path)) if picture.crop else im


def names_of(pictures):
    """Each path's parts that are not the same in all of them, a frame's zeros left out."""
    split = [[*p.path.parent.parts, p.path.stem] for p in pictures]
    if len({tuple(s) for s in split}) == 1:
        names = [split[0][-1]] * len(split)
    else:
        same_depth = len({len(s) for s in split}) == 1
        if same_depth:
            kept = [i for i in range(len(split[0])) if len({s[i] for s in split}) > 1]
        names = []
        for parts in split:
            parts = [parts[i] for i in kept] if same_depth else parts[-2:]
            names.append(" ".join(str(int(s)) if s.isdecimal() else s for s in parts))
    if len(set(names)) < len(names):
        for i, p in enumerate(pictures):
            if p.crop:
                names[i] += " @" + ",".join(f"{v:g}" for v in p.crop)
    return names


def layout_in(sizes, cols, width, height, label):
    """`cols` columns within width x height: the widest pictures that fit."""
    rows = [sizes[i : i + cols] for i in range(0, len(sizes), cols)]
    tall = [max(h / w for w, h in row) for row in rows]
    fixed = len(rows) * label + (len(rows) - 1) * GAP
    cell = min(
        (width - (cols - 1) * GAP) / cols,
        (height - fixed) / sum(tall),
        ENLARGED_MOST * max(w for w, _ in sizes),
    )
    cell = max(1, int(cell))
    return Layout(cols, cell, [max(1, round(t * cell)) for t in tall])


def best_layout(sizes, counts, cols, width, height, label):
    """`counts`: how many pictures each argument gave."""
    if cols:
        return layout_in(sizes, min(cols, len(sizes)), width, height, label)
    tried = range(1, len(sizes) + 1)
    if len(counts) > 1 and counts[0] > 1 and len(set(counts)) == 1:
        tried = [c for c in range(2, counts[0] + 1) if counts[0] % c == 0]
    layouts = [layout_in(sizes, c, width, height, label) for c in tried]
    return max(layouts, key=lambda laid: laid.cell)


def fitted(name, font, width):
    """The name's end, where frames differ, when it is wider than its picture."""
    if font.getlength(name) <= width:
        return name
    while name and font.getlength("…" + name) > width:
        name = name[1:]
    return "…" + name


def drawn(images, names, laid):
    label = LABEL if names else 0
    cols = min(laid.cols, len(images))
    size = (
        cols * laid.cell + (cols - 1) * GAP,
        sum(laid.rows) + len(laid.rows) * label + (len(laid.rows) - 1) * GAP,
    )
    canvas = Image.new("RGB", size, GROUND)
    draw = ImageDraw.Draw(canvas)
    font = ImageFont.load_default(TEXT)
    for i, im in enumerate(images):
        row, col = divmod(i, laid.cols)
        x = col * (laid.cell + GAP)
        y = sum(laid.rows[:row]) + row * (label + GAP)
        if names:
            draw.text((x + 2, y + 1), fitted(names[i], font, laid.cell - 4), fill=INK, font=font)
        scale = min(laid.cell / im.width, ENLARGED_MOST)
        shown = (max(1, round(im.width * scale)), max(1, round(im.height * scale)))
        canvas.paste(im.resize(shown, Image.Resampling.LANCZOS), (x, y + label))
    return canvas


def make(args):
    crop = crop_of(args.crop) if args.crop else None
    given, wrong = [], []
    for arg in args.pictures:
        try:
            given.append(pictures_of(arg, crop))
        except SheetError as e:
            wrong.append(str(e))
    if wrong:
        raise SheetError("; ".join(wrong))
    pictures = [p for group in given for p in group]
    out = Path(args.out)
    if out.suffix.lower() not in PICTURES:
        raise SheetError(f"--out {out}: a picture's name, such as sheet.jpg")
    if out.resolve() in {p.path.resolve() for p in pictures}:
        raise SheetError(f"--out {out} is one of the pictures")
    images = [load(p) for p in pictures]
    sizes = [im.size for im in images]
    label = 0 if args.bare else LABEL
    counts = [len(group) for group in given]
    laid = best_layout(sizes, counts, args.cols, args.width, args.height, label)
    canvas = drawn(images, None if args.bare else names_of(pictures), laid)
    out.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out, quality=92)
    return out, canvas.size, laid, sizes


def told(out, size, laid, sizes):
    scales = [min(laid.cell / w, ENLARGED_MOST) for w, _ in sizes]
    low, high = f"{min(scales):.2g}", f"{max(scales):.2g}"
    n = len(sizes)
    line = (
        f"sheet: {out.resolve().as_posix()} ({size[0]}x{size[1]}): {n} picture{'s' * (n > 1)}, "
        f"{laid.cols} a row, at x{low if low == high else f'{low} to x{high}'}"
    )
    if laid.cell < SMALL and min(scales) < 1:
        sheets = math.ceil((SMALL / laid.cell) ** 2)
        line += (
            f"\nsheet: {laid.cell} px wide each is small to judge by: {sheets} sheets, or --crop"
        )
    return line


def main(argv=None):
    parser = argparse.ArgumentParser(
        prog="sheet.py", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("pictures", nargs="+", metavar="PICTURE")
    parser.add_argument("--out", default=DEFAULT_OUT, help=f"default {DEFAULT_OUT}")
    parser.add_argument("--crop", metavar="L,T,R,B", help="the part of every picture to show")
    parser.add_argument("--cols", type=int, default=0, help="pictures a row (default: the largest)")
    parser.add_argument("--width", type=int, default=WIDTH, help=f"at most (default {WIDTH})")
    parser.add_argument("--height", type=int, default=HEIGHT, help=f"at most (default {HEIGHT})")
    parser.add_argument("--bare", action="store_true", help="no names")
    args = parser.parse_args(argv)
    try:
        print(told(*make(args)))
    except SheetError as e:
        print(f"sheet: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
