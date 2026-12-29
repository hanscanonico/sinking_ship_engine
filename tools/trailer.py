"""A trailer cut from recorded shots: python tools/trailer.py scripts/trailers/NAME.json.

The shots are folders of frames a playtest saved (`--record DIR` and its script's `rec NAME`,
scripts/trailers/*.txt). The edit list says which stretch of each goes in, in order, with
cuts, dissolves or fades between, words over them, title cards in the menu's wordmark, and
the music and sounds under it all (the game's own, assets/audio). Pillow draws the frames;
ffmpeg encodes them (H.264, AAC): from FFMPEG, imageio-ffmpeg's or the PATH.

Edit list (JSON):
    {"out": "trailers-out/NAME.mp4", "fps": 30, "size": [1920, 1080],
     "music": {"file": "...ogg", "from": 0, "gain_db": 0, "fade_in": 0, "fade_out": 2},
     "sounds": [{"file": "...wav", "at": 12.5, "gain_db": -6}],
     "clips": [
       {"card": "words", "seconds": 3, "lines": ["Every ship goes down."]},
       {"shot": "trailers-out/x/s01", "from": 0, "to": 6, "speed": 1,
        "dissolve": 0.5, "fade_in": 0, "fade_out": 0,
        "text": "Shove.", "text_from": 1, "text_to": 4, "text_at": "low", "sound_db": 0},
       {"card": "title", "seconds": 5, "lines": ["Coming soon"], "lines_size": 15,
        "shot": "trailers-out/x/s02", "from": 3, "dim": 0.55}],
     "words": [{"text": "Then the lights go.", "from": 4, "to": 6.5, "at": "top"}]}
`words` lie over the whole cut, by its own clock: `top`, `mid` or `low`, `scale` times their size. In a frame taller than
wide they are wrapped, and kept off where TikTok, Reels and Shorts draw their buttons and
captions. A shot of another shape is cropped to fill the frame, round its `focus` (0 to 1
across, 0.5). A title card with a `shot` lies over it, dimmed by `dim`.
Words take `face`: `plain` (the outlined sans of a joke), and `pop` (they land). A clip may `hold` its
`from` for so many seconds (a freeze), run back (`to` before `from`), be drawn `grey`, have its dark lifted (`lift`, a power: 0.7), and go
in from one `zoom` to another ([1, 1.2], about `about`, 0 to 1 across and down). `{"card": "date",
"lines": ["12 January", "Bring a towel."]}` is the name small, the first line big, then the rest,
each landing at its second of `lands`. `music` may be a list, each with `at` and `seconds`, and heard down a `phone`.
`chat` is a thread of messages over the cut: {"from", "to", "top", "with", "messages": [{"at",
"mine": true, "text"}]}; a message of "..." is one being typed, and gives way to the next; the last four show
(`shows`). In a group's, a message says `who` wrote it, and one of `note` alone is the thread's own word (who left).
A clip's `turn` ([[second, degrees], ...]) turns the picture about its middle: film it square, for its corners.
`cards` are what tools/trailer_cards.py draws: error windows, a speedrun's stopwatch, reviews,
a satnav's next turn.
The whole sound is put `gain_db` up or down (social networks play at about -14 LUFS).
A clip's `dissolve` is how long it overlaps the one before (seconds); its `sound_db` plays the
shot's own sound (`sound.wav` beside its frames) at that gain, and at `speed` 1 only; `--sheet`
saves a contact sheet of the cut instead of encoding it; `--from S --seconds N` encodes only a
part.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

import trailer_cards
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps
from trailer_cards import plain, wrapped

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "assets" / "fonts"
# The menu's colours (game/client/src/ui_look.rs) and the splash's night sea.
PAPER = (233, 228, 214)
GOLD = (184, 145, 58)
BOOT = (142, 43, 34)
SAND = (222, 203, 160)
NIGHT = (9, 13, 19)
# What a telephone leaves of a tune.
PHONE = ",highpass=f=420,lowpass=f=2900,acompressor=threshold=-24dB:ratio=6:makeup=4"


def ffmpeg() -> str:
    """The ffmpeg to encode with."""
    if os.environ.get("FFMPEG"):
        return os.environ["FFMPEG"]
    try:
        import imageio_ffmpeg

        return imageio_ffmpeg.get_ffmpeg_exe()
    except ImportError:
        found = shutil.which("ffmpeg")
        if not found:
            sys.exit("trailer: no ffmpeg (set FFMPEG, or pip install imageio-ffmpeg)")
        return found


def font(name: str, size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    """A typeface of the game's at a size (Playfair Display's weight set where it varies)."""
    face = ImageFont.truetype(str(FONTS / name), size)
    if bold:
        try:
            face.set_variation_by_axes([700])
        except OSError:
            pass
    return face


@dataclass
class Clip:
    """A stretch of a shot or a card, and how it comes in and goes."""

    spec: dict
    frames: list = field(default_factory=list)
    start: int = 0
    dissolve: int = 0

    def __len__(self) -> int:
        return len(self.frames)


def laid(frame, layer, share):
    """A clear layer over a frame, at `share` of its strength."""
    if share <= 0:
        return frame
    if share < 1:
        layer = layer.copy()
        layer.putalpha(layer.getchannel("A").point(lambda v: int(v * share)))
    return Image.alpha_composite(frame.convert("RGBA"), layer).convert("RGB")


def landed(layer, since):
    """A layer as it lands: bigger at first, its own size a tenth of a second on."""
    k = 1 + 0.22 * max(0.0, 1 - since / 0.1) ** 2
    if k < 1.004:
        return layer
    w, h = layer.size
    grown = layer.resize((round(w * k), round(h * k)), Image.BILINEAR)
    x, y = (grown.width - w) // 2, (grown.height - h) // 2
    return grown.crop((x, y, x + w, y + h))


def eased(keys, t):
    """A value between its keys ([[second, value], ...]) at `t`, easing into and out of each."""
    if t <= keys[0][0]:
        return keys[0][1]
    for (a, x), (b, y) in zip(keys, keys[1:]):
        if t < b:
            s = (t - a) / (b - a)
            return x + (y - x) * s * s * (3 - 2 * s)
    return keys[-1][1]


def turned(frame, size, degrees):
    """The picture turned about its middle, close enough in that no turn of it shows a corner."""
    w, h = size
    k = min(frame.size) / math.hypot(w, h)
    c, s = k * math.cos(math.radians(degrees)), k * math.sin(math.radians(degrees))
    x, y = frame.width / 2, frame.height / 2
    across = (c, s, x - c * w / 2 - s * h / 2, -s, c, y + s * w / 2 - c * h / 2)
    return frame.transform(size, Image.AFFINE, across, Image.BICUBIC)


def plain_layer(size, lines, style, scale=1.0):
    """A joke's words: heavy, white, outlined, in the middle of the frame's width."""
    w, h = size
    tall = h > w
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    k = int(scale * (w * 0.096 if tall else h * 0.084))
    face = plain(k)
    rows = [row for line in lines for row in wrapped(draw, line, face, w * 0.9)]
    step = k * 1.18
    middle = {"mid": 0.5, "top": 0.23 if tall else 0.17}.get(style, 0.66 if tall else 0.8)
    y = h * middle - step * len(rows) / 2
    for row in rows:
        x = (w - draw.textlength(row, font=face)) / 2
        draw.text(
            (x, y),
            row,
            font=face,
            fill=(255, 255, 255, 255),
            stroke_width=max(2, int(k * 0.09)),
            stroke_fill=(8, 10, 14, 255),
        )
        y += step
    return layer


def date_layers(size, lines):
    """A date card's: the name, small, then a layer for each line, the first the biggest."""
    w, h = size
    tall = h > w
    k = w / 1080 if tall else h / 1080
    name = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(name)
    face = font("playfair_display.ttf", int(92 * k), bold=True)
    nw = draw.textlength("Last One Dry", font=face)
    x, y = (w - nw) / 2, h * (0.27 if tall else 0.2)
    draw.text((x + 2 * k, y + 3 * k), "Last One Dry", font=face, fill=(10, 12, 16, 200))
    draw.text((x, y), "Last One Dry", font=face, fill=PAPER + (255,))
    ry = y + sum(face.getmetrics()) + 6 * k
    for height, colour, margin in ((2, GOLD, 0), (8, BOOT, 3), (2, GOLD, 0)):
        ry += margin * k
        draw.rectangle([x, ry, x + nw, ry + height * k - 1], fill=colour + (255,))
        ry += (height + margin) * k
    layers = [name]
    y = ry + (70 if tall else 50) * k
    for i, line in enumerate(lines):
        layer = Image.new("RGBA", size, (0, 0, 0, 0))
        draw = ImageDraw.Draw(layer)
        if i == 0 or "/" in line:
            face = plain(int((168 if i == 0 else 48) * k), 900 if i == 0 else 700)
            while draw.textlength(line, font=face) > w * 0.86:
                face = plain(face.size - 4, 900)
        else:
            face = font("playfair_display_italic.ttf", int(70 * k), bold=True)
        lw = draw.textlength(line, font=face)
        fill = PAPER if i == 0 or "/" in line else SAND
        draw.text(
            ((w - lw) / 2, y),
            line,
            font=face,
            fill=fill + (255,),
            stroke_width=int(5 * k),
            stroke_fill=(10, 12, 16, 200),
        )
        y += sum(face.getmetrics()) + 18 * k
        layers.append(layer)
    return layers


