#!/usr/bin/env python3
"""The HUD's pictures, made here from nothing but this file and tools/models/hud.py (ADR 0174):

    python tools/hud_art.py                     # every picture, into assets/ui
    python tools/hud_art.py --no-render         # the drawn ones alone (no Blender)
    python tools/hud_art.py --sheet OUT.png     # and a sheet of them all, to look at

The brass (dial.png, gauge.png) is rendered by Blender 4.5, headless, on the CPU. The rest are
drawn: icons and hulls as white shapes the game tints (64 units to a side, y down), and soft
plates whose alpha alone matters. Needs Pillow and numpy.
"""

import argparse
import math
import os
import re
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "ui")
BLENDER = "C:/Program Files/Blender Foundation/Blender 4.5/blender.exe"

UNITS = 64
FINE = 32  # drawn this many pixels to a unit, then cut down
ICON = 128


class Drawing:
    """A white shape on nothing, in units; `cut` takes away what is drawn."""

    def __init__(self, wide=UNITS, high=UNITS):
        self.size = (wide, high)
        self.mask = Image.new("L", (wide * FINE, high * FINE), 0)
        self.pen = ImageDraw.Draw(self.mask)

    @staticmethod
    def _scaled(points):
        return [(x * FINE, y * FINE) for x, y in points]

    def fill(self, *runs, cut=False):
        for run in runs:
            self.pen.polygon(self._scaled(run), fill=0 if cut else 255)
        return self

    def dot(self, x, y, r, cut=False):
        box = [(x - r) * FINE, (y - r) * FINE, (x + r) * FINE, (y + r) * FINE]
        self.pen.ellipse(box, fill=0 if cut else 255)
        return self

    def ring(self, x, y, r, w):
        return self.dot(x, y, r + w / 2).dot(x, y, r - w / 2, cut=True)

    def stroke(self, points, w, cut=False):
        """Round at its ends and turns."""
        ink = 0 if cut else 255
        self.pen.line(self._scaled(points), fill=ink, width=round(w * FINE))
        for x, y in points:
            self.dot(x, y, w / 2, cut)
        return self

    def picture(self, size):
        return self.mask.resize(size, Image.Resampling.LANCZOS)


def path(data):
    """An SVG path's runs of points: absolute M, L, H, V, C and Z."""
    runs, run, at, start = [], [], (0.0, 0.0), (0.0, 0.0)
    tokens = re.findall(r"[MLHVCZ]|-?[\d.]+", data)
    k, command = 0, "M"

    def number():
        nonlocal k
        k += 1
        return float(tokens[k - 1])

    while k < len(tokens):
        if tokens[k].isalpha():
            command = tokens[k]
            k += 1
        if command == "Z":
            runs.append([*run, start])
            run = []
            continue
        if command == "M":
            if len(run) > 1:
                runs.append(run)
            at = start = (number(), number())
            run, command = [at], "L"
            continue
        if command == "C":
            a, b, c = ((number(), number()) for _ in range(3))
            for step in range(1, 25):
                t = step / 24
                u = 1 - t
                run.append(
                    tuple(
                        at[i] * u**3 + 3 * a[i] * u * u * t + 3 * b[i] * u * t * t + c[i] * t**3
                        for i in (0, 1)
                    )
                )
            at = c
            continue
        x = number() if command in "LH" else at[0]
        y = number() if command in "LV" else at[1]
        at = (x, y)
        run.append(at)
    if len(run) > 1:
        runs.append(run)
    return runs


BOOT = "M17 8L37 8C38 17 38 24 40 30C43 36 56 37 59 43C60 46 60 48 60 50L17 50C16 36 18 24 17 8Z"
SOLE = "M16 53L61 53L61 58L33 58L31 55L28 58L16 58Z"


def placed(runs, scale=1.0, turn=0.0, at=(0.0, 0.0)):
    """Turned by degrees about the square's middle, scaled, then moved."""
    cos, sin = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    return [
        [
            (
                32 + scale * ((x - 32) * cos - (y - 32) * sin) + at[0],
                32 + scale * ((x - 32) * sin + (y - 32) * cos) + at[1],
            )
            for x, y in run
        ]
        for run in runs
    ]


def boot(drawing, **where):
    drawing.fill(*placed(path(BOOT), **where), *placed(path(SOLE), **where))
    for y in (17, 24, 31):
        lace = placed([[(29, y), (38 + (y - 17) * 0.18, y)]], **where)[0]
        drawing.stroke(lace, 2.4 * where.get("scale", 1.0), cut=True)
    return drawing


def anchor():
    d = Drawing().ring(32, 11, 5.5, 4.5)
    d.stroke([(32, 17), (32, 54)], 6).stroke([(20, 24), (44, 24)], 5.5)
    arms = [(32 + 22 * math.sin(a), 34 + 21 * math.cos(a)) for a in np.linspace(-1.35, 1.35, 40)]
    d.stroke(arms, 6)
    return d.fill([(4, 45), (9, 28), (20, 41)], [(60, 45), (55, 28), (44, 41)])


