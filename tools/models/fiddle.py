"""A violin's lines, in plain Python: what film.py builds it by and tools/varnish_violin.py paints.

Metres, `down` from its button (0) to where its neck begins (0.355), half its width to a side.
"""

import math

LENGTH = 0.355

# Its three bouts, each to the corner it ends in: (down, half the width).
LOWER = [
    (0.0, 0.004),
    (0.0005, 0.018),
    (0.005, 0.046),
    (0.018, 0.0775),
    (0.043, 0.0975),
    (0.075, 0.1035),
    (0.103, 0.0985),
    (0.122, 0.0868),
    (0.134, 0.0790),
    (0.1425, 0.0795),
]
WAIST = [
    (0.1425, 0.0795),
    (0.1455, 0.0705),
    (0.153, 0.0622),
    (0.168, 0.0560),
    (0.184, 0.0545),
    (0.202, 0.0553),
    (0.214, 0.0584),
    (0.2205, 0.0624),
    (0.2245, 0.0680),
]
UPPER = [
    (0.2245, 0.0680),
    (0.2305, 0.0672),
    (0.242, 0.0718),
    (0.262, 0.0800),
    (0.285, 0.0838),
    (0.310, 0.0805),
    (0.333, 0.0660),
    (0.347, 0.0440),
    (0.353, 0.0230),
    (0.355, 0.0040),
]

# Its f-holes: the middle of the cut from its upper eye to its lower, how wide it is there; the eyes.
HOLE = [
    (0.0232, 0.1962, 0.0012),
    (0.0285, 0.1992, 0.0020),
    (0.0338, 0.1940, 0.0036),
    (0.0362, 0.1800, 0.0052),
    (0.0382, 0.1605, 0.0060),
    (0.0403, 0.1415, 0.0052),
    (0.0428, 0.1280, 0.0036),
    (0.0480, 0.1230, 0.0020),
    (0.0532, 0.1262, 0.0012),
]
EYES = [(0.0222, 0.1932, 0.0034), (0.0522, 0.1300, 0.0042)]
# Where its bridge stands, by the nicks of its f-holes; where its strings end and its nut is.
BRIDGE = 0.160
TAIL = 0.106
NUT = 0.485
# Its ribs' height, and its plates' over them at their edge and in the middle.
RIB = 0.030
EDGE = 0.0041
ARCH = 0.0158

# Its picture, metres across and down: its belly's middle and its back's, where its button is; what
# is neither lies along bands of plain maple, its ribs along the first and its neck along the next;
# beside them, down strips of their own, its bow's red wood and its ebony.
PICTURE = 0.54
BELLY = 0.1085
BACK = 0.3255
TOP = 0.010
RIBS = 0.395
NECK = 0.455
STICK = 0.462
EBONY = 0.514


def smoothed(points, steps):
    """Catmull-Rom through points, so many steps between each two."""
    line = []
    for k in range(len(points) - 1):
        a, b = points[max(k - 1, 0)], points[k]
        c, d = points[k + 1], points[min(k + 2, len(points) - 1)]
        for step in range(steps):
            t = step / steps
            line.append(
                tuple(
                    0.5
                    * (
                        2 * q
                        + (r - p) * t
                        + (2 * p - 5 * q + 4 * r - s) * t * t
                        + (3 * q - p - 3 * r + s) * t * t * t
                    )
                    for p, q, r, s in zip(a, b, c, d, strict=True)
                )
            )
    return [*line, points[-1]]


def outline(steps=3):
    """Half of it, (half the width, down) from its button to its neck: sharp at its corners."""
    line = []
    for bout in (LOWER, WAIST, UPPER):
        line += smoothed(bout, steps)[:-1]
    return [(wide, down) for down, wide in [*line, UPPER[-1]]]


def swollen(line, by):
    """A line of (half the width, down) moved outward, metres."""
    moved = []
    for k, (wide, down) in enumerate(line):
        (a, b), (c, d) = line[max(k - 1, 0)], line[min(k + 1, len(line) - 1)]
        along = max(math.hypot(c - a, d - b), 1e-9)
        moved.append((max(wide + by * (d - b) / along, 0.002), down - by * (c - a) / along))
    return moved


def eased(line, times):
    """A line of (half the width, down) with its corners smoothed out of it, its ends kept."""
    for _ in range(times):
        middle = [
            tuple((p + 2.0 * q + r) / 4.0 for p, q, r in zip(a, b, c, strict=True))
            for a, b, c in zip(line, line[1:], line[2:], strict=False)
        ]
        line = [line[0], *middle, line[-1]]
    return line


def board(down):
    """How far the top of its fingerboard is over its ribs."""
    return 0.0015 + (NUT - down) * 0.127