def chat_layer(size, chat, shown):
    """A phone's thread over the frame: who it is with, then the messages come so far."""
    w, h = size
    k = min(w, h) / 1080
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    face, small = plain(int(62 * k), 560), plain(int(36 * k), 700)
    wide = min(w * 0.86, 930 * k)
    left = (w - wide) / 2
    y = h * chat.get("top", 0.12)
    draw.rounded_rectangle(
        [left, y, left + wide, y + 92 * k], radius=46 * k, fill=(16, 20, 28, 225)
    )
    r = 32 * k
    draw.ellipse(
        [left + 16 * k, y + 14 * k, left + 16 * k + 2 * r, y + 14 * k + 2 * r],
        fill=(120, 170, 205, 255),
    )
    draw.text(
        (left + 16 * k + r, y + 14 * k + r),
        chat["with"][0],
        font=small,
        fill=(12, 20, 30, 255),
        anchor="mm",
    )
    draw.text(
        (left + 100 * k, y + 46 * k),
        chat["with"],
        font=small,
        fill=(255, 255, 255, 255),
        anchor="lm",
    )
    y += 116 * k
    for message in shown:
        if "note" in message:
            draw.text(
                (w / 2, y + 26 * k),
                message["note"],
                font=small,
                fill=(255, 255, 255, 235),
                stroke_width=int(5 * k),
                stroke_fill=(10, 14, 20, 200),
                anchor="mm",
            )
            y += 68 * k
            continue
        if "who" in message:
            draw.text(
                (left + 30 * k, y + 18 * k),
                message["who"],
                font=small,
                fill=tuple(message.get("ink", (150, 205, 245))) + (255,),
                stroke_width=int(4 * k),
                stroke_fill=(10, 14, 20, 200),
                anchor="lm",
            )
            y += 46 * k
        rows = wrapped(draw, message["text"], face, wide * 0.72)
        mine = message.get("mine", False)
        step = 76 * k
        bw = max(max(draw.textlength(row, font=face) for row in rows) + 64 * k, 120 * k)
        bh = step * len(rows) + 34 * k
        x = left + wide - bw if mine else left
        draw.rounded_rectangle(
            [x, y, x + bw, y + bh],
            radius=40 * k,
            fill=(24, 119, 242, 250) if mine else (232, 234, 238, 250),
        )
        ink = (255, 255, 255, 255) if mine else (18, 22, 30, 255)
        for i, row in enumerate(rows):
            draw.text(
                (x + 32 * k, y + 17 * k + step * (i + 0.5)), row, font=face, fill=ink, anchor="lm"
            )
        y += bh + 16 * k
    return layer


