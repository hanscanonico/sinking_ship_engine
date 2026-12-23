"""Carving in relief, laid out as heights over a grid: numpy alone, so it is judged as a shaded picture before Blender.

A Field is so many millimetres wide and tall, its x to the right and its y down, as one reads a photograph of the
thing with a rule beside it; its heights are metres out of the face. Shapes are laid on one after another, each over
what is there. `honour_and_glory` is the picture round the grand staircase's clock, after the Olympic's (ADR 0404).
"""

import math

import numpy as np

NONE = -1.0


def smooth(points, per=8, closed=False):
    """A Catmull-Rom line through the points; any more columns than two are carried along it."""
    p = np.asarray(points, float)
    count = len(p)
    if count < 3:
        t = np.linspace(0.0, 1.0, per + 1)[:, None]
        return p[0] * (1.0 - t) + p[-1] * t
    rows = []
    for i in range(count if closed else count - 1):
        if closed:
            a, b, c, d = (p[(i + k) % count] for k in (-1, 0, 1, 2))
        else:
            b, c = p[i], p[i + 1]
            a = p[i - 1] if i > 0 else 2.0 * b - c
            d = p[i + 2] if i + 2 < count else 2.0 * c - b
        for step in range(per):
            t = step / per
            rows.append(
                0.5
                * (
                    2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t**3
                )
            )
    rows.append(p[0] if closed else p[-1])
    return np.array(rows)