def arm():
    """The ball dumbbell that lies aboard for it."""
    d = Drawing().stroke([(20, 44), (44, 20)], 8)
    d.dot(16, 48, 13).dot(48, 16, 13)
    return d.stroke([(21, 34), (30, 43)], 3, cut=True).stroke([(34, 21), (43, 30)], 3, cut=True)


def foot():
    return boot(Drawing(), at=(-5.0, -1.0))


def heart():
    d = Drawing().fill(
        *path(
            "M32 59C26 53 4 39 4 21C4 10 12 5 19 5C26 5 30 9 32 14C34 9 38 5 45 5C52 5 60 10 60 21C60 39 38 53 32 59Z"
        )
    )
    return d.stroke([(32, 20), (32, 40)], 6.5, cut=True).stroke([(22, 30), (42, 30)], 6.5, cut=True)


def jump():
    d = Drawing()
    for y in (6, 24):
        d.fill([(32, y), (56, y + 22), (47, y + 28), (32, y + 14), (17, y + 28), (8, y + 22)])
    return d.stroke([(13, 57), (51, 57)], 6)


def brace_kick():
    d = boot(Drawing(), scale=0.70, turn=-38, at=(-12, 6))
    for a in (-62, -28, 6):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        d.stroke([(37 + 10 * c, 28 + 10 * s), (37 + 22 * c, 28 + 22 * s)], 5)
    return d


def finder():
    """A compass, its needle on."""
    d = Drawing().ring(32, 32, 25.5, 5.5)
    d.fill([(45, 19), (37, 37), (27, 27)], [(19, 45), (37, 37), (27, 27)])
    d.dot(32, 32, 3.4, cut=True)
    for x, y in ((32, 13), (32, 51), (13, 32), (51, 32)):
        d.dot(x, y, 2.2)
    return d


def heavy_hands():
    """A fist, knuckles on."""
    d = Drawing()
    for k in range(4):
        d.stroke([(14 + k * 11.2, 16 + (k == 0) * 2 + (k == 3) * 2), (14 + k * 11.2, 32)], 10)
    d.fill(*path("M9 34L53 34L53 44C53 53 47 59 39 59L25 59C15 59 9 53 9 44Z"))
    d.stroke([(55, 30), (55, 40), (33, 42)], 10)
    return d.stroke([(50, 34.5), (29, 35.5)], 2.6, cut=True).stroke(
        [(29, 35.5), (27, 44)], 2.6, cut=True
    )


def sprint():
    d = boot(Drawing(), scale=0.82, turn=-8, at=(8, 1))
    for x, y, far in ((3, 18, 14), (6, 30, 13), (1, 42, 15)):
        d.stroke([(x + 2, y), (x + far, y)], 5)
    return d


def slide_tackle():
    """Down on one hip, a leg shot out."""
    d = Drawing().dot(15, 17, 7.5)
    d.stroke([(17, 29), (27, 45)], 11)
    d.stroke([(27, 46), (58, 48)], 8.5).stroke([(29, 44), (42, 32), (50, 41)], 7)
    d.stroke([(18, 28), (7, 42), (5, 51)], 5.5).stroke([(19, 28), (33, 25)], 5.5)
    return d.stroke([(4, 59), (60, 59)], 4.5)


def wave(y, high=4.5, from_x=2, to_x=62, turns=2.5):
    xs = np.linspace(from_x, to_x, 80)
    return [
        (x, y + high * math.sin((x - from_x) / (to_x - from_x) * turns * 2 * math.pi)) for x in xs
    ]


def undertow():
    d = Drawing().stroke(wave(13), 5.5)
    d.stroke([(32, 24), (32, 44)], 8).fill([(16, 40), (48, 40), (32, 60)])
    return d.stroke(wave(30, 3.5, 2, 20, 1.0), 5).stroke(wave(30, 3.5, 44, 62, 1.0), 5)


def seats():
    d = Drawing().dot(32, 18, 12.5)
    return d.fill(*path("M8 60C8 42 18 35 32 35C46 35 56 42 56 60Z"))


def stamina():
    """Running flat out."""
    d = Drawing().dot(42, 9.5, 7)
    d.stroke([(36, 21), (28, 38)], 11)
    d.stroke([(29, 39), (41, 46), (37, 60)], 7.5).stroke([(27, 38), (19, 51), (5, 52)], 7.5)
    return d.stroke([(36, 21), (46, 32), (57, 28)], 6).stroke([(34, 20), (19, 21), (13, 32)], 6)