def words_layer(size, lines, style, lines_size=15, scale=1.0):
    """Words on a clear layer the frame's size: `top`, `mid`, `low` (lower third), or a card's."""
    w, h = size
    if style == "title":
        return title_layer(size, lines, lines_size)
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    tall = h > w
    big = style in ("mid", "card")
    k = scale * (w * 0.092 if tall else h * (0.075 if big else 0.06))
    face = font("playfair_display.ttf", int(k), bold=True)
    small = font("playfair_display_italic.ttf", int(w * 0.066 if tall else h * 0.035), bold=tall)
    rows = []
    for i, line in enumerate(lines):
        f = face if i == 0 else small
        rows += [(row, f, i) for row in wrapped(draw, line, f, w * (0.82 if tall else 0.86))]
    heights = [sum(f.getmetrics()) * 0.92 for _, f, _ in rows]
    total = sum(heights)
    middle = {"mid": 0.5, "card": 0.5, "top": 0.22 if tall else 0.16}.get(
        style, 0.64 if tall else 0.78
    )
    y = h * middle - total / 2
    shadow = Image.new("RGBA", size, (0, 0, 0, 0))
    sdraw = ImageDraw.Draw(shadow)
    for (row, f, i), height in zip(rows, heights):
        x = (w - draw.textlength(row, font=f)) / 2
        colour = PAPER if i == 0 else SAND
        sdraw.text((x + 2, y + 3), row, font=f, fill=(10, 12, 16, 235), stroke_width=int(k * 0.07))
        draw.text((x, y), row, font=f, fill=colour + (255,))
        y += height
    shadow = shadow.filter(ImageFilter.GaussianBlur(k * 0.09))
    return Image.alpha_composite(shadow, layer)