class Field:
    def __init__(self, wide, tall, step):
        self.step = step
        self.x = np.arange(0.0, wide + step * 0.5, step)
        self.y = np.arange(0.0, tall + step * 0.5, step)
        self.X, self.Y = np.meshgrid(self.x, self.y)
        self.h = np.zeros_like(self.X)

    # ---- where a point lies against a line

    def window(self, line, reach):
        """The part of the grid within reach of a line, as slices."""
        lo, hi = line[:, :2].min(axis=0) - reach, line[:, :2].max(axis=0) + reach
        x0, x1 = np.searchsorted(self.x, (lo[0], hi[0]))
        y0, y1 = np.searchsorted(self.y, (lo[1], hi[1]))
        return slice(y0, max(y1, y0)), slice(x0, max(x1, x0))

    def off(self, line, at):
        """How far each point is off a line, how far along it that is (0 to 1), and to which side."""
        X, Y = self.X[at], self.Y[at]
        a, b = line[:-1, :2], line[1:, :2]
        long = np.hypot(*(b - a).T)
        reach = np.concatenate([[0.0], np.cumsum(long)])
        best = np.full(X.shape, np.inf)
        along, side = np.zeros(X.shape), np.ones(X.shape)
        for k in range(len(a)):
            if long[k] < 1e-9:
                continue
            ux, uy = (b[k] - a[k]) / long[k]
            dx, dy = X - a[k][0], Y - a[k][1]
            t = np.clip(dx * ux + dy * uy, 0.0, long[k])
            d = np.hypot(dx - t * ux, dy - t * uy)
            near = d < best
            best = np.where(near, d, best)
            along = np.where(near, (reach[k] + t) / reach[-1], along)
            side = np.where(near, np.where(ux * dy - uy * dx < 0.0, -1.0, 1.0), side)
        return best, along, side

    def within(self, line, at):
        """Which points a closed line goes round."""
        X, Y = self.X[at], self.Y[at]
        inside = np.zeros(X.shape, bool)
        for (ax, ay), (bx, by) in zip(line[:-1, :2], line[1:, :2]):
            if ay != by:
                cross = (ay > Y) != (by > Y)
                inside ^= cross & (X < (bx - ax) * (Y - ay) / (by - ay) + ax)
        return inside

    # ---- laying shapes on

    def over(self, at, shape, level=None, melt=0.0):
        """What is there gives way to a shape, but where it stands higher; at a level, wherever the shape is.
        Melting, the two run into each other over so many metres of height."""
        old = self.h[at]
        there = shape > NONE
        if level is not None:
            shape = np.where(there, np.maximum(level + shape, 0.0), old)
        if melt > 0.0:
            blend = np.maximum(melt - np.abs(old - shape), 0.0) ** 2 / (4.0 * melt)
            self.h[at] = np.where(there, np.maximum(old, shape) + blend, old)
        elif level is None:
            self.h[at] = np.maximum(old, shape)
        else:
            self.h[at] = shape

    def rounded(self, points, high, at=None, per=8, flat=1.0):
        """A round thing along a line of (x, y, radius), as its heights and where they are."""
        line = smooth(points, per)
        at = at or self.window(line, line[:, 2].max())
        d, along, _ = self.off(line, at)
        reach = np.concatenate([[0.0], np.cumsum(np.hypot(*np.diff(line[:, :2], axis=0).T))])
        radius = np.interp(along, reach / reach[-1], line[:, 2])
        t = np.clip(d / np.maximum(radius, 1e-6), 0.0, 1.0)
        return at, np.where(d < radius, high * (1.0 - t ** (2.0 * flat)) ** 0.5, NONE)

    def limb(self, points, high, level=None, per=8, flat=1.0, melt=0.0):
        """Flat over 1 squares its shoulders."""
        at, shape = self.rounded(points, high, None, per, flat)
        self.over(at, shape, level, melt)

    def dent(self, points, deep, per=8):
        at, shape = self.rounded(points, deep, None, per)
        self.h[at] = np.maximum(self.h[at] - np.maximum(shape, 0.0), 0.0)

    def dome(self, x, y, wide, tall, high, level=0.0, melt=0.0):
        at = self.window(np.array([[x, y]]), max(wide, tall))
        d = np.hypot((self.X[at] - x) / wide, (self.Y[at] - y) / tall)
        self.over(
            at, np.where(d < 1.0, high * np.sqrt(np.clip(1.0 - d * d, 0.0, 1.0)), NONE), level, melt
        )

    def puff(self, outline, high, soft, folds=(), level=None, per=6, bones=(), melt=0.0):
        """A cushion of an outline, rising over its soft edge: over bones, (points of (x, y, radius), high), that
        show through it, and in folds, (points of (x, y, half width), high)."""
        line = smooth(outline, per, True)
        at = self.window(line, self.step)
        d, _, _ = self.off(line, at)
        inside = self.within(line, at)
        t = np.clip(d / soft, 0.0, 1.0)
        rise = high * np.sqrt(t * (2.0 - t))
        for points, tall in bones:
            bone = np.maximum(self.rounded(points, tall, at)[1], 0.0) * np.sqrt(t * (2.0 - t))
            rise = (
                np.maximum(rise, bone) + np.maximum(0.012 - np.abs(rise - bone), 0.0) ** 2 / 0.048
            )
        ridge = np.zeros(rise.shape)
        for points, tall in folds:
            along_ = smooth(points, 8)
            off, along, side = self.off(along_, at)
            reach = np.concatenate([[0.0], np.cumsum(np.hypot(*np.diff(along_[:, :2], axis=0).T))])
            width = np.interp(along, reach / reach[-1], along_[:, 2])
            # Steeper to one side, as cloth falls.
            u = off / np.maximum(width * np.where(side > 0, 0.7, 1.35), 1e-6)
            crest = np.cos(0.5 * np.pi * np.clip(u, 0.0, 1.0)) ** 1.4
            ends = np.clip(np.minimum(along, 1.0 - along) / 0.15, 0.2, 1.0)
            ridge = np.maximum(ridge, tall * crest * ends)
        rise = rise + ridge * np.clip(d / (0.5 * soft), 0.0, 1.0)
        self.over(at, np.where(inside, rise, NONE), level, melt)

    def leaf(self, x, y, turn, long, wide, high, lobes=3, level=0.0):
        """An acanthus leaf from its stem's end, its tip curled up; turn in degrees from the right, down."""
        reach = long + wide
        at = self.window(np.array([[x, y]]), reach)
        c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        dx, dy = self.X[at] - x, self.Y[at] - y
        u, v = (dx * c + dy * s) / long, (-dx * s + dy * c) / wide
        t = np.clip(u, 0.0, 1.0)
        edge = np.sin(math.pi * t**0.8) ** 0.75
        if lobes:
            edge = edge * (0.80 + 0.20 * np.abs(np.cos(math.pi * lobes * t)))
        inside = (u > 0.0) & (u < 1.0) & (np.abs(v) < edge)
        across = np.abs(v) / np.maximum(edge, 1e-6)
        rise = (0.35 + 0.65 * t) * (1.0 - 0.55 * across**2)
        rise = rise - 0.28 * np.exp(-((v / 0.09) ** 2)) * (1.0 - 0.5 * t)
        if lobes:
            rise = rise - 0.12 * (0.5 - 0.5 * np.cos(2.0 * math.pi * lobes * (t + 0.18 * across)))
        self.over(at, np.where(inside, high * np.maximum(rise, 0.05), NONE), level)

    def berry(self, x, y, radius, high, level=0.0):
        at = self.window(np.array([[x, y]]), radius)
        d = np.hypot(self.X[at] - x, self.Y[at] - y) / radius
        dome = high * np.sqrt(np.clip(1.0 - d * d, 0.0, 1.0))
        self.over(at, np.where(d < 1.0, dome, NONE), level)

    def rose(self, x, y, radius, high, petals=5, turn=0.0, level=0.0):
        at = self.window(np.array([[x, y]]), radius)
        dx, dy = self.X[at] - x, self.Y[at] - y
        d, a = np.hypot(dx, dy) / radius, np.arctan2(dy, dx) + turn
        for size, tall, on in ((1.0, 0.65, 0.0), (0.62, 0.95, math.pi / petals)):
            edge = size * (0.78 + 0.22 * np.abs(np.cos(petals * (a + on) / 2.0)))
            t = d / edge
            cup = tall * (0.55 + 0.45 * t**1.5) * np.clip((1.0 - t) / 0.12, 0.0, 1.0) ** 0.5
            groove = 1.0 - 0.35 * np.exp(-((np.sin(petals * (a + on) / 2.0) / 0.25) ** 2)) * t
            self.over(at, np.where(t < 1.0, high * cup * groove, NONE), level)
        self.berry(x, y, radius * 0.24, high * 0.9, level)

    def shaded(self, light=(-0.55, -0.65, 0.55)):
        """A picture of it, 0 to 1: a raking light, darker where it is shut in."""
        gy, gx = np.gradient(self.h * 1000.0, self.step)
        n = np.dstack([-gx, -gy, np.ones_like(gx)])
        n /= np.linalg.norm(n, axis=2, keepdims=True)
        way = np.array(light) / np.linalg.norm(light)
        lit = np.clip((n * way).sum(axis=2), 0.0, 1.0)
        return np.clip((0.28 + 0.85 * lit) * self.open_() ** 1.2, 0.0, 1.0)

    def open_(self, reach=(6.0, 14.0, 30.0)):
        """How open each point is, 0 to 1, by the ground about it."""
        shut = np.zeros_like(self.h)
        ways = [math.pi * k / 6.0 for k in range(12)]
        for a in ways:
            steepest = np.zeros_like(self.h)
            for far in reach:
                dx, dy = round(far * math.cos(a) / self.step), round(far * math.sin(a) / self.step)
                there = shifted(self.h, dy, dx)
                run = max(math.hypot(dx, dy) * self.step, 1e-6) / 1000.0
                steepest = np.maximum(steepest, (there - self.h) / run)
            shut += np.sin(np.arctan(steepest))
        return np.clip(1.0 - shut / len(ways), 0.0, 1.0)


def shifted(h, dy, dx):
    """The grid's value so many rows and columns on, its edge's past its edge."""
    rows = np.clip(np.arange(h.shape[0]) + dy, 0, h.shape[0] - 1)
    columns = np.clip(np.arange(h.shape[1]) + dx, 0, h.shape[1] - 1)
    return h[np.ix_(rows, columns)]


# ---- the picture round the clock, 786 mm by 1160 as the photograph is squared up

WIDE, TALL = 786.0, 1160.0
# The photograph's millimetres down are so many of ours: its dial is an oval, and was round.
SQUAT = 0.87
CLOCK = (402.0, 443.0)
DIAL = 118.0


def wing(field, outline, shoulder, quills, way, level=0.002):
    """Folded: long quills under rows of short feathers, the thick of it at the shoulder."""
    field.puff(outline, 0.017, 14.0, quills, level)
    for row, (count, long) in enumerate(((5, 40), (5, 38), (4, 34), (4, 30))):
        for k in range(count):
            x = shoulder[0] + way * (row * 1.5 + (k - (count - 1) / 2) * 10.0)
            field.leaf(
                x,
                shoulder[1] + 128 - 34 * row + 3 * (k % 2),
                90,
                long,
                8.5,
                0.012,
                0,
                level + 0.013 + 0.001 * row,
            )


