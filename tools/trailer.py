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
The whole sound is put `gain_db` up or down (social networks play at about -14 LUFS).
A clip's `dissolve` is how long it overlaps the one before (seconds); its `sound_db` plays the
shot's own sound (`sound.wav` beside its frames) at that gain, and at `speed` 1 only; `--sheet`
saves a contact sheet of the cut instead of encoding it; `--from S --seconds N` encodes only a
part.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "assets" / "fonts"
# The menu's colours (game/client/src/ui_look.rs) and the splash's night sea.
PAPER = (233, 228, 214)
GOLD = (184, 145, 58)
BOOT = (142, 43, 34)
SAND = (222, 203, 160)
NIGHT = (9, 13, 19)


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


def wrapped(draw, text, face, width):
    """The words broken into lines no wider than `width`; a line break in them is kept."""
    lines = []
    for part in text.split("\n"):
        line = ""
        for word in part.split():
            longer = f"{line} {word}".strip()
            if line and draw.textlength(longer, font=face) > width:
                lines.append(line)
                longer = word
            line = longer
        lines.append(line)
    return lines


def laid(frame, layer, share):
    """A clear layer over a frame, at `share` of its strength."""
    if share <= 0:
        return frame
    if share < 1:
        layer = layer.copy()
        layer.putalpha(layer.getchannel("A").point(lambda v: int(v * share)))
    return Image.alpha_composite(frame.convert("RGBA"), layer).convert("RGB")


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
                clip.frames = [
                    shot[min(first + int(i * speed), len(shot) - 1)] for i in range(count)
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
            if frame.size != self.size:
                frame = ImageOps.fit(
                    frame, self.size, Image.LANCZOS, centering=(c.get("focus", 0.5), 0.5)
                )
            if "card" in c:
                night = Image.new("RGB", self.size, tuple(c.get("colour", NIGHT)))
                frame = Image.blend(frame, night, c.get("dim", 0.55))
        t = i / self.fps
        length = len(clip) / self.fps
        layer = self.layer(clip)
        if layer is not None:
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
                fade = words.get("fade", 0.12)
                a = min(1.0, (t - words["from"]) / fade + 0.25, (words["to"] - t) / fade)
                out = laid(out, self.words(words), a)
        return out

    def words(self, words: dict):
        """Words over the whole cut, drawn once."""
        key = id(words)
        if key not in self.layers:
            text = words["text"]
            lines = [text] if isinstance(text, str) else text
            self.layers[key] = words_layer(
                self.size, lines, words.get("at", "top"), scale=words.get("scale", 1.0)
            )
        return self.layers[key]

    def audio_args(self, total: float) -> tuple[list[str], list[str]]:
        """ffmpeg's inputs and filter for the music and sounds under `total` seconds."""
        inputs, chains, mixed = [], [], []
        music = self.spec.get("music")
        if music:
            inputs += ["-ss", str(music.get("from", 0)), "-i", str(self.base / music["file"])]
            fade_out = music.get("fade_out", 2)
            chain = f"[1:a]aresample=48000,volume={music.get('gain_db', 0)}dB"
            if music.get("fade_in", 0) > 0:
                chain += f",afade=t=in:d={music['fade_in']}"
            chain += f",afade=t=out:st={max(0.0, total - fade_out):.3f}:d={fade_out}"
            chains.append(chain + "[m]")
            mixed.append("[m]")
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
