"""The band's violins, their cello and their bows, as a maker builds one (ADR 0479).

Metres: X across it, its belly looking ahead (-Y) and its ribs' edge under that at Y 0, its button at
Z 0 and its neck below. fiddle.py has its lines and where each part lies on its one picture.
"""

import itertools
import math

import fiddle
from kit import faced, join, lathe, loft, mesh, move, part, slab, spline, tube
from mathutils import Matrix, Vector

# The rings of a plate from its ledge over the ribs in: how far out of the outline, and how high.
RIM = ((-0.0040, 0.0), (-0.0012, 0.0), (0.0, 0.0011), (0.0, 0.0030), (-0.0014, fiddle.EDGE))
# Then by its share of the outline: down into the channel round the edge, and up over the arch.
ARCHED = (
    (0.945, 0.0035),
    (0.89, 0.0044),
    (0.80, 0.0078),
    (0.66, 0.0114),
    (0.50, 0.0138),
    (0.32, 0.0152),
    (0.12, 0.0157),
    (0.03, fiddle.ARCH),
)
# Its pegbox: how far down, its front and its back, half its width.
PEGBOX = (
    (0.4865, -0.0010, 0.0174, 0.0119),
    (0.4960, -0.0005, 0.0196, 0.0122),
    (0.5150, 0.0020, 0.0226, 0.0114),
    (0.5350, 0.0052, 0.0240, 0.0101),
    (0.5520, 0.0088, 0.0243, 0.0088),
)
# Its scroll by turns from its back: how far out it goes, how thick it is there, half its width.
SCROLL = (
    (0.0, 0.0205, 0.0150, 0.0084),
    (0.125, 0.0204, 0.0105, 0.0073),
    (0.25, 0.0200, 0.0080, 0.0068),
    (0.5, 0.0178, 0.0062, 0.0072),
    (0.75, 0.0150, 0.0054, 0.0090),
    (1.0, 0.0128, 0.0048, 0.0112),
    (1.5, 0.0092, 0.0042, 0.0156),
    (2.0, 0.0060, 0.0050, 0.0195),
)
EYE = Vector((0.0, 0.0035, -0.5635))
STRINGS = (-0.0165, -0.0055, 0.0055, 0.0165)


def laid(bm, where):
    """A form laid on the picture: where(vertex, normal) is how far across and down it, metres."""
    bm.normal_update()
    bm.verts.index_update()
    layer = bm.loops.layers.uv.verify()
    for face in bm.faces:
        for corner in face.loops:
            across, down = where(corner.vert, face.normal)
            corner[layer].uv = (across / fiddle.PICTURE, 1.0 - down / fiddle.PICTURE)
    return bm


def ebony(bm):
    """Laid on the picture's black strip, its grain along it."""
    return laid(
        bm,
        lambda vert, _: (
            fiddle.EBONY + max(-0.02, min(0.02, 0.3 * vert.co.x + 0.2 * vert.co.y)),
            0.02 + 0.55 * max(0.02 - vert.co.z, 0.0),
        ),
    )


def maple(bm):
    """Laid along the band its neck and its scroll are cut from."""
    return laid(
        bm,
        lambda vert, normal: (
            0.02 - vert.co.z - fiddle.LENGTH + 0.02,
            fiddle.NECK + 0.045 + (vert.co.y - 0.008 if abs(normal.x) > 0.7 else vert.co.x),
        ),
    )


def ring(half, y):
    return [Vector((x, y, -down)) for x, down in half] + [
        Vector((-x, y, -down)) for x, down in reversed(half)
    ]


def plate(half, y0, out, middle):
    """Its belly (out -1) or its back (1), laid on the picture about its middle."""
    rows = [ring(fiddle.swollen(half, by), y0 + out * rise) for by, rise in RIM]
    eased = fiddle.eased(half, 60)
    for share, rise in ARCHED:
        along = 0.22 + 0.78 * share
        # Its corners die away into the arch.
        lost = min((1.0 - share) / 0.2, 1.0)
        shape = [(a + (c - a) * lost, b + (d - b) * lost) for (a, b), (c, d) in zip(half, eased)]
        rows.append(
            [
                Vector((p.x * share, y0 + out * rise, -0.17 + (p.z + 0.17) * along))
                for p in ring(shape, 0.0)
            ]
        )
    skin = faced(loft(rows, first=False), lambda _: Vector((0.0, out, 0.0)))
    return laid(skin, lambda vert, _: (middle + vert.co.x, fiddle.TOP - vert.co.z))