def head(field, x, y, way, level):
    """A woman's head in profile, looking to +x or -x by `way`; x, y the middle of her skull."""

    def at(points):
        return [(x + way * px, y + py, *more) for px, py, *more in points]

    field.limb(at([(-10, 44, 27), (-22, 84, 29), (-34, 118, 33)]), 0.024, level, melt=0.006)
    face = [
        (26, -54),
        (46, -36),
        (50, -18),
        (57, -2),
        (68, 14),
        (56, 21),
        (60, 30),
        (55, 35),
        (59, 42),
        (53, 50),
        (56, 62),
        (44, 76),
        (14, 70),
        (-14, 36),
        (-22, -10),
        (-4, -44),
    ]
    field.puff(at(face), 0.032, 24.0, level=level + 0.004)
    field.dent(at([(30, -14, 9), (44, -13, 10)]), 0.007)
    field.dome(x + way * 40, y - 12, 7, 5, 0.004, level + 0.030, 0.002)
    field.limb(at([(26, -26, 4), (42, -28, 5), (51, -20, 4)]), 0.004, level + 0.031, melt=0.003)
    field.limb(at([(52, -10, 5), (62, 12, 6)]), 0.005, level + 0.027, melt=0.004)
    field.dent(at([(42, 35, 2.5), (60, 34, 3.5)]), 0.007)
    hair = [
        (44, -48),
        (20, -76),
        (-24, -80),
        (-60, -58),
        (-74, -16),
        (-64, 26),
        (-40, 44),
        (-22, 30),
        (-12, 4),
        (4, -18),
        (30, -32),
    ]
    waves = [
        ([(40, -44, 6), (12, -48, 7), (-14, -26, 8), (-28, 8, 7), (-40, 36, 5)], 0.009),
        ([(34, -56, 6), (4, -60, 7), (-28, -38, 8), (-42, -2, 8), (-54, 26, 5)], 0.009),
        ([(24, -68, 5), (-6, -72, 7), (-42, -48, 8), (-58, -12, 7), (-62, 14, 5)], 0.009),
        ([(42, -36, 5), (22, -36, 7), (0, -10, 7), (-16, 20, 5)], 0.008),
    ]
    field.puff(at(hair), 0.036, 20.0, [(at(line), high) for line, high in waves], level + 0.005)
    # A fillet, and the knot behind.
    field.limb(at([(38, -52, 5), (2, -70, 6), (-34, -66, 6), (-64, -34, 5)]), 0.049, level + 0.002)
    field.dome(x - way * 72, y + 14, 20, 24, 0.040, level + 0.002)
    for k in range(3):
        field.limb(
            at([(-60, 2 + 13 * k, 4), (-74, 0 + 13 * k, 5), (-88, 8 + 11 * k, 4)]),
            0.0435,
            level + 0.002,
            melt=0.002,
        )