def warmth():
    d = Drawing().fill(
        *path(
            "M34 3C37 15 54 23 54 41C54 53 44 61 32 61C20 61 10 53 10 41C10 32 15 27 18 19C22 22 24 25 25 29C31 22 34 13 34 3Z"
        )
    )
    return d.fill(
        *path(
            "M33 33C35 40 42 43 42 49C42 54 38 57 32 57C26 57 22 54 22 49C22 45 25 43 26 39C28 40 29 41 30 43C32 40 33 37 33 33Z"
        ),
        cut=True,
    )


def breath():
    d = Drawing()
    for x, y, r in ((25, 40, 18), (48, 20, 11), (26, 11, 6)):
        d.ring(x, y, r - 2.5, 5)
        d.stroke([(x - r * 0.42, y - r * 0.12), (x - r * 0.12, y - r * 0.42)], max(r * 0.16, 1.6))
    return d


ICONS = {
    made.__name__: made
    for made in (
        anchor,
        arm,
        foot,
        heart,
        jump,
        brace_kick,
        finder,
        heavy_hands,
        slide_tackle,
        sprint,
        undertow,
        seats,
        stamina,
        warmth,
        breath,
    )
}


def profile():
    """A steamer from starboard, her bow to the right."""
    d = Drawing().fill(
        *path("M5 30L12 30L12 31L50 31L60 27L55 41C54 43 53 44 51 44L11 44C8 44 7 42 6 39Z")
    )
    d.fill([(15, 25), (46, 25), (47, 31), (14, 31)], [(20, 21), (42, 21), (42, 25.5), (20, 25.5)])
    for x in (25, 34):
        d.fill([(x - 1.4, 11), (x + 3.4, 11), (x + 4.4, 21.5), (x - 0.4, 21.5)])
    d.stroke([(52.5, 30), (51.5, 9)], 1.3).stroke([(11.5, 30), (10.5, 12)], 1.3)
    d.stroke([(51.5, 9.5), (10.5, 12.5)], 0.5)
    for x in range(17, 49, 5):
        d.dot(x, 35.5, 1.0, cut=True)
    return d


def section():
    """Her from astern: a hull, a house and a funnel."""
    d = Drawing().fill(*path("M9 27L55 27L53 38C51 45 44 48 32 48C20 48 13 45 11 38Z"))
    d.fill([(17, 20.5), (47, 20.5), (48, 27), (16, 27)], [(22, 15), (42, 15), (42, 21), (22, 21)])
    d.fill([(28, 5), (36, 5), (36.5, 15.5), (27.5, 15.5)])
    for x in (23, 29, 35, 41):
        d.dot(x, 33.5, 1.2, cut=True)
    return d


def afloat(drawing):
    """Moved up so that the square's middle, which the dial turns it about, is on her waterline."""
    up = 5 * FINE
    moved = Image.new("L", drawing.mask.size, 0)
    moved.paste(drawing.mask, (0, -up))
    drawing.mask = moved
    return drawing


def white(alpha):
    """A white picture with this alpha (0 to 1)."""
    alpha = np.clip(alpha, 0.0, 1.0)
    rgba = np.full((*alpha.shape, 4), 255, np.uint8)
    rgba[..., 3] = np.round(alpha * 255)
    return Image.fromarray(rgba, "RGBA")


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def ribbon():
    """Whole in the middle, let go at both ends."""
    x = (np.arange(256) + 0.5) / 256
    return white(np.tile(smooth(0.0, 0.5, np.minimum(x, 1 - x)), (8, 1)))


def wedge():
    """A shove's way in: from the screen's edge (left) to its tip, its sides and its tip let go."""
    at = (np.arange(128) + 0.5) / 128
    x, y = np.meshgrid(at, at * 2 - 1)
    side = np.abs(y) - (1 - x)
    body = smooth(0.0, -0.45, side) * (1 - 0.75 * smooth(0.0, 0.9, x))
    edge = np.exp(-(((side + 0.10) / 0.06) ** 2)) * 0.55 * smooth(1.0, 0.6, x)
    return white(np.maximum(body, edge) * smooth(0.0, -0.03, side))


def smoke():
    """A dark place behind words: a box whose edges are all let go (nine-sliced, 48 px in)."""
    at = np.arange(128) + 0.5
    x, y = np.meshgrid(at, at)
    off = np.hypot(np.maximum(np.abs(x - 64) - 16, 0), np.maximum(np.abs(y - 64) - 16, 0))
    return white(1.0 - smooth(0.0, 48.0, off))


def boxed(x, y, half, radius):
    """Signed distance to a rounded box about the middle."""
    qx, qy = np.abs(x) - half[0] + radius, np.abs(y) - half[1] + radius
    return (
        np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - radius
    )