def ribs(half):
    line = fiddle.swollen(half, -0.0026)
    gone = [0.0]
    for one, after in itertools.pairwise(line):
        gone.append(gone[-1] + math.dist(one, after))
    fits = min(1.0, (fiddle.PICTURE - 0.02) / gone[-1])

    def where(vert, _):
        at = vert.index % (2 * len(line))
        at = min(at, 2 * len(line) - 1 - at)
        return 0.01 + gone[at] * fits, fiddle.RIBS + 0.015 + vert.co.y

    return laid(loft([ring(line, 0.0), ring(line, fiddle.RIB)], first=False, last=False), where)


def neck():
    """From its heel on the back's button to its nut, rounded for the hand under its board."""
    rows = []
    for down, wide, low in (
        (0.3490, 0.0170, 0.0325),
        (0.3560, 0.0168, 0.0325),
        (0.3610, 0.0158, 0.0300),
        (0.3670, 0.0150, 0.0185),
        (0.3760, 0.0147, 0.0085),
        (0.3900, 0.0143, 0.0062),
        (0.4200, 0.0136, 0.0088),
        (0.4550, 0.0127, 0.0128),
        (0.4870, 0.0119, 0.0172),
    ):
        top = 0.0055 - fiddle.board(down)
        round_ = ((1.0, 0.0), (0.98, 0.3), (0.85, 0.62), (0.5, 0.92), (0.0, 1.0))
        points = [(-x, y) for x, y in round_] + [(x, y) for x, y in reversed(round_[:-1])]
        rows.append([Vector((wide * x, top + (low - top) * y, -down)) for x, y in points])
    return maple(loft(rows))


def told(table, at):
    """A row of a table between two of its rows, by its first column."""
    for low, high in itertools.pairwise(table):
        if at <= high[0]:
            share = (at - low[0]) / (high[0] - low[0])
            return [a + (b - a) * share for a, b in zip(low, high)]
    return list(table[-1])


def head():
    """Its pegbox and the scroll it ends in: one band wound on itself, wider toward its eye."""

    def section(middle, out, wide, thick):
        """Its back fluted in two channels, its front flat."""
        shape = [(-1.0, 1.0), (-0.55, 0.72), (0.0, 1.0), (0.55, 0.72), (1.0, 1.0)]
        shape += [(1.0, -1.0), (0.5, -1.0), (0.0, -1.0), (-0.5, -1.0), (-1.0, -1.0)]
        return [middle + Vector((wide * x, 0.0, 0.0)) + out * (thick * y) for x, y in shape]

    rows = [
        section(
            Vector((0.0, (front + back) / 2, -down)), Vector((0, 1, 0)), wide, (back - front) / 2
        )
        for down, front, back, wide in PEGBOX
    ]
    for step in range(33):
        turn, far, thick, wide = told(SCROLL, step / 32 * SCROLL[-1][0])
        angle = 2 * math.pi * turn
        out = Vector((0.0, math.cos(angle), -math.sin(angle)))
        rows.append(section(EYE + out * (far - thick / 2), out, wide, thick / 2))

    def turned(radius, half):
        return move(lathe([(0, -half), (radius, -half), (radius, half), (0, half)], 20, "X"), EYE)

    return maple(join(loft(rows), turned(0.0056, 0.0206), turned(0.0150, 0.0052)))


def fingerboard():
    rows = []
    for down, half in ((0.2150, 0.0210), (0.3500, 0.0165), (fiddle.NUT, 0.0119)):
        top = -fiddle.board(down)
        falls = [half * half * share * share / 0.084 for share in (1.0, 0.55, 0.0, 0.55, 1.0)]
        rows.append(
            [
                Vector((half * share, top + fall, -down))
                for share, fall in zip((-1.0, -0.55, 0.0, 0.55, 1.0), falls)
            ]
            + [Vector((half, 0.0056 + top, -down)), Vector((-half, 0.0056 + top, -down))]
        )
    return loft(rows)


def tailpiece():
    rows = []
    for down, half, high in (
        (0.0060, 0.0095, 0.0125),
        (0.0500, 0.0140, 0.0220),
        (0.0980, 0.0205, 0.0325),
        (0.1080, 0.0195, 0.0340),
    ):
        rows.append(
            [
                Vector((half * share, -high + 0.0045 * share * share, -down))
                for share in (-1.0, -0.6, 0.0, 0.6, 1.0)
            ]
            + [Vector((half, 0.0060 - high, -down)), Vector((-half, 0.0060 - high, -down))]
        )
    return loft(rows)