def left_woman(field):
    """She stands with one foot on the globe and holds a pen up to the clock."""
    wing(
        field,
        [
            (98, 190),
            (84, 118),
            (56, 98),
            (28, 116),
            (18, 220),
            (16, 520),
            (24, 800),
            (50, 940),
            (66, 780),
            (74, 520),
            (88, 330),
        ],
        (54, 150),
        [
            ([(30, 240, 7), (26, 520, 8), (32, 760, 7), (46, 900, 4)], 0.008),
            ([(48, 260, 7), (42, 520, 8), (46, 740, 7), (52, 860, 4)], 0.008),
            ([(66, 270, 7), (58, 480, 8), (60, 680, 6)], 0.008),
        ],
        1.0,
    )
    field.limb(
        [(96, 196, 17), (82, 124, 18), (54, 108, 18), (32, 132, 15), (26, 210, 11)],
        0.026,
        0.004,
        melt=0.004,
    )
    # The arm that reaches up to the cloth over the clock.
    field.limb(
        [(200, 290, 30), (250, 252, 24), (298, 230, 18), (334, 217, 14)], 0.027, 0.004, melt=0.004
    )
    field.limb([(330, 217, 16), (350, 208, 12), (364, 198, 6)], 0.028, 0.005, melt=0.004)
    # The leg she stands on, the gown falling from the knot at her waist.
    gown = [
        (62, 560),
        (50, 700),
        (56, 820),
        (68, 940),
        (64, 1050),
        (76, 1122),
        (104, 1130),
        (128, 1112),
        (156, 1126),
        (196, 1104),
        (194, 980),
        (190, 820),
        (200, 620),
        (150, 540),
    ]
    long = [
        ([(172, 606, 7), (112, 680, 12), (70, 780, 13), (62, 860, 8)], 0.013),
        ([(180, 616, 7), (128, 716, 13), (90, 850, 15), (80, 1000, 13), (84, 1116, 11)], 0.016),
        ([(186, 636, 6), (146, 760, 12), (120, 900, 14), (110, 1030, 13), (116, 1120, 11)], 0.017),
        ([(188, 660, 5), (168, 790, 10), (150, 920, 12), (142, 1040, 12), (146, 1118, 11)], 0.015),
        ([(166, 588, 6), (108, 634, 10), (62, 696, 10)], 0.011),
        ([(178, 880, 7), (172, 1000, 9), (174, 1108, 9)], 0.012),
    ]
    field.puff(
        gown,
        0.020,
        30.0,
        long,
        0.005,
        bones=[([(140, 560, 60), (118, 760, 46), (116, 960, 38), (122, 1090, 34)], 0.030)],
    )
    field.limb([(116, 1118, 14), (146, 1134, 13), (188, 1138, 8)], 0.026, 0.006)
    # The bent leg: thigh to knee to ankle, the cloth hung in loops from it.
    skirt = [
        (196, 566),
        (252, 600),
        (306, 668),
        (336, 738),
        (338, 800),
        (320, 876),
        (294, 946),
        (270, 1004),
        (236, 1014),
        (212, 968),
        (200, 860),
        (194, 720),
    ]
    hung = [
        ([(200, 632, 6), (222, 690, 10), (262, 712, 11), (304, 694, 7)], 0.013),
        ([(200, 664, 6), (218, 744, 11), (262, 772, 12), (318, 732, 8)], 0.015),
        ([(202, 704, 6), (216, 806, 12), (250, 832, 13), (292, 798, 11), (328, 752, 7)], 0.016),
        ([(208, 800, 6), (228, 894, 11), (264, 876, 12), (302, 820, 10), (330, 782, 6)], 0.015),
        ([(214, 880, 6), (230, 960, 11), (260, 942, 12), (298, 874, 10)], 0.014),
        ([(220, 950, 5), (240, 1000, 9), (262, 980, 9), (288, 932, 6)], 0.010),
    ]
    shank = [
        ([(200, 590, 46), (262, 660, 48), (312, 752, 40)], 0.044),
        ([(314, 756, 38), (290, 880, 30), (258, 1000, 24)], 0.038),
    ]
    field.puff(skirt, 0.022, 26.0, hung, 0.008, bones=shank)
    # The mantle's edge falls between them in a zigzag.
    fall = [
        (178, 604),
        (198, 660),
        (184, 716),
        (208, 770),
        (180, 812),
        (208, 852),
        (178, 892),
        (204, 950),
        (184, 1010),
        (204, 1064),
        (176, 1056),
        (162, 960),
        (160, 860),
        (156, 760),
        (164, 660),
    ]
    pleats = [
        ([(176, 640, 6), (172, 760, 9), (168, 880, 9), (180, 1040, 7)], 0.010),
        ([(190, 660, 4), (190, 780, 6), (188, 900, 6), (192, 1040, 5)], 0.007),
    ]
    field.puff(fall, 0.034, 12.0, pleats, 0.010)
    # The globe, and her foot on it.
    field.dome(264, 1112, 56, 56, 0.046, 0.002)
    field.limb(
        [(254, 984, 19), (256, 1024, 18), (282, 1046, 16), (316, 1068, 9)], 0.044, 0.010, melt=0.003
    )
    # Body and sleeve.
    body = [
        (92, 270),
        (150, 240),
        (212, 258),
        (234, 316),
        (220, 390),
        (222, 470),
        (196, 512),
        (120, 492),
        (84, 440),
        (72, 350),
    ]
    drawn = [
        ([(108, 268, 6), (134, 336, 9), (176, 384, 9), (212, 398, 5)], 0.011),
        ([(96, 306, 6), (118, 384, 9), (160, 430, 9), (208, 440, 5)], 0.011),
        ([(90, 360, 6), (108, 426, 9), (150, 466, 9), (204, 476, 5)], 0.010),
        ([(200, 266, 5), (192, 330, 8), (206, 384, 5)], 0.008),
    ]
    field.puff(body, 0.034, 40.0, drawn, 0.008, bones=[([(176, 330, 34), (182, 350, 32)], 0.046)])
    # The mantle rolled about her hips, and gathered from there to the knot.
    hip = [
        (54, 520),
        (96, 496),
        (150, 516),
        (206, 548),
        (218, 590),
        (180, 614),
        (120, 626),
        (62, 616),
    ]
    gathered = [
        ([(58, 540, 8), (112, 532, 11), (168, 564, 10), (202, 588, 5)], 0.012),
        ([(58, 576, 8), (112, 566, 11), (160, 586, 9), (194, 596, 5)], 0.012),
        ([(66, 606, 6), (118, 598, 9), (180, 604, 5)], 0.009),
    ]
    field.puff(hip, 0.040, 34.0, gathered, 0.008)
    roll = [
        (50, 478),
        (72, 452),
        (120, 452),
        (180, 484),
        (238, 522),
        (240, 550),
        (200, 548),
        (140, 516),
        (92, 500),
        (60, 506),
    ]
    twist = [
        ([(58, 470, 7), (112, 466, 9), (172, 494, 9), (232, 530, 6)], 0.010),
        ([(62, 492, 6), (112, 486, 8), (168, 512, 8), (226, 544, 5)], 0.009),
    ]
    field.puff(roll, 0.046, 18.0, twist, 0.008)
    field.dome(200, 584, 20, 24, 0.050, 0.010)
    field.limb([(186, 566, 5), (204, 584, 7), (212, 606, 5)], 0.056, 0.010, melt=0.003)
    sleeve = [
        (82, 270),
        (118, 268),
        (134, 320),
        (136, 400),
        (146, 452),
        (116, 470),
        (78, 430),
        (62, 350),
    ]
    crossing = [
        ([(76, 300, 6), (100, 326, 8), (128, 326, 5)], 0.009),
        ([(68, 336, 6), (98, 366, 9), (130, 364, 5)], 0.010),
        ([(70, 376, 6), (100, 404, 9), (134, 398, 5)], 0.010),
        ([(80, 412, 6), (108, 438, 9), (140, 430, 5)], 0.009),
    ]
    field.puff(sleeve, 0.046, 28.0, crossing, 0.008)
    # The forearm with the pen.
    field.limb([(130, 448, 21), (188, 414, 21), (238, 372, 16), (266, 342, 13)], 0.046, 0.012)
    field.limb([(260, 346, 15), (278, 326, 14), (294, 312, 8)], 0.050, 0.012, melt=0.004)
    field.limb([(276, 366, 4), (300, 306, 5), (326, 226, 5.5), (350, 142, 7)], 0.040, 0.004)
    head(field, 158, 152, 1.0, 0.008)


