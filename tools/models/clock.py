"""A clock's face, as every wall clock of hers has and the film's own (public.py, film.py)."""

import math

from kit import join, lathe, move, prism
from mathutils import Matrix, Vector

NUMERALS = ("XII", "I", "II", "III", "IIII", "V", "VI", "VII", "VIII", "IX", "X", "XI")


def stroke(foot, head, wide, deep=0.0012):
    """A painted stroke on a dial, from a point to another, as (x, z)."""
    way = Vector((head[0] - foot[0], head[1] - foot[1]))
    side = Vector((-way.y, way.x)).normalized() * wide / 2
    ends = [
        (foot[0] - side.x, foot[1] - side.y),
        (foot[0] + side.x, foot[1] + side.y),
        (head[0] + side.x, head[1] + side.y),
        (head[0] - side.x, head[1] - side.y),
    ]
    return prism(ends, deep, "-Y")


def numeral(text, reach, tall):
    """A Roman numeral stood on a dial at twelve, its foot toward the middle."""
    wides = {"I": 0.0052, "V": 0.0115, "X": 0.0115}
    span, strokes = sum(wides[letter] for letter in text), []
    x = -span / 2
    for letter in text:
        w = wides[letter]
        a, b, mid = x + 0.001, x + w - 0.001, x + w / 2
        if letter == "I":
            strokes.append(stroke((mid, reach), (mid, reach + tall), 0.0028))
        elif letter == "V":
            strokes += [
                stroke((mid, reach), (a, reach + tall), 0.003),
                stroke((mid, reach), (b, reach + tall), 0.0014),
            ]
        else:
            strokes += [
                stroke((b, reach), (a, reach + tall), 0.003),
                stroke((a, reach), (b, reach + tall), 0.0014),
            ]
        x += w
    return strokes


def clock_face(centre, radius=0.16, shows=(10, 10)):
    """A clock's pieces about a centre on a face toward -Y: its bezel, its dial, its figures and hands."""
    r = radius
    bezel = [
        (r - 0.004, 0.0),
        (r - 0.001, 0.003),
        (r, 0.008),
        (r - 0.001, 0.016),
        (r - 0.0045, 0.02),
        (r - 0.0055, 0.026),
        (r - 0.0055, 0.031),
        (r - 0.0085, 0.0385),
        (r - 0.0135, 0.0435),
        (r - 0.0185, 0.045),
        (r - 0.022, 0.0435),
        (r - 0.0235, 0.039),
        (r - 0.0265, 0.036),
        (r - 0.0275, 0.0305),
        (r - 0.0275, 0.0),
    ]
    brass = move(lathe(bezel, 48, "-Y"), centre)
    dial = move(lathe([(r - 0.0265, 0.0295), (r * 0.5, 0.0315), (0.0, 0.032)], 48, "-Y"), centre)
    marks = []
    for hour in range(12):
        turned_to = Matrix.Rotation(2 * math.pi * hour / 12, 4, "Y")
        for piece in numeral(NUMERALS[hour], r * 0.565, r * 0.17):
            marks.append(move(piece, matrix=turned_to @ Matrix.Translation((0.0, -0.0315, 0.0))))
        for minute in range(5):
            tick = stroke(
                (0.0, r * 0.766),
                (0.0, r * (0.808 if minute else 0.8)),
                0.0014 if minute else 0.0042,
            )
            marks.append(
                move(
                    tick,
                    matrix=Matrix.Rotation(2 * math.pi * (hour + minute / 5) / 12, 4, "Y")
                    @ Matrix.Translation((0.0, -0.0305, 0.0)),
                )
            )
    hour, minute = shows
    hour_hand = [
        (-0.0022, -0.018),
        (0.0022, -0.018),
        (0.0022, r * 0.3),
        (0.0085, r * 0.37),
        (0.0022, r * 0.45),
        (0.0, r * 0.52),
        (-0.0022, r * 0.45),
        (-0.0085, r * 0.37),
        (-0.0022, r * 0.3),
    ]
    minute_hand = [
        (-0.002, -0.028),
        (0.002, -0.028),
        (0.0016, r * 0.55),
        (0.0045, r * 0.6),
        (0.0, r * 0.76),
        (-0.0045, r * 0.6),
        (-0.0016, r * 0.55),
    ]
    for outline, turn_, out in (
        (hour_hand, 30.0 * hour + minute / 2, 0.0345),
        (minute_hand, 6.0 * minute, 0.0365),
    ):
        hand = prism(outline, 0.0012, "-Y")
        marks.append(
            move(
                hand,
                matrix=Matrix.Rotation(math.radians(turn_), 4, "Y")
                @ Matrix.Translation((0.0, -out, 0.0)),
            )
        )
    marks.append(
        move(
            lathe([(0.0055, 0.032), (0.0055, 0.0375), (0.0035, 0.0395), (0.0, 0.04)], 12, "-Y"),
            (0.0, 0.0, 0.0),
        )
    )
    return brass, dial, move(join(*marks), centre)