def chin_rest():
    """A cup at the left of its tailpiece, hollow to the jaw."""
    cup = lathe(
        [
            (0.0, -0.0010),
            (0.012, -0.0016),
            (0.024, -0.0042),
            (0.0285, -0.0062),
            (0.0305, -0.0046),
            (0.0290, -0.0008),
            (0.020, 0.0045),
            (0.008, 0.0072),
            (0.0, 0.0078),
        ],
        28,
        "Y",
    )
    return move(
        cup,
        matrix=Matrix.Translation((0.050, -0.0265, -0.036)) @ Matrix.Diagonal((1.16, 1, 0.84, 1)),
    )


def pegs():
    made = []
    for index in range(4):
        side = 1 if index % 2 == 0 else -1
        down = 0.5000 + 0.0130 * index
        _, front, back, wide = told(PEGBOX, down)
        at = Vector((0.0, (front + back) / 2 - 0.002, -down))
        shaft = [(0.0, -wide - 0.003), (0.0031, -wide - 0.003), (0.0036, 0.0205)]
        shaft += [
            (0.0052, 0.0215),
            (0.0052, 0.0235),
            (0.0036, 0.0250),
            (0.0034, 0.0290),
            (0.0, 0.0290),
        ]
        grip = [(0.0, 0.0275), (0.0050, 0.0285), (0.0098, 0.0345), (0.0106, 0.0400)]
        grip += [(0.0074, 0.0455), (0.0, 0.0470)]
        turn = Matrix.Rotation(0.5 + 1.1 * index, 4, "X")
        way = Matrix.Translation(at) @ Matrix.Rotation(0.0 if side > 0 else math.pi, 4, "Z")
        made.append(move(lathe(shaft, 12, "X"), matrix=way))
        flat = Matrix.Diagonal((1.0, 0.42, 1.0, 1.0))
        made.append(move(lathe(grip, 14, "X"), matrix=way @ turn @ flat))
    return made


def bridge():
    """Its feet on the belly by the nicks of the f-holes, its top curved as its strings lie."""
    side = [
        (0.0000, 0.0100),
        (0.0060, 0.0085),
        (0.0095, 0.0045),
        (0.0085, -0.0020),
        (0.0208, -0.0035),
        (0.0205, 0.0030),
        (0.0150, 0.0062),
        (0.0122, 0.0120),
        (0.0186, 0.0160),
        (0.0196, 0.0200),
        (0.0178, 0.0286),
        (0.0090, 0.0322),
        (0.0000, 0.0335),
    ]
    whole = side + [(-x, up) for x, up in reversed(side[1:-1])]

    def face(way):
        return [
            Vector((x, -fiddle.ARCH - up, -fiddle.BRIDGE + way * (0.0023 - 0.0015 * up / 0.0335)))
            for x, up in whole
        ]

    return loft([face(-1.0), face(1.0)])


def strings():
    made = []
    for x in STRINGS:
        fall = x * x / 0.084
        over = fiddle.ARCH + 0.0342 - fall
        made.append(
            tube(
                [
                    (x * 0.86, -0.0330 + fall, -fiddle.TAIL),
                    (x, -over, -fiddle.BRIDGE),
                    (x * 0.5, -0.0032 + 0.3 * fall, -fiddle.NUT),
                    (x * 0.35, 0.0055, -0.5060 - 0.6 * abs(x)),
                ],
                0.00065,
                5,
            )
        )
    return made


def strung(owner, chinned=True, grown=lambda bm: bm, metal=()):
    """A violin, or what is grown from one, and what more of it is metal in one."""
    half = fiddle.outline(3)
    wood = [
        ribs(half),
        plate(half, 0.0, -1.0, fiddle.BELLY),
        plate(half, fiddle.RIB, 1.0, fiddle.BACK),
        neck(),
        head(),
    ]
    slot = loft(
        [
            [Vector((x, told(PEGBOX, down)[1] + y, -down)) for x, y in corners]
            for down, corners in (
                (down, ((-half_, -0.0006), (half_, -0.0006), (half_, 0.004), (-half_, 0.004)))
                for down, half_ in ((0.4915, 0.0075), (0.5150, 0.0066), (0.5480, 0.0048))
            )
        ]
    )
    button = [(0.0, -0.002), (0.0042, -0.002), (0.0046, 0.004), (0.0032, 0.008)]
    button += [(0.0060, 0.011), (0.0062, 0.014), (0.0, 0.0155)]
    black = [
        fingerboard(),
        tailpiece(),
        slot,
        slab(-0.0121, 0.0121, -0.0030, 0.0045, -0.4888, -0.4845, 0.0008),
        slab(-0.0170, 0.0170, -0.0064, 0.0020, -0.0060, 0.0004, 0.0008),
        tube([(0.0, -0.0110, -0.012), (0.0, -0.0072, -0.001), (0.0, 0.010, 0.004)], 0.0016, 6),
        move(lathe(button, 14, "Z"), (0.0, 0.015, 0.0)),
        *pegs(),
        *([chin_rest()] if chinned else []),
    ]
    mesh(owner, "Varnish", grown(join(*wood, *(ebony(one) for one in black))), 42.0, uv=False)
    clamps = [
        tube([(x, -0.018, 0.0032 - down), (x, 0.0355, 0.0032 - down)], 0.0021, 8)
        for x, down in ((0.040, 0.0035), (0.060, 0.0095))
    ]
    bright = strings() + (clamps if chinned else [])
    mesh(owner, "Bright", join(grown(join(*bright)), *metal), 60.0)
    mesh(owner, "Tread", grown(bridge()), 40.0)
    return owner