def right_woman(field):
    """She leans on the clock, her mantle swept out behind her."""
    wing(
        field,
        [
            (690, 200),
            (706, 116),
            (736, 96),
            (764, 112),
            (772, 220),
            (774, 520),
            (768, 720),
            (752, 800),
            (736, 660),
            (728, 480),
            (712, 330),
        ],
        (736, 150),
        [
            ([(762, 240, 7), (764, 500, 8), (758, 700, 6)], 0.008),
            ([(744, 260, 7), (748, 480, 8), (748, 660, 6)], 0.008),
        ],
        -1.0,
    )
    field.limb(
        [(692, 204, 17), (708, 124, 18), (736, 106, 18), (760, 130, 15), (766, 210, 11)],
        0.026,
        0.004,
        melt=0.004,
    )
    field.limb(
        [(600, 286, 30), (562, 254, 24), (522, 218, 18), (490, 194, 14)], 0.027, 0.004, melt=0.004
    )
    field.limb([(494, 197, 16), (474, 186, 12), (460, 178, 6)], 0.028, 0.005, melt=0.004)
    # The mantle that sweeps from the clock to the corner.
    sweep = [
        (552, 520),
        (540, 680),
        (546, 820),
        (572, 940),
        (620, 1036),
        (690, 1096),
        (778, 1100),
        (780, 900),
        (762, 700),
        (744, 540),
        (660, 480),
    ]
    trains = [
        (
            [
                (560, 560, 7),
                (552, 720, 11),
                (564, 860, 12),
                (604, 984, 13),
                (670, 1070, 13),
                (764, 1090, 9),
            ],
            0.017,
        ),
        ([(584, 820, 7), (606, 914, 11), (654, 1008, 13), (716, 1058, 13), (778, 1062, 9)], 0.018),
        ([(602, 856, 6), (640, 936, 10), (688, 1002, 12), (738, 1030, 12), (780, 1026, 9)], 0.017),
        ([(636, 880, 6), (680, 950, 10), (726, 994, 11), (780, 986, 8)], 0.015),
        ([(672, 890, 6), (716, 940, 10), (776, 940, 8)], 0.013),
        ([(706, 620, 7), (708, 760, 11), (718, 860, 10), (752, 896, 6)], 0.014),
        ([(742, 610, 6), (742, 740, 9), (754, 850, 8)], 0.012),
        ([(674, 640, 6), (672, 740, 10), (680, 840, 10), (704, 892, 6)], 0.014),
    ]
    bones = [([(660, 540, 62), (618, 690, 50), (606, 800, 38), (640, 900, 28)], 0.040)]
    field.puff(sweep, 0.016, 26.0, trains, 0.006, bones=bones)
    field.limb([(664, 1086, 12), (672, 1120, 14), (656, 1142, 11)], 0.030, 0.004)
    field.limb([(738, 1078, 15), (740, 1116, 15), (722, 1148, 11)], 0.034, 0.004)
    body = [
        (596, 262),
        (660, 238),
        (730, 260),
        (754, 330),
        (744, 420),
        (716, 484),
        (640, 504),
        (592, 470),
        (576, 400),
        (586, 320),
    ]
    drawn = [
        ([(716, 266, 6), (676, 324, 9), (634, 350, 9), (598, 352, 5)], 0.011),
        ([(736, 306, 6), (700, 372, 9), (650, 398, 9), (606, 396, 5)], 0.010),
        ([(642, 256, 5), (640, 300, 8), (612, 334, 5)], 0.008),
    ]
    field.puff(body, 0.034, 40.0, drawn, 0.008, bones=[([(658, 330, 34), (664, 350, 32)], 0.046)])
    # The mantle drawn across from her hip, and what hangs under her hand.
    across = [
        (720, 452),
        (746, 500),
        (704, 560),
        (640, 616),
        (580, 640),
        (548, 592),
        (556, 530),
        (620, 486),
        (672, 456),
    ]
    bands = [
        ([(714, 468, 8), (650, 512, 12), (596, 556, 11), (556, 576, 6)], 0.014),
        ([(726, 494, 8), (664, 546, 12), (608, 594, 11), (564, 608, 6)], 0.014),
        ([(732, 520, 7), (680, 574, 10), (630, 616, 9), (588, 634, 5)], 0.012),
    ]
    field.puff(across, 0.040, 24.0, bands, 0.008)
    knot = [(572, 392), (612, 388), (642, 430), (630, 486), (592, 522), (562, 470)]
    ties = [
        ([(588, 398, 6), (580, 450, 9), (590, 510, 6)], 0.012),
        ([(612, 400, 6), (612, 450, 9), (606, 502, 6)], 0.012),
    ]
    field.puff(knot, 0.040, 14.0, ties, 0.010)
    # The arm bent across her, its hand on the clock.
    field.limb(
        [(726, 290, 32), (752, 356, 29), (742, 430, 25), (720, 450, 22)], 0.044, 0.010, melt=0.006
    )
    field.limb(
        [(724, 448, 22), (668, 416, 21), (612, 380, 17), (572, 354, 13)], 0.048, 0.012, melt=0.003
    )
    field.limb([(576, 356, 15), (556, 343, 14), (538, 336, 8)], 0.050, 0.012, melt=0.004)
    head(field, 630, 146, -1.0, 0.008)


def pedestal(field):
    def plate(x0, x1, y0, y1, high, soft=5.0):
        field.puff([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], high, soft, level=0.0, per=1)

    plate(366, 446, 1084, 1152, 0.040, 16.0)
    plate(336, 474, 1040, 1086, 0.044, 9.0)
    plate(350, 482, 728, 1044, 0.040, 6.0)
    plate(364, 468, 744, 1024, 0.034, 3.0)
    plate(334, 498, 696, 732, 0.047, 10.0)
    plate(320, 506, 610, 654, 0.056, 9.0)
    for k in range(9):
        field.berry(334 + 18.6 * k, 676, 12.0, 0.052)
    # A mask with its garland, and what drops from it.
    field.rose(416, 770, 26, 0.022, 5, 0.3, 0.036)
    for x, y, turn, long in (
        (396, 780, 150, 44),
        (436, 780, 30, 44),
        (376, 806, 110, 34),
        (458, 806, 70, 34),
    ):
        field.leaf(x, y, turn, long, 11, 0.020, 2, 0.036)
    for k, r in enumerate((11, 10, 9, 7, 5)):
        field.berry(416, 806 + 19 * k, r, 0.018, 0.037)
    # The consoles that hold the clock on it.
    for way in (-1.0, 1.0):
        line = [
            (CLOCK[0] + way * px, py, r)
            for px, py, r in ((60, 622, 10), (96, 612, 14), (124, 588, 13), (134, 560, 8))
        ]
        field.limb(line, 0.044, 0.004)
        field.rose(CLOCK[0] + way * 104, 604, 15, 0.02, 5, 0.0, 0.034)


