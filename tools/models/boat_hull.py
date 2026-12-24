"""The planked hull of her boats, stowed (boats.py) or afloat (film.py): clinker built, double-ended,
along X, its keel over the deck it stands on. Metres."""

import math

from kit import faced, loft
from mathutils import Vector

# The boat's box: length over its stems, height over the deck of its stem heads, its beam.
LENGTH = 9.0
TOP = 1.5
BEAM = 2.7

# Its keel's height over the deck, on its chocks, and its gunwale's amidships.
KEEL = 0.30
GUNWALE = 1.24

STRAKES = 10
LAP = 0.012


def half_breadth(u):
    """How far out of her middle line the gunwale is, u from -1 at one stem to 1 at the other."""
    return BEAM * 0.5 * max(0.0, 1.0 - abs(u) ** 2.4) ** 0.55


def sheer(u):
    """The gunwale's height over the deck: rising to the stem heads."""
    return GUNWALE + (TOP - GUNWALE) * abs(u) ** 2.6


def keel(u):
    """The keel's height over the deck: level, and coming up round the forefoot to the stem."""
    rise = max(0.0, (abs(u) - 0.72) / 0.28)
    return KEEL + (TOP - 0.05 - KEEL) * rise**2.2


def hull_point(u, v, side, proud=0.0):
    """A point of the hull's skin: u along it, v from the keel (0) to the gunwale (1), on a side,
    standing proud of it."""
    low, high = keel(u), sheer(u)
    y = half_breadth(u) * (1.0 - (1.0 - v) ** 2.2) ** 0.5
    z = low + (high - low) * v**1.25
    rise = z - (KEEL + 0.55)
    far = math.hypot(y, rise) or 1.0
    y += proud * y / far
    return Vector((u * LENGTH * 0.5, side * y, z + proud * min(0.0, rise) / far))


def stations(count, reach=1.0):
    """Places along the boat, closer toward its stems, where it curves."""
    return [
        reach * math.sin(math.pi * (0.5 * (2.0 * step / count - 1.0))) for step in range(count + 1)
    ]


def planked(side):
    """One side's strakes from keel to gunwale, each lapped over the edge of the one under it."""
    rows = []
    for u in stations(56):
        fade = min(1.0, (1.0 - abs(u)) * 14.0)
        row = [hull_point(u, 0.0, side)]
        for strake in range(STRAKES):
            low, high = strake / STRAKES, (strake + 1) / STRAKES
            if strake:
                row.append(hull_point(u, low - 0.004, side, LAP * fade))
            row.append(hull_point(u, (low + high) / 2, side, LAP * 0.62 * fade))
            row.append(hull_point(u, high, side, LAP * 0.12 * fade))
        rows.append(row)
    skin = loft(rows, first=False, last=False, closed=False)
    return faced(skin, lambda face: (0.0, side, -0.2))
