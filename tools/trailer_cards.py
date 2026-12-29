"""What tools/trailer.py lays over a joke: error windows, a speedrun's stopwatch, a review,
a satnav's next turn.

A cut's `cards` is a list, each shown from its `from` to its `to` (seconds of the cut):
    {"kind": "windows", "windows": [{"at": 0.5, "x": 0.5, "y": 0.4, "title": "Titanic.exe",
      "text": "Titanic is not responding.", "buttons": ["Wait", "Swim"], "lit": 0}],
     "cursor": [[0.8, 0.9, 0.9], [1.4, 0.4, 0.45]]}
    {"kind": "splits", "title": "Titanic, any%", "starts": 0.5, "ends": 6.1,
     "splits": [{"at": 2.0, "name": "Make a friend"}]}
    {"kind": "review", "stars": 1, "text": "The pool was in my room.", "by": "Cabin 12"}
    {"kind": "route", "turns": "left", "text": "200 m"}
`at`, `starts` and `ends`, and a cursor's first number, are seconds of the cut; places are shares of
the frame, 0 to 1 across and down. A route `turns` left, or is over (`arrived`). A window lands at its `at` and stays, the later over the earlier.
"""

from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FONTS = Path(__file__).resolve().parent.parent / "assets" / "fonts"
WHITE = (255, 255, 255, 255)
INK = (22, 26, 34, 255)


def plain(size: float, weight: int = 800) -> ImageFont.FreeTypeFont:
    """Inter at a size, heavy: a joke's words, and a chat's."""
    face = ImageFont.truetype(str(FONTS / "inter.ttf"), int(size))
    face.set_variation_by_axes([32, weight])
    return face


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


def clock(seconds: float) -> str:
    """A stopwatch's reading: 0:03.48."""
    hundredths = round(max(0.0, seconds) * 100)
    return f"{hundredths // 6000}:{hundredths // 100 % 60:02d}.{hundredths % 100:02d}"


def digits(draw, right, y, text, face, fill):
    """A reading set flush right, each figure in a cell of one width, so that it holds still."""
    cell = draw.textlength("0", font=face)
    x = right
    for char in reversed(text):
        wide = cell if char.isdigit() else draw.textlength(char, font=face)
        x -= wide
        draw.text((x + wide / 2, y), char, font=face, fill=fill, anchor="mm")


def windows(size, card, t):
    """The error windows come so far, and the pointer."""
    w, h = size
    k = min(w, h) / 1080
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    title, text, button = plain(38 * k, 700), plain(50 * k, 560), plain(42 * k, 700)
    for one in card["windows"]:
        if t < one["at"]:
            continue
        wide = one.get("wide", 0.8) * w
        rows = wrapped(draw, one["text"], text, wide - 180 * k)
        high = (76 + 60 + 64 * len(rows) + 50 + 92 + 40) * k
        x, y = one["x"] * w - wide / 2, one["y"] * h - high / 2
        draw.rounded_rectangle(
            [x + 10 * k, y + 14 * k, x + wide + 10 * k, y + high + 14 * k],
            radius=18 * k,
            fill=(0, 0, 0, 110),
        )
        draw.rounded_rectangle([x, y, x + wide, y + high], radius=18 * k, fill=(244, 245, 248, 255))
        draw.rounded_rectangle(
            [x, y, x + wide, y + 76 * k],
            radius=18 * k,
            fill=(38, 92, 170, 255),
            corners=(True, True, False, False),
        )
        middle = y + 38 * k
        draw.text((x + 28 * k, middle), one["title"], font=title, fill=WHITE, anchor="lm")
        cx, r = x + wide - 42 * k, 13 * k
        for a, b in ((-1, -1), (-1, 1)):
            draw.line(
                [cx + a * r, middle + b * r, cx - a * r, middle - b * r],
                fill=WHITE,
                width=int(5 * k),
            )
        mark_x, mark_y, mark_r = x + 78 * k, y + 76 * k + 60 * k + 32 * k, 42 * k
        draw.ellipse(
            [mark_x - mark_r, mark_y - mark_r, mark_x + mark_r, mark_y + mark_r],
            fill=(206, 48, 42, 255),
        )
        draw.text((mark_x, mark_y), "!", font=plain(64 * k, 900), fill=WHITE, anchor="mm")
        for i, row in enumerate(rows):
            draw.text(
                (x + 144 * k, y + (76 + 60 + 32 + 64 * i) * k),
                row,
                font=text,
                fill=INK,
                anchor="lm",
            )
        right = x + wide - 34 * k
        for i, name in reversed(list(enumerate(one.get("buttons", ["OK"])))):
            bw = max(190 * k, draw.textlength(name, font=button) + 70 * k)
            top = y + high - 132 * k
            lit = one.get("lit") == i
            draw.rounded_rectangle(
                [right - bw, top, right, top + 92 * k],
                radius=12 * k,
                fill=(38, 92, 170, 255) if lit else (222, 225, 231, 255),
            )
            draw.text(
                (right - bw / 2, top + 46 * k),
                name,
                font=button,
                fill=WHITE if lit else INK,
                anchor="mm",
            )
            right -= bw + 22 * k
    path = card.get("cursor", [])
    if path and t >= path[0][0]:
        x, y = path[-1][1:]
        for (a, ax, ay), (b, bx, by) in zip(path, path[1:]):
            if a <= t < b:
                s = (t - a) / (b - a)
                s = s * s * (3 - 2 * s)
                x, y = ax + (bx - ax) * s, ay + (by - ay) * s
                break
        arrow = [(0, 0), (0, 17), (4, 13.4), (6.6, 19.4), (9.4, 18.2), (6.8, 12.4), (12, 12.2)]
        draw.polygon(
            [(x * w + px * 5 * k, y * h + py * 5 * k) for px, py in arrow],
            fill=WHITE,
            outline=(10, 12, 16, 255),
            width=int(4 * k),
        )
    return layer