def cloth_and_laurel(field):
    """What they hold over the clock: a cloth gathered to a knot, a laurel branch along its top."""
    cloth = [(366, 128), (430, 124), (470, 190), (506, 300), (300, 300), (336, 200)]
    hung = [
        ([(384, 130, 5), (356, 210, 9), (326, 296, 11)], 0.009),
        ([(394, 130, 5), (384, 210, 9), (372, 296, 11)], 0.010),
        ([(406, 130, 5), (416, 210, 9), (424, 296, 11)], 0.010),
        ([(418, 130, 5), (448, 206, 9), (476, 296, 11)], 0.009),
    ]
    field.puff(cloth, 0.012, 14.0, hung, 0.004)
    field.limb([(120, 78, 4), (240, 92, 5), (398, 112, 6)], 0.018, 0.004)
    field.limb([(398, 112, 6), (480, 108, 5), (560, 96, 4)], 0.018, 0.004)
    for k in range(12):
        t = k / 11
        x, y = 138 + 250 * t, 80 + 30 * t
        for way in (-1, 1):
            field.leaf(x, y, 180 + 38 * way, 46, 10, 0.020, 0, 0.006)
    for k in range(6):
        t = k / 5
        x, y = 416 + 120 * t, 111 - 13 * t
        for way in (-1, 1):
            field.leaf(x, y, 38 * way, 40, 9, 0.020, 0, 0.006)
    field.limb([(376, 118, 14), (398, 108, 17), (420, 118, 14)], 0.034, 0.004)


def wreath(field):
    cx, cy, rx, ry = 530.0, 1052.0, 76.0, 90.0
    for k in range(26):
        a = 2.0 * math.pi * k / 26
        x, y = cx + rx * math.cos(a), cy + ry * math.sin(a)
        way = math.degrees(math.atan2(ry * math.cos(a), -rx * math.sin(a)))
        for side in (-24, 24):
            field.leaf(x, y, way + side, 40, 12, 0.034, 0, 0.004)
    for k in range(13):
        a = 2.0 * math.pi * (k + 0.5) / 13
        field.berry(cx + rx * math.cos(a), cy + ry * math.sin(a), 6.5, 0.012, 0.032)


def honour_and_glory(step=3.0):
    """The picture's heights, its dial's place left flat for the clock that stands there."""
    field = Field(WIDE, TALL, step)
    cloth_and_laurel(field)
    pedestal(field)
    left_woman(field)
    right_woman(field)
    wreath(field)
    # The clock's moulded rim, over everything.
    d = np.hypot(field.X - CLOCK[0], (field.Y - CLOCK[1]) * SQUAT)
    rim = np.interp(
        d,
        (0, DIAL, DIAL + 2, DIAL + 8, DIAL + 15, DIAL + 18, DIAL + 27, DIAL + 32),
        (0.03, 0.03, 0.058, 0.064, 0.054, 0.060, 0.056, 0.0),
    )
    field.h = np.where(d < DIAL + 31, rim, field.h)
    return field


# ---- what is carved about it


def scatter(seed):
    """Numbers from 0 to 1 that are the same every time it is carved."""
    return np.random.default_rng(seed).random


def swag(field, line, big, high, level, seed=1, apart=0.62):
    """Fruit, flowers and leaves bunched along a line of (x, y, half width as a share of `big`)."""
    line = smooth(line, 10)
    reach = np.concatenate([[0.0], np.cumsum(np.hypot(*np.diff(line[:, :2], axis=0).T))])
    chance = scatter(seed)
    count = max(3, round(reach[-1] / (big * apart)))
    spots = []
    for k in range(count):
        s = reach[-1] * (k + 0.5) / count
        x, y, share = (np.interp(s, reach, line[:, c]) for c in range(3))
        ahead = np.interp(min(s + 1.0, reach[-1]), reach, line[:, 0]) - np.interp(
            s - 1.0, reach, line[:, 0]
        )
        down = np.interp(min(s + 1.0, reach[-1]), reach, line[:, 1]) - np.interp(
            s - 1.0, reach, line[:, 1]
        )
        spots.append((x, y, share * big, math.degrees(math.atan2(down, ahead))))
    for x, y, size, turn in spots:
        for way in (-1.0, 1.0):
            for spread in (62.0, 24.0):
                field.leaf(
                    x,
                    y,
                    turn + way * (spread + 22.0 * chance()),
                    size * 1.5,
                    size * 0.42,
                    high * 0.75,
                    3,
                    level,
                )
    for k, (x, y, size, _turn) in enumerate(spots):
        if k % 3 == 1:
            field.rose(x, y, size * 0.78, high, 5, chance() * 6.0, level + high * 0.12)
        elif k % 3 == 2:
            field.dome(x, y, size * 0.62, size * 0.62, high * 1.05, level + high * 0.05)
            field.dent([(x, y - size * 0.1, size * 0.1), (x + 0.1, y, size * 0.1)], high * 0.25)
        else:
            for _ in range(6):
                a, d = chance() * 2.0 * math.pi, size * 0.42 * chance() ** 0.5
                field.berry(
                    x + d * math.cos(a),
                    y + d * math.sin(a),
                    size * 0.25,
                    high * 0.55,
                    level + high * 0.45,
                )


def scroll(field, x, y, size, turns, start, way, high, level, leaves=9):
    """An acanthus stem coiled to a flower, throwing leaves off its outer side as it goes."""
    count = 40
    stem = []
    for k in range(count):
        t = k / (count - 1)
        a = start + way * 2.0 * math.pi * turns * t
        r = size * (1.0 - 0.80 * t)
        stem.append((x + r * math.cos(a), y + r * math.sin(a), size * (0.085 - 0.035 * t)))
    for k in range(leaves):
        i = round((count - 6) * k / leaves)
        px, py, _ = stem[i]
        a = math.degrees(math.atan2(stem[i + 1][1] - py, stem[i + 1][0] - px))
        long = size * (0.62 - 0.30 * i / count)
        field.leaf(px, py, a - way * 48.0, long, long * 0.30, high * 0.8, 3, level)
        field.leaf(px, py, a + way * 34.0, long * 0.6, long * 0.20, high * 0.65, 2, level)
    field.limb(stem, high * 0.8, level, per=2)
    field.rose(x, y, size * 0.30, high, 6, 0.2, level)