def title_layer(size, lines, lines_size):
    """The menu's wordmark, centred: its name, the gold-boot-gold rule, the tagline; then the
    lines given, smaller."""
    w, h = size
    k = min(h / 1080 * 1.6, w / 1080 * 1.62)
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    name = font("playfair_display.ttf", int(84 * k), bold=True)
    tag = font("playfair_display_italic.ttf", int(22 * k))
    more = font("inter.ttf", int(lines_size * k))
    nb = draw.textbbox((0, 0), "Last One Dry", font=name)
    nw, nh = nb[2] - nb[0], nb[3] - nb[1]
    x = (w - nw) // 2
    y = int(h * 0.36) - nh // 2
    shadow = Image.new("RGBA", size, (0, 0, 0, 0))
    sdraw = ImageDraw.Draw(shadow)
    sdraw.text(
        (x - nb[0] + 3 * k, y - nb[1] + 4 * k), "Last One Dry", font=name, fill=(10, 12, 16, 190)
    )
    draw.text((x - nb[0], y - nb[1]), "Last One Dry", font=name, fill=PAPER + (255,))
    ry = y + nh + int(18 * k)
    for height, colour, margin in ((2, GOLD, 0), (8, BOOT, 3), (2, GOLD, 0)):
        ry += int(margin * k)
        draw.rectangle([x, ry, x + nw, ry + int(height * k) - 1], fill=colour + (255,))
        ry += int(height * k) + int(margin * k)
    tb = draw.textbbox((0, 0), "Sink or shove.", font=tag)
    ty = ry + int(16 * k)
    draw.text(
        ((w - (tb[2] - tb[0])) // 2 - tb[0], ty - tb[1]),
        "Sink or shove.",
        font=tag,
        fill=SAND + (255,),
    )
    y = ty + (tb[3] - tb[1]) + int(40 * k)
    for row in [row for line in lines for row in wrapped(draw, line, more, w * 0.8)]:
        b = draw.textbbox((0, 0), row, font=more)
        draw.text(((w - (b[2] - b[0])) // 2 - b[0], y - b[1]), row, font=more, fill=PAPER + (230,))
        y += (b[3] - b[1]) + int(14 * k)
    shadow = shadow.filter(ImageFilter.GaussianBlur(h * 0.006))
    return Image.alpha_composite(shadow, layer)


class Cut:
    """The edit list read: its clips laid on one line of frames."""

    def __init__(self, spec: dict, base: Path):
        self.spec = spec
        self.base = base
        self.fps = spec.get("fps", 30)
        self.size = tuple(spec.get("size", [1920, 1080]))
        self.clips: list[Clip] = []
        self.layers: dict = {}
        at = 0
        for c in spec["clips"]:
            clip = Clip(c)
            if "card" in c and "shot" not in c:
                clip.frames = [None] * round(c["seconds"] * self.fps)
            else:
                folder = base / c["shot"]
                shot = sorted([*folder.glob("*.png"), *folder.glob("*.jpg")])
                if not shot:
                    sys.exit(f"trailer: no frames in {c['shot']}")
                first = round(c.get("from", 0) * self.fps)
                last = round(c["to"] * self.fps) if "to" in c else len(shot)
                speed = c.get("speed", 1)
                count = int((min(last, len(shot)) - first) / speed)
                if "card" in c:
                    count = round(c["seconds"] * self.fps)
                if "to" in c and c["to"] < c.get("from", 0):
                    count, speed = int((first - last) / speed), -speed
                if "hold" in c:
                    count, speed = round(c["hold"] * self.fps), 0
                clip.frames = [
                    shot[max(0, min(first + int(i * speed), len(shot) - 1))] for i in range(count)
                ]
            clip.dissolve = round(c.get("dissolve", 0) * self.fps) if self.clips else 0
            clip.start = at - clip.dissolve
            at = clip.start + len(clip)
            self.clips.append(clip)
        self.length = at

    def seconds(self) -> float:
        return self.length / self.fps

    def layer(self, clip: Clip):
        """The words over a clip, drawn once."""
        key = id(clip)
        if key not in self.layers:
            c = clip.spec
            if c.get("card") == "date":
                self.layers[key] = date_layers(self.size, c["lines"])
                return self.layers[key]
            if "card" in c:
                style = "title" if c["card"] == "title" else "card"
                lines = c.get("lines", [])
            else:
                style = c.get("text_at", "low")
                lines = [c["text"]] if isinstance(c.get("text"), str) else c.get("text", [])
            self.layers[key] = (
                words_layer(self.size, lines, style, c.get("lines_size", 15))
                if lines or style == "title"
                else None
            )
        return self.layers[key]

    def clip_frame(self, clip: Clip, i: int) -> Image.Image:
        """A clip's `i`th frame, faded and worded."""
        c = clip.spec
        if clip.frames[i] is None:
            frame = Image.new("RGB", self.size, tuple(c.get("colour", NIGHT)))
        else:
            frame = Image.open(clip.frames[i]).convert("RGB")
            if "turn" in c:
                frame = turned(frame, self.size, eased(c["turn"], i / self.fps))
            if frame.size != self.size:
                frame = ImageOps.fit(
                    frame, self.size, Image.LANCZOS, centering=(c.get("focus", 0.5), 0.5)
                )
            if "card" in c:
                night = Image.new("RGB", self.size, tuple(c.get("colour", NIGHT)))
                frame = Image.blend(frame, night, c.get("dim", 0.55))
        t = i / self.fps
        length = len(clip) / self.fps
        if "lift" in c:
            frame = frame.point([round(255 * (v / 255) ** c["lift"]) for v in range(256)] * 3)
        if c.get("grey"):
            frame = Image.blend(frame, ImageOps.grayscale(frame).convert("RGB"), c["grey"])
        if "zoom" in c:
            a, b = c["zoom"]
            z = a + (b - a) * min(1.0, t / c.get("zoom_over", length))
            w, h = self.size
            x, y = c.get("about", [0.5, 0.5])
            left, top = x * w * (1 - 1 / z), y * h * (1 - 1 / z)
            frame = frame.resize(self.size, Image.BICUBIC, (left, top, left + w / z, top + h / z))
        layer = self.layer(clip)
        if isinstance(layer, list):
            lands = c.get("lands", [0.0, 0.3, 0.9])
            for one, at in zip(layer, lands):
                if t >= at:
                    frame = laid(frame, landed(one, t - at) if at > 0 else one, 1.0)
        elif layer is not None:
            text_from = c.get("text_from", 0.15 if "card" not in c else 0.0)
            text_to = c.get("text_to", length - 0.15)
            fade = c.get("text_fade", 0.4)
            a = min(1.0, (t - text_from) / fade, (text_to - t) / fade) if fade > 0 else 1.0
            frame = laid(frame, layer, a)
        dim = 1.0
        if c.get("fade_in", 0) > 0:
            dim = min(dim, t / c["fade_in"])
        if c.get("fade_out", 0) > 0:
            dim = min(dim, (length - t - 1 / self.fps) / c["fade_out"])
        if dim < 1.0:
            frame = Image.blend(Image.new("RGB", self.size, (0, 0, 0)), frame, max(0.0, dim))
        return frame

    def frame(self, n: int) -> Image.Image:
        """The cut's `n`th frame: a clip's, or two dissolving."""
        shown = [c for c in self.clips if c.start <= n < c.start + len(c)]
        out = self.clip_frame(shown[0], n - shown[0].start)
        if len(shown) > 1:
            nxt = shown[1]
            a = (n - nxt.start + 1) / (nxt.dissolve + 1)
            out = Image.blend(out, self.clip_frame(nxt, n - nxt.start), a)
        t = n / self.fps
        for words in self.spec.get("words", []):
            if words["from"] <= t < words["to"]:
                if words.get("pop"):
                    out = laid(out, landed(self.words(words), t - words["from"]), 1.0)
                    continue
                fade, a = words.get("fade", 0.12), 1.0
                if fade > 0:
                    a = min(1.0, (t - words["from"]) / fade + 0.25, (words["to"] - t) / fade)
                out = laid(out, self.words(words), a)
        for card in self.spec.get("cards", []):
            if card["from"] <= t < card["to"]:
                layer = trailer_cards.drawn(self.size, card, t)
                since = t - trailer_cards.landed_at(card, t)
                out = laid(out, landed(layer, since) if card["kind"] == "review" else layer, 1.0)
        chat = self.spec.get("chat")
        if chat and chat["from"] <= t < chat["to"]:
            come = [m for m in chat["messages"] if m["at"] <= t]
            said = [m for m in come[:-1] if m.get("text") != "..."] + come[-1:]
            shown = said[-chat.get("shows", 4) :]
            key = len(come)
            if ("chat", key) not in self.layers:
                self.layers["chat", key] = chat_layer(self.size, chat, shown)
            out = laid(out, self.layers["chat", key], 1.0)
        return out

    def words(self, words: dict):
        """Words over the whole cut, drawn once."""
        key = id(words)
        if key not in self.layers:
            text = words["text"]
            lines = [text] if isinstance(text, str) else text
            layer = plain_layer if words.get("face") == "plain" else words_layer
            self.layers[key] = layer(
                self.size, lines, words.get("at", "top"), scale=words.get("scale", 1.0)
            )
        return self.layers[key]

    def audio_args(self, total: float) -> tuple[list[str], list[str]]:
        """ffmpeg's inputs and filter for the music and sounds under `total` seconds."""
        inputs, chains, mixed = [], [], []
        music = self.spec.get("music") or []
        for k, one in enumerate(music if isinstance(music, list) else [music]):
            at = one.get("at", 0)
            length = min(one.get("seconds", total), total - at)
            inputs += ["-ss", str(one.get("from", 0)), "-t", f"{length:.3f}"]
            inputs += ["-i", str(self.base / one["file"])]
            fade_out = one.get("fade_out", 2)
            chain = f"[{k + 1}:a]aresample=48000,volume={one.get('gain_db', 0)}dB"
            if one.get("phone"):
                chain += PHONE
            if one.get("fade_in", 0) > 0:
                chain += f",afade=t=in:d={one['fade_in']}"
            chain += f",afade=t=out:st={max(0.0, length - fade_out):.3f}:d={fade_out}"
            chain += f",adelay={int(at * 1000)}|{int(at * 1000)},apad"
            chains.append(chain + f"[m{k}]")
            mixed.append(f"[m{k}]")
        for k, sound in enumerate(self.spec.get("sounds", [])):
            inputs += ["-i", str(self.base / sound["file"])]
            n = sum(1 for a in inputs if a == "-i")
            delay = int(sound["at"] * 1000)
            chains.append(
                f"[{n}:a]aresample=48000,volume={sound.get('gain_db', 0)}dB,"
                f"adelay={delay}|{delay},apad[s{k}]"
            )
            mixed.append(f"[s{k}]")
        for k, clip in enumerate(self.clips):
            c = clip.spec
            if "sound_db" not in c:
                continue
            length = len(clip) / self.fps
            wav = self.base / c["shot"] / "sound.wav"
            inputs += ["-ss", str(c.get("from", 0)), "-t", f"{length:.3f}", "-i", str(wav)]
            n = sum(1 for a in inputs if a == "-i")
            delay = int(clip.start * 1000 / self.fps)
            chains.append(
                f"[{n}:a]aresample=48000,volume={c['sound_db']}dB,afade=t=in:d=0.04,"
                f"afade=t=out:st={max(0.0, length - 0.08):.3f}:d=0.08,"
                f"adelay={delay}|{delay},apad[c{k}]"
            )
            mixed.append(f"[c{k}]")
        if not mixed:
            return [], []
        mix = "".join(mixed) + f"amix=inputs={len(mixed)}:normalize=0:duration=longest"
        mix += f",atrim=0:{total:.3f},volume={self.spec.get('gain_db', 0)}dB"
        mix += ",alimiter=limit=0.79:level=false[a]"
        return inputs, ["-filter_complex", ";".join([*chains, mix]), "-map", "[a]"]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("edit", type=Path)
    parser.add_argument("--sheet", action="store_true", help="a contact sheet, not a film")
    parser.add_argument("--from", dest="start", type=float, default=0.0)
    parser.add_argument("--seconds", type=float)
    args = parser.parse_args()
    spec = json.loads(args.edit.read_text(encoding="utf-8"))
    cut = Cut(spec, ROOT)
    print(f"trailer: {len(cut.clips)} clips, {cut.seconds():.2f} s")
    first = round(args.start * cut.fps)
    last = (
        cut.length
        if args.seconds is None
        else min(cut.length, first + round(args.seconds * cut.fps))
    )
    out = ROOT / spec["out"]
    out.parent.mkdir(parents=True, exist_ok=True)
    if args.sheet:
        sheet(cut, out.with_suffix(".sheet.jpg"))
        return
    total = (last - first) / cut.fps
    audio_in, audio_map = cut.audio_args(total) if first == 0 else ([], [])
    w, h = cut.size
    command = [
        ffmpeg(),
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        f"{w}x{h}",
        "-r",
        str(cut.fps),
        "-i",
        "-",
        *audio_in,
        "-map",
        "0:v",
        *audio_map,
        "-c:v",
        "libx264",
        "-preset",
        "slow",
        "-crf",
        "20",
        "-maxrate",
        "14M",
        "-bufsize",
        "28M",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
        "-t",
        f"{total:.3f}",
        str(out),
    ]
    encoder = subprocess.Popen(command, stdin=subprocess.PIPE)
    for n in range(first, last):
        encoder.stdin.write(cut.frame(n).tobytes())
        if n % 150 == 0:
            print(f"  {n / cut.fps:6.1f} s", flush=True)
    encoder.stdin.close()
    if encoder.wait() != 0:
        sys.exit("trailer: ffmpeg failed")
    print(f"trailer: {out} ({total:.2f} s)")


def sheet(cut: Cut, path: Path) -> None:
    """Every second of the cut, small, in rows of eight: the edit seen at a glance."""
    w, h = cut.size
    w, h = (240, 240 * h // w) if w > h else (180, 180 * h // w)
    seconds = int(cut.seconds())
    rows = (seconds + 7) // 8
    out = Image.new("RGB", (8 * w, rows * h))
    for s in range(seconds):
        im = cut.frame(min(cut.length - 1, s * cut.fps + cut.fps // 2)).resize((w, h))
        ImageDraw.Draw(im).text((4, 4), f"{s}s", fill=(255, 60, 60))
        out.paste(im, ((s % 8) * w, (s // 8) * h))
    out.save(path, quality=85)
    print(f"trailer: {path}")


if __name__ == "__main__":
    main()