def keycap():
    """An ivory key seen from over it: its face, its skirt lower and darker (nine-sliced, 24 px in)."""
    n = 96
    at = np.arange(n * 4) / 4 + 0.125 - n / 2
    x, y = np.meshgrid(at, at)
    skirt = np.clip(0.5 - boxed(x, y, (45, 45), 14), 0, 1)
    face = smooth(1.0, -1.0, boxed(x, y + 4, (38, 36), 10))
    lit = 0.93 - 0.10 * (y / n + 0.5)
    under = 0.44 - 0.16 * (y / n + 0.5)
    rim = np.exp(-((boxed(x, y + 4, (38, 36), 10) + 1.5) ** 2) / 2.0) * (y < -20) * 0.07
    shade = under + (lit + rim - under) * face
    tone = np.array([1.0, 0.955, 0.85])
    rgba = np.zeros((*x.shape, 4))
    rgba[..., :3] = np.clip(shade[..., None] * tone, 0, 1)
    rgba[..., 3] = skirt
    whole = Image.fromarray(np.round(rgba * 255).astype(np.uint8), "RGBA")
    return whole.resize((n, n), Image.Resampling.BOX)


def glass():
    """What the dial's glass throws back: the window, high to the left."""
    at = (np.arange(1024) + 0.5) / 512 - 1
    x, y = np.meshgrid(at, at)
    inside = smooth(0.84, 0.80, np.hypot(x, y))
    shine = smooth(0.82, 0.62, np.hypot(x, y)) * smooth(0.90, 1.02, np.hypot(x - 0.42, y - 0.62))
    fall = np.clip(0.55 - 0.55 * (x + y), 0, 1)
    return white(inside * shine * fall * 0.17).resize((256, 256), Image.Resampling.BOX)


def tube():
    """What a gauge's glass throws back, along it: bright over its middle, dark at its foot."""
    y = (np.arange(64) + 0.5) / 64
    rgba = np.zeros((64, 16, 4))
    light = np.exp(-(((y - 0.30) / 0.11) ** 2)) * 0.55
    dark = smooth(0.45, 1.0, y) * 0.50
    rgba[..., :3] = (light > dark)[:, None, None]
    rgba[..., 3] = np.maximum(light, dark)[:, None]
    return Image.fromarray(np.round(rgba * 255).astype(np.uint8), "RGBA")


def drawn():
    made = {"icon_" + name: make() for name, make in ICONS.items()}
    out = {}
    for name, drawing in made.items():
        out[name] = white(np.asarray(drawing.picture((ICON, ICON))) / 255)
    for name, drawing in (("hull_profile", afloat(profile())), ("hull_section", afloat(section()))):
        out[name] = white(np.asarray(drawing.picture((256, 256))) / 255)
    for make in (ribbon, smoke, wedge, keycap, glass, tube):
        out[make.__name__] = make()
    return out


def rendered(blender):
    """The brass, cut down from Blender's."""
    with tempfile.TemporaryDirectory() as folder:
        script = os.path.join(ROOT, "tools", "models", "hud.py")
        subprocess.run(
            [blender, "-b", "--factory-startup", "-P", script, "--", folder],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        out = {}
        for name, size in (("dial", (256, 256)), ("gauge", (512, 64))):
            with Image.open(os.path.join(folder, name + ".png")) as whole:
                # Premultiplied while it is cut down, so nothing dark bleeds into its edge.
                small = whole.convert("RGBa").resize(size, Image.Resampling.LANCZOS)
                out[name] = small.convert("RGBA")
        return out


def sheet(paths, to):
    """Each picture over a light ground and a dark one."""
    cell = 150
    whole = Image.new("RGB", (cell * 8, cell * 2 * math.ceil(len(paths) / 8)), (150, 170, 190))
    for k, name in enumerate(paths):
        with Image.open(name) as opened:
            picture = opened.convert("RGBA")
        picture.thumbnail((cell - 20, cell - 20))
        x, y = (k % 8) * cell, (k // 8) * 2 * cell
        whole.paste((24, 30, 38), (x, y + cell, x + cell, y + 2 * cell))
        for down in (0, cell):
            whole.paste(picture, (x + 10, y + down + 10), picture)
    whole.save(to)


def main():
    said = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    said.add_argument("--no-render", action="store_true", help="leave the brass as it is")
    said.add_argument("--blender", default=BLENDER)
    said.add_argument("--sheet", help="a sheet of every picture, written here")
    args = said.parse_args()
    os.makedirs(OUT, exist_ok=True)
    pictures = drawn()
    if not args.no_render:
        pictures.update(rendered(args.blender))
    for name, picture in pictures.items():
        picture.save(os.path.join(OUT, name + ".png"), optimize=True)
    print(f"{len(pictures)} pictures in {OUT}")
    if args.sheet:
        sheet(
            [os.path.join(OUT, n) for n in sorted(os.listdir(OUT)) if n.endswith(".png")],
            args.sheet,
        )


if __name__ == "__main__":
    sys.exit(main())