def splits(size, card, t):
    """A speedrun's stopwatch: its splits so far, then the running time, green, gold once done."""
    w, h = size
    k = min(w, h) / 1080
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    title, row, big = plain(50 * k, 800), plain(48 * k, 600), plain(130 * k, 800)
    wide, step = 860 * k, 76 * k
    x, y = (w - wide) / 2, h * card.get("top", 0.13)
    high = 96 * k + step * len(card["splits"]) + 176 * k
    draw.rounded_rectangle([x, y, x + wide, y + high], radius=16 * k, fill=(12, 14, 18, 215))
    draw.text((x + wide / 2, y + 50 * k), card["title"], font=title, fill=WHITE, anchor="mm")
    y += 96 * k
    for one in card["splits"]:
        done = t >= one["at"]
        if done:
            draw.rectangle([x, y, x + wide, y + step], fill=(34, 66, 128, 150))
        ink = WHITE if done else (150, 156, 168, 255)
        draw.text((x + 36 * k, y + step / 2), one["name"], font=row, fill=ink, anchor="lm")
        reading = clock(one["at"] - card["starts"]) if done else "-"
        digits(draw, x + wide - 36 * k, y + step / 2, reading, row, ink)
        y += step
    over = t >= card["ends"]
    colour = (255, 206, 74, 255) if over else (92, 214, 118, 255)
    reading = clock(min(t, card["ends"]) - card["starts"])
    digits(draw, x + wide - 36 * k, y + 88 * k, reading, big, colour)
    return layer


def star(draw, x, y, r, fill):
    """A five-pointed star round a point."""
    points = []
    for i in range(10):
        a, reach = math.pi * (i / 5 - 0.5), r if i % 2 == 0 else r * 0.42
        points.append((x + reach * math.cos(a), y + reach * math.sin(a)))
    draw.polygon(points, fill=fill)


def review(size, card, _t):
    """A review of the cruise: its stars, its words, who wrote it."""
    w, h = size
    k = min(w, h) / 1080
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    text, by = plain(74 * k, 760), plain(46 * k, 560)
    wide = 900 * k
    rows = wrapped(draw, card["text"], text, wide - 120 * k)
    high = (180 + 92 * len(rows) + 110) * k
    x, y = (w - wide) / 2, h * card.get("top", 0.14)
    draw.rounded_rectangle([x, y, x + wide, y + high], radius=36 * k, fill=(250, 250, 252, 245))
    for i in range(5):
        fill = (246, 178, 32, 255) if i < card["stars"] else (212, 216, 224, 255)
        star(draw, x + (104 + 104 * i) * k, y + 98 * k, 46 * k, fill)
    y += 172 * k
    for line in rows:
        draw.text((x + 60 * k, y + 46 * k), line, font=text, fill=INK, anchor="lm")
        y += 92 * k
    draw.text((x + 60 * k, y + 52 * k), card["by"], font=by, fill=(98, 106, 122, 255), anchor="lm")
    return layer


def route(size, card, _t):
    """A satnav's banner: the way to turn, or the flag of having arrived, and how far."""
    w, h = size
    k = min(w, h) / 1080
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    face = plain(card.get("scale", 1.0) * 100 * k, 800)
    wide, high = 900 * k, 230 * k
    x, y = (w - wide) / 2, h * card.get("top", 0.12)
    draw.rounded_rectangle([x, y, x + wide, y + high], radius=34 * k, fill=(22, 128, 74, 250))
    cx, cy, line = x + 130 * k, y + high / 2, int(26 * k)
    if card["turns"] == "left":
        draw.line([cx + 44 * k, cy + 74 * k, cx + 44 * k, cy - 34 * k], fill=WHITE, width=line)
        draw.line([cx + 56 * k, cy - 34 * k, cx - 30 * k, cy - 34 * k], fill=WHITE, width=line)
        draw.polygon(
            [(cx - 26 * k, cy - 84 * k), (cx - 26 * k, cy + 16 * k), (cx - 84 * k, cy - 34 * k)],
            fill=WHITE,
        )
    else:
        cell = 26 * k
        draw.line([cx - 56 * k, cy - 76 * k, cx - 56 * k, cy + 80 * k], fill=WHITE, width=line // 2)
        for row in range(3):
            for column in range(4):
                fx, fy = cx - 48 * k + column * cell, cy - 76 * k + row * cell
                fill = WHITE if (row + column) % 2 == 0 else (14, 20, 24, 255)
                draw.rectangle([fx, fy, fx + cell, fy + cell], fill=fill)
    draw.text((x + 250 * k, cy), card["text"], font=face, fill=WHITE, anchor="lm")
    return layer


KINDS = {"windows": windows, "splits": splits, "review": review, "route": route}


def drawn(size, card, t):
    """A card as it stands at second `t` of the cut."""
    return KINDS[card["kind"]](size, card, t)


def landed_at(card, t):
    """When what a card shows at `t` last landed: a window's `at`, or the card's own `from`."""
    come = [one["at"] for one in card.get("windows", []) if one["at"] <= t]
    return max(come, default=card["from"])