def violin(at):
    return strung(part("violin", at))


def cello(at):
    """The violin's shape grown, its ribs the deeper, stood on its spike."""
    owner = part("cello", at)
    way = (
        Matrix.Translation((0.0, 0.0, 0.20))
        @ Matrix.Rotation(math.pi, 4, "Y")
        @ Matrix.Diagonal((2.0, 3.0, 2.0, 1.0))
    )
    spike = tube([(0.0, 0.045, 0.0), (0.0, 0.045, 0.22)], 0.005, 8)
    return strung(owner, False, lambda bm: move(bm, matrix=way), [spike])


def violin_bow(at):
    """Its stick sprung toward its hair, that ends in a frog of ebony and a head like a hatchet."""
    owner = part("violin_bow", at)
    line = spline(
        [
            (0, 0.0115, 0.030),
            (0, 0.0105, -0.100),
            (0, 0.0040, -0.380),
            (0, 0.0095, -0.640),
            (0, 0.0145, -0.704),
        ],
        6,
    )
    stick = tube(line, 0.0041, 8)
    # Thinner toward its head.
    for vert in stick.verts:
        share = min(max((0.03 - vert.co.z) / 0.73, 0.0), 1.0)
        middle = min(line, key=lambda point: abs(point.z - vert.co.z))
        vert.co.x *= 1.0 - 0.34 * share
        vert.co.y = middle.y + (vert.co.y - middle.y) * (1.0 - 0.34 * share)
    hatchet = [(0.0172, -0.702), (0.0185, -0.713), (0.0060, -0.7175), (-0.0125, -0.7205)]
    hatchet += [(-0.0135, -0.7060), (-0.0040, -0.7030), (0.0080, -0.6930), (0.0118, -0.6860)]
    tip = loft([[Vector((x, y, z)) for y, z in hatchet] for x in (-0.0042, 0.0042)])

    def pernambuco(vert, _):
        across = fiddle.STICK + vert.co.x + 0.6 * (vert.co.y - 0.008)
        return across, 0.012 + 0.46 * (0.03 - vert.co.z)

    frog = [
        slab(-0.0055, 0.0055, -0.0125, 0.0085, -0.044, 0.004, 0.002),
        tube([(0.0, 0.0107, -0.052), (0.0, 0.0101, -0.085)], 0.0050, 10),
    ]
    mesh(
        owner,
        "Varnish",
        join(laid(join(stick, tip), pernambuco), *(ebony(one) for one in frog)),
        45.0,
        uv=False,
    )
    ends = [
        slab(-0.0058, 0.0058, -0.0142, -0.0040, -0.0475, -0.0385, 0.0015),
        move(
            lathe([(0, 0.0), (0.0042, 0.0), (0.0042, 0.012), (0, 0.013)], 8, "Z"),
            (0, 0.0115, 0.030),
        ),
    ]
    mesh(owner, "Bright", join(*ends), 40.0)
    hair = slab(-0.0048, 0.0048, -0.0136, -0.0126, -0.7080, -0.0420, 0.0002)
    eyes = [
        move(lathe([(0, 0.0), (0.0030, 0.0), (0, 0.0004)], 12, "X"), (0.0055, -0.002, -0.020)),
        move(lathe([(0, 0.0), (0.0030, 0.0), (0, 0.0004)], 12, "-X"), (-0.0055, -0.002, -0.020)),
    ]
    mesh(owner, "Linen", join(hair, *eyes), 60.0)
    return owner