def tympanum(radius, step=3.0):
    """Under the arch: a broken pediment ending in two scrolls, a shell between, garlands from a bunch at the top."""
    field = Field(2.0 * radius, radius, step)
    middle, r = radius, radius

    def at(points, way=1.0):
        return [(middle + way * r * px, r * (1.0 - py), *more) for px, py, *more in points]

    for k, way in enumerate((-1.0, 1.0)):
        ribbon = at(
            [(0.04, 0.80, 7), (0.22, 0.84, 9), (0.34, 0.75, 8), (0.46, 0.79, 8), (0.52, 0.72, 4)],
            way,
        )
        field.limb(ribbon, 0.012, 0.002, flat=2.0)
        field.limb(
            at([(0.05, 0.76, 6), (0.24, 0.72, 8), (0.36, 0.62, 7), (0.50, 0.62, 4)], way),
            0.010,
            0.002,
            flat=2.0,
        )
        swag(
            field,
            at(
                [
                    (0.05, 0.80, 0.55),
                    (0.22, 0.62, 0.8),
                    (0.48, 0.42, 1.1),
                    (0.72, 0.30, 0.95),
                    (0.90, 0.22, 0.6),
                ],
                way,
            ),
            0.085 * r,
            0.036,
            0.002,
            3 + k,
        )
        # The pediment's own moulding, fluted across, and what fills it beneath.
        neck = at(
            [
                (0.86, 0.075),
                (0.74, 0.085),
                (0.60, 0.15),
                (0.48, 0.27),
                (0.36, 0.385),
                (0.23, 0.425),
                (0.115, 0.37),
                (0.10, 0.26),
                (0.18, 0.205),
                (0.255, 0.255),
            ],
            way,
        )
        broad = [18, 20, 24, 27, 27, 25, 21, 17, 14, 10]
        line = smooth([(x, y, w * r / 550.0) for (x, y), w in zip(neck, broad)], 10)
        where = field.window(line, line[:, 2].max())
        d, along, side = field.off(line, where)
        reach = np.concatenate([[0.0], np.cumsum(np.hypot(*np.diff(line[:, :2], axis=0).T))])
        width = np.interp(along, reach / reach[-1], line[:, 2])
        u = side * d / width
        rows = np.interp(
            u,
            (-1.0, -0.86, -0.66, -0.56, 0.56, 0.66, 0.86, 1.0),
            (0.012, 0.040, 0.043, 0.027, 0.027, 0.043, 0.040, 0.012),
        )
        flute = 0.012 * np.clip(1.6 * np.cos(2.0 * math.pi * along * reach[-1] / 21.0), -1.0, 1.0)
        field.over(
            where, np.where(d < width, rows + np.where(np.abs(u) < 0.6, flute, 0.0), NONE), 0.0
        )
        scroll(
            field,
            *at([(0.30, 0.13)], way)[0],
            0.13 * r,
            1.1,
            -0.6 if way > 0 else math.pi + 0.6,
            way,
            0.026,
            0.002,
            7,
        )
        field.leaf(
            *at([(0.42, 0.09)], way)[0], 0 if way > 0 else 180, 0.26 * r, 0.05 * r, 0.022, 4, 0.002
        )
        field.rose(*at([(0.185, 0.30)], way)[0], 0.075 * r, 0.036, 7, 0.0, 0.010)
        field.rose(*at([(0.845, 0.085)], way)[0], 0.055 * r, 0.034, 6, 0.0, 0.008)
        swag(
            field,
            at([(0.95, 0.03, 0.8), (0.955, 0.16, 0.7), (0.93, 0.28, 0.4)], way),
            0.05 * r,
            0.030,
            0.002,
            9 + k,
        )
    # The shell, a mask's leaves under it, the bunch it all hangs from.
    for k in range(9):
        a = -90.0 + (k - 4) * 21.0
        field.leaf(*at([(0.0, 0.43)])[0], a, 0.16 * r, 0.026 * r, 0.034, 0, 0.004 + 0.002 * (k % 2))
    field.dome(*at([(0.0, 0.425)])[0], 0.04 * r, 0.03 * r, 0.036, 0.004)
    for turn, long in (
        (-60, 0.12),
        (-120, 0.12),
        (30, 0.16),
        (150, 0.16),
        (90, 0.10),
        (0, 0.13),
        (180, 0.13),
    ):
        field.leaf(*at([(0.0, 0.14)])[0], turn, long * r, 0.035 * r, 0.032, 3, 0.004)
    field.dome(*at([(0.0, 0.145)])[0], 0.045 * r, 0.055 * r, 0.036, 0.006)
    swag(
        field,
        at([(-0.13, 0.88, 0.8), (0.0, 0.84, 1.0), (0.13, 0.88, 0.8)]),
        0.07 * r,
        0.036,
        0.004,
        21,
    )
    swag(field, at([(0.0, 0.84, 1.0), (0.0, 0.62, 0.45)]), 0.07 * r, 0.036, 0.004, 22)
    inside = np.hypot(field.X - middle, field.Y - radius) < radius + step
    return field, inside


def spandrel(radius, step=3.0):
    """The corner over an arch: its square's outer corner at the top right, the arch's middle at the bottom left."""
    field = Field(radius, radius, step)
    r = radius

    def at(points):
        return [(r * px, r * (1.0 - py), *more) for px, py, *more in points]

    # Leaves along the arch both ways from the great scroll in the corner.
    swag(
        field,
        at([(0.10, 1.035, 0.35), (0.30, 1.01, 0.6), (0.50, 0.93, 0.95)]),
        0.052 * r,
        0.030,
        0.0,
        31,
    )
    swag(
        field,
        at([(1.035, 0.06, 0.35), (1.01, 0.28, 0.6), (0.945, 0.48, 0.95)]),
        0.052 * r,
        0.030,
        0.0,
        32,
    )
    scroll(field, *at([(0.81, 0.83)])[0], 0.135 * r, 1.25, 2.2, 1.0, 0.032, 0.0, 10)
    scroll(field, *at([(0.62, 0.93)])[0], 0.065 * r, 1.0, 0.4, -1.0, 0.028, 0.0, 7)
    scroll(field, *at([(0.94, 0.64)])[0], 0.062 * r, 1.0, 1.2, 1.0, 0.028, 0.0, 7)
    swag(field, at([(0.90, 0.97, 0.7), (0.97, 0.90, 0.7)]), 0.05 * r, 0.026, 0.0, 33)
    away = np.hypot(field.X, field.Y - radius)
    return field, away > radius - step


def garland(wide, tall, seed, step=3.0):
    """A strip of fruit hung down the side of the picture's frame."""
    field = Field(wide, tall, step)
    half = wide * 0.5
    line = [
        (half + 5.0 * math.sin(k * 1.9), tall * (0.02 + 0.96 * k / 8), 0.8 + 0.25 * (k % 2))
        for k in range(9)
    ]
    swag(field, line, half * 0.88, 0.032, 0.0, seed, 0.72)
    return field, np.ones(field.h.shape, bool)


def capital(wide, tall, step=2.5):
    """A Corinthian head for a flat pilaster: two rows of leaves, a volute at each corner, a hollowed slab."""
    field = Field(wide, tall, step)
    up = field.Y / tall
    bell = 0.012 + 0.020 * (1.0 - up) ** 2
    neck = np.abs(field.X - wide / 2.0) < wide * (0.40 + 0.10 * (1.0 - up) ** 2)
    field.h = np.where(neck, bell, 0.0)
    for k in range(4):
        field.leaf(
            wide * (0.17 + 0.22 * k), tall * 0.98, -90, tall * 0.62, wide * 0.115, 0.026, 3, 0.012
        )
    for k in range(3):
        field.leaf(
            wide * (0.28 + 0.22 * k), tall * 0.99, -90, tall * 0.40, wide * 0.115, 0.034, 3, 0.012
        )
    for way in (-1.0, 1.0):
        coil = [
            (wide * (0.5 + way * x), tall * y, wide * w)
            for x, y, w in (
                (0.10, 0.44, 0.03),
                (0.26, 0.26, 0.035),
                (0.43, 0.22, 0.04),
                (0.45, 0.36, 0.034),
                (0.36, 0.38, 0.026),
                (0.37, 0.30, 0.02),
            )
        ]
        field.limb(coil, 0.050, 0.004, 6)
        field.limb(
            [
                (wide * (0.5 + way * x), tall * y, wide * w)
                for x, y, w in ((0.03, 0.44, 0.02), (0.10, 0.28, 0.024), (0.05, 0.22, 0.018))
            ],
            0.044,
            0.004,
        )
    lip = np.interp(up, (0.0, 0.05, 0.09, 0.14, 0.17), (0.070, 0.070, 0.060, 0.056, 0.0))
    field.h = np.maximum(field.h, np.where(up < 0.17, lip, 0.0))
    field.rose(wide * 0.5, tall * 0.09, tall * 0.11, 0.022, 5, 0.3, 0.056)
    return field, np.ones(field.h.shape, bool)


def keystone(wide, tall, step=2.5):
    """Narrower at its foot, a great leaf down it from a scroll."""
    field = Field(wide, tall, step)
    down = field.Y / tall
    half = wide * (0.5 - 0.15 * down)
    off = np.abs(field.X - wide / 2.0)
    body = np.interp(
        down, (0.0, 0.05, 0.10, 0.16, 0.85, 1.0), (0.085, 0.092, 0.080, 0.062, 0.040, 0.052)
    )
    edge = np.clip((half - off) / 6.0, 0.0, 1.0)
    field.h = np.where(off < half, body * (0.5 + 0.5 * edge), 0.0)
    for turn, long in ((62, 0.42), (118, 0.42), (76, 0.62), (104, 0.62), (90, 0.76)):
        field.leaf(wide * 0.5, tall * 0.17, turn, tall * long, wide * 0.15, 0.030, 4, 0.052)
    for k in range(5):
        field.berry(wide * (0.24 + 0.13 * k), tall * 0.94, wide * 0.055, 0.016, 0.044)
    return field, off < half + step


def cartouche(wide, tall, step=3.0):
    """Under the picture: an oval in a beaded rim with a shell over it, scrolls and garlands to both sides."""
    field = Field(wide, tall, step)
    middle = wide / 2.0
    for k, way in enumerate((-1.0, 1.0)):
        line = [
            (middle + way * x * wide, y * tall, s)
            for x, y, s in (
                (0.13, 0.30, 0.6),
                (0.22, 0.66, 1.0),
                (0.31, 0.62, 1.0),
                (0.39, 0.24, 0.6),
            )
        ]
        swag(field, line, tall * 0.15, 0.030, 0.0, 41 + k)
        scroll(
            field,
            middle + way * wide * 0.445,
            tall * 0.42,
            tall * 0.26,
            1.2,
            1.2 if way > 0 else math.pi - 1.2,
            -way,
            0.032,
            0.0,
            8,
        )
        field.leaf(
            middle + way * wide * 0.13,
            tall * 0.18,
            8 if way > 0 else 172,
            wide * 0.24,
            tall * 0.13,
            0.024,
            4,
            0.0,
        )
        field.leaf(
            middle + way * wide * 0.11,
            tall * 0.86,
            -14 if way > 0 else 194,
            wide * 0.16,
            tall * 0.11,
            0.022,
            4,
            0.0,
        )
    a, b = wide * 0.105, tall * 0.46
    d = np.hypot((field.X - middle) / a, (field.Y - tall * 0.52) / b)
    oval = np.interp(
        d, (0.0, 0.70, 0.74, 0.80, 0.90, 1.0), (0.030, 0.020, 0.040, 0.044, 0.038, 0.004)
    )
    field.h = np.where(d < 1.0, oval, field.h)
    for k in range(30):
        turn = 2.0 * math.pi * k / 30
        field.berry(
            middle + a * 0.86 * math.cos(turn),
            tall * 0.52 + b * 0.86 * math.sin(turn),
            5.0,
            0.012,
            0.038,
        )
    for k in range(7):
        field.leaf(
            middle, tall * 0.24, -90 + (k - 3) * 27, tall * 0.24, tall * 0.045, 0.030, 0, 0.026
        )
    swag(
        field,
        [
            (middle - 26, tall * 0.34, 0.7),
            (middle, tall * 0.42, 1.0),
            (middle + 26, tall * 0.34, 0.7),
        ],
        tall * 0.09,
        0.022,
        0.030,
        45,
    )
    return field, np.ones(field.h.shape, bool)


def course(long, tall, of, apart, step=2.5):
    """A run of eggs, or of leaves, along a moulding."""
    field = Field(long, tall, step)
    count = round(long / apart)
    for k in range(count):
        x = long * (k + 0.5) / count
        if of == "eggs":
            field.dome(x, tall * 0.44, apart * 0.33, tall * 0.50, 0.024)
            field.limb(
                [(x + apart * 0.5, tall * 0.05, 3.0), (x + apart * 0.5, tall * 0.92, 2.5)], 0.018
            )
        else:
            field.leaf(x, tall * 0.02, 90, tall * 0.96, apart * 0.46, 0.018, 2)
            field.leaf(x + apart * 0.5, tall * 0.02, 90, tall * 0.7, apart * 0.26, 0.011, 0)
    return field, np.ones(field.h.shape, bool)
