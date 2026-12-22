"""The fittings of a liner's public rooms, built in Blender: exec this file in the live Blender (it reads kit.py beside
it), or run it headless, and it writes art/models/public/public.blend, which tools/export_assets.py
exports as assets/models/public.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/public.py

Each part stands flat on a wall of a dining saloon, a public room or a landing of her grand staircase, or
hangs from its deckhead (`public_fittings` says where). A part on a wall has the wall's face as Y = 0 and
stands out of it toward -Y; one hung from a deckhead has the deckhead as Z = 0 and hangs toward -Z. Under
a head's height (1.85 m) nothing stands more than FLAT out of its wall, so a body is never held off a wall
by what hangs on it. Sizes: W across X, H up Z, D out of the wall.

  pilaster_base   a pilaster's moulded base on the floor, its pivot on the floor under its middle (0.3
                  wide, 0.15 high, 0.1 out)
  pilaster_shaft  a metre of its fluted shaft, from its pivot up (0.24 wide, 0.08 out); drawn out to its
                  height
  capital         its capital under the deckhead, hanging from its pivot at its top: an abacus over
                  volutes and two rows of acanthus (0.32 wide, 0.16 high, 0.11 out)
  sconce          a brass two-light sconce, its plate's middle at the pivot, ruffled shades of opal glass
                  on curled arms (0.32 wide, -0.1 to 0.14 high, 0.12 out)
  wall_mirror     a mirror in a gilt frame under a cresting, its middle at the pivot (0.97 wide, 1.41
                  high, 0.026 out)
  bookcase        a bay of a glazed library bookcase from the floor: panelled cupboards under three
                  shelves of books behind glazing bars, a dentilled cornice over (1.02 wide, 2.35 high,
                  0.13 out); drawn out to its bay
  wall_clock      a clock: a white dial in a brass bezel, its hands at ten past ten, its pivot behind its
                  dial's middle (0.32 across, 0.045 out)
  clock_panel     the grand staircase's carved oak panel: a clock in its middle at 1.6 m, a robed and
                  winged figure either side, under a broken pediment; its pivot on the floor under its
                  middle (1.8 wide, 0.85 to 2.55 high, 0.11 out)
  sideboard       a mahogany sideboard flat on its wall: cupboards under drawers between carved stiles, a
                  brass gallery along its back (1.8 wide, 1.15 high, 0.12 out)
  serving_hatch   a serving hatch: two panelled shutters drawn down in an architrave over a shelf on
                  brackets, its pivot at its opening's middle (1.3 wide, 0.95 high, 0.1 out)
  notice_board    cork in an oak frame, notices pinned to it, its middle at the pivot (0.65 wide, 0.49
                  high, 0.026 out)
  hanging_basket  a woven basket of ferns on three chains from a hook, from its pivot at the deckhead down
                  to 0.66 (0.58 across)
  chandelier      a ceiling rose and gilt rods down to a corona round the lamp's globe at CORONA under the
                  deckhead, six ruffled shades on its arms, chains of crystal and drops under it (1.1
                  across, 0.44 deep)
  dome            the boat-deck landing's glass dome as seen from under it: a disc of leaded glass on iron
                  ribs in a white rim, a dentilled coaming stepped round it (3.84 across, 0.1 deep)
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    clear,
    cylinder,
    drop_handle,
    faced,
    fielded,
    join,
    knob,
    lathe,
    leaf,
    loft,
    mesh,
    moulded,
    move,
    part,
    prism,
    ringed,
    rivet,
    save,
    side_prism,
    slab,
    spline,
    stage,
    swept,
    triangles,
    tube,
)

FLAT = 0.11
CORONA = 0.19


def drawn(outline, x0, x1, ease=0.0):
    """A moulding: a profile of (y, z) points drawn out along X."""
    return side_prism(outline, x1 - x0, (x0 + x1) / 2, ease)


def tulip(at, tall=0.1, wide=0.05, down=False):
    """A shade of opal glass blown thin, its mouth up (or down) and ruffled, its foot at a point."""
    skin = [
        (0.013, 0.0, 0.0),
        (0.024, 0.09, 0.0),
        (0.036, 0.3, 0.0),
        (0.0385, 0.5, 0.01),
        (0.036, 0.7, 0.03),
        (0.041, 0.88, 0.07),
        (0.05, 1.0, 0.11),
    ]
    skin += [
        (0.0465, 0.985, 0.11),
        (0.0385, 0.87, 0.07),
        (0.0335, 0.7, 0.03),
        (0.0355, 0.5, 0.0),
        (0.03, 0.27, 0.0),
        (0.008, 0.1, 0.0),
    ]
    rows, sides = [], 24
    for radius, share, ruffle in skin:
        row = []
        for k in range(sides):
            angle = 2 * math.pi * k / sides
            out = radius * wide / 0.05 * (1.0 - ruffle + ruffle * math.cos(6 * angle))
            row.append(
                (
                    out * math.cos(angle),
                    out * math.sin(angle),
                    share * tall * (-1.0 if down else 1.0),
                )
            )
        rows.append(row)
    return move(loft(rows), at)


def pilaster_base(at):
    owner = part("pilaster_base", at)
    # A plinth, a torus, a scotia and an upper torus to the fillet the shaft stands on, returned at its ends.
    profile = [
        (0.0, 0.0),
        (0.0, 0.056),
        (0.004, 0.06),
        (0.008, 0.061),
        (0.004, 0.066),
        (0.001, 0.074),
        (0.002, 0.083),
        (0.007, 0.09),
        (0.013, 0.092),
        (0.018, 0.096),
        (0.022, 0.104),
        (0.02, 0.112),
        (0.014, 0.117),
        (0.013, 0.12),
        (0.01, 0.125),
        (0.0105, 0.133),
        (0.016, 0.138),
        (0.024, 0.14),
        (0.026, 0.143),
        (0.026, 0.15),
    ]
    rows = []
    for inward, up in profile:
        x, y = 0.15 - inward, -0.1 + inward
        rows.append([(-x, 0.0, up), (-x, y, up), (x, y, up), (x, 0.0, up)])
    mesh(owner, "White", loft(rows), 35.0)
    return owner


def pilaster_shaft(at):
    owner = part("pilaster_shaft", at)
    # Seven flutes sunk between fillets, its edges plain.
    outline, flutes, wide, fillet = (
        [(-0.12, 0.0), (-0.12, -0.08), (-0.1075, -0.08)],
        7,
        0.0232,
        0.0089,
    )
    for k in range(flutes):
        x = -0.1075 + k * (wide + fillet)
        outline += [
            (
                x + wide * (0.5 - 0.5 * math.cos(math.pi * s / 6)),
                -0.08 + 0.0115 * math.sin(math.pi * s / 6),
            )
            for s in range(7)
        ]
    outline += [(0.12, -0.08), (0.12, 0.0)]
    mesh(owner, "White", move(prism(outline, 1.0, "Z"), (0.0, 0.0, 0.5)), 38.0)
    return owner


def acanthus(x, y, z, tall, wide, throw):
    """An acanthus leaf: up a bell, its tip thrown out and curled over; lobed down its sides."""
    spine = [
        (x, y, z),
        (x, y - 0.1 * throw, z + tall * 0.3),
        (x, y - 0.25 * throw, z + tall * 0.6),
        (x, y - 0.6 * throw, z + tall * 0.88),
        (x, y - throw, z + tall),
        (x, y - 1.15 * throw, z + tall * 0.93),
        (x, y - 1.08 * throw, z + tall * 0.82),
    ]
    line = spline(spine, 2)
    wides = []
    for k in range(len(line)):
        share = k / (len(line) - 1)
        body = (
            0.75
            + 0.45 * math.sin(math.pi * min(1.0, share * 1.25))
            - 0.75 * max(0.0, share - 0.6) / 0.4
        )
        wides.append(wide * body * (1.0 if k % 3 else 0.8))
    return leaf(line, wides, (0.0, -1.0, 0.12), 0.0035, -0.12)


def capital(at):
    owner = part("capital", at)
    white = []
    # The abacus, its face hollowed between its horns, a fillet over an ovolo.
    for low, high, half, out, sink in (
        (-0.013, 0.0, 0.16, 0.11, 0.016),
        (-0.033, -0.013, 0.152, 0.102, 0.016),
    ):
        front = [
            (half * (2 * k / 12 - 1), -out + sink * math.cos(math.pi * (2 * k / 12 - 1) / 2))
            for k in range(13)
        ]
        white.append(
            move(
                prism([(-half, 0.0), *front, (half, 0.0)], high - low, "Z", 0.0025, 1),
                (0.0, 0.0, (low + high) / 2),
            )
        )
    bell = [
        (0.118, 0.074, -0.16),
        (0.122, 0.079, -0.157),
        (0.122, 0.079, -0.15),
        (0.117, 0.073, -0.147),
        (0.117, 0.07, -0.13),
        (0.119, 0.071, -0.08),
        (0.126, 0.077, -0.05),
        (0.138, 0.088, -0.033),
    ]
    white.append(loft([[(-x, 0.0, z), (-x, -y, z), (x, -y, z), (x, 0.0, z)] for x, y, z in bell]))
    for k in range(5):
        white.append(acanthus(-0.094 + k * 0.047, -0.071, -0.147, 0.052, 0.021, 0.016))
    for k in range(4):
        white.append(acanthus(-0.0705 + k * 0.047, -0.07, -0.142, 0.082, 0.019, 0.021))
    for side in (-1.0, 1.0):
        # A volute under each horn of the abacus, its stalk up from between the leaves.
        eye, line = (
            (side * 0.127, -0.066),
            [
                (side * 0.045, -0.079, -0.1),
                (side * 0.07, -0.086, -0.068),
                (side * 0.097, -0.092, -0.045),
            ],
        )
        for step in range(20):
            angle = math.radians(100.0 - step * 34.0)
            radius = 0.0265 * (1.0 - step / 22)
            line.append(
                (
                    eye[0] + side * radius * math.cos(angle),
                    -0.0955 - 0.004 * step / 20,
                    eye[1] + radius * math.sin(angle),
                )
            )
        white.append(
            swept(
                line,
                [
                    0.0045 + 0.002 * min(1.0, k / 4) - 0.0024 * k / len(line)
                    for k in range(len(line))
                ],
                7,
            )
        )
        white.append(
            move(
                lathe([(0.0068, 0.0), (0.0058, 0.004), (0.0, 0.006)], 10, "-Y"),
                (eye[0], -0.098, eye[1]),
            )
        )
        stem = [
            (side * 0.045, -0.079, -0.1),
            (side * 0.036, -0.087, -0.066),
            (side * 0.02, -0.092, -0.05),
            (side * 0.0125, -0.094, -0.06),
            (side * 0.02, -0.0945, -0.0655),
        ]
        white.append(swept(spline(stem, 3), [0.0042 - 0.0016 * k / 12 for k in range(13)], 6))
    # The flower on the abacus.
    for k in range(8):
        a = 2 * math.pi * k / 8
        c, s = math.cos(a), math.sin(a)
        white.append(
            leaf(
                [
                    (0.003 * c, -0.095, -0.016 + 0.003 * s),
                    (0.01 * c, -0.1005, -0.016 + 0.01 * s),
                    (0.0165 * c, -0.098, -0.016 + 0.0165 * s),
                ],
                [0.0025, 0.0055, 0.002],
                (0.0, -1.0, 0.0),
                0.0018,
            )
        )
    white.append(
        move(
            lathe([(0.0055, 0.0), (0.0045, 0.004), (0.0, 0.0055)], 10, "-Y"), (0.0, -0.0975, -0.016)
        )
    )
    mesh(owner, "White", join(*white), 50.0)
    return owner


def sconce(at):
    owner = part("sconce", at)
    # An oval plate, its rim beaded, its boss turned out to the arms' knot.
    plate = lathe(
        [
            (0.0465, 0.0),
            (0.05, 0.002),
            (0.05, 0.005),
            (0.047, 0.008),
            (0.043, 0.0075),
            (0.041, 0.0055),
            (0.034, 0.0075),
            (0.0225, 0.0135),
            (0.0165, 0.0165),
            (0.0135, 0.021),
            (0.0145, 0.026),
            (0.0165, 0.031),
            (0.0145, 0.036),
            (0.008, 0.0395),
            (0.0, 0.0405),
        ],
        32,
        "-Y",
    )
    bmesh.ops.scale(plate, vec=(1.0, 1.0, 1.85), verts=plate.verts)
    brass = [plate]
    for k in range(28):
        a = 2 * math.pi * k / 28
        brass.append(rivet((0.0452 * math.cos(a), -0.0072, 0.0836 * math.sin(a)), 0.0028))
    for side in (-1.0, 1.0):
        arm = [
            (side * 0.008, -0.03, -0.012),
            (side * 0.028, -0.046, -0.044),
            (side * 0.06, -0.06, -0.056),
            (side * 0.092, -0.068, -0.034),
            (side * 0.108, -0.07, -0.004),
            (side * 0.11, -0.07, 0.018),
        ]
        line = spline(arm, 4)
        brass.append(swept(line, [0.0075 - 0.0032 * k / len(line) for k in range(len(line))], 10))
        curl = [(side * 0.046, -0.054, -0.054)]
        for step in range(11):
            a = math.radians(-120.0 + 40.0 * step)
            radius = 0.0185 * (1.0 - step / 13)
            curl.append(
                (side * (0.058 + radius * math.cos(a)), -0.059, -0.032 + radius * math.sin(a))
            )
        brass.append(swept(curl, [0.0042 - 0.0002 * k for k in range(12)], 8))
        brass.append(
            leaf(
                spline(
                    [
                        (side * 0.076, -0.0655, -0.05),
                        (side * 0.094, -0.069, -0.05),
                        (side * 0.112, -0.072, -0.036),
                    ],
                    3,
                ),
                [0.003, 0.0075, 0.009, 0.0085, 0.007, 0.004, 0.0012],
                (side * 0.5, -0.4, -1.0),
                0.0018,
            )
        )
        cup = [
            (0.0, 0.0),
            (0.006, 0.0),
            (0.0075, 0.004),
            (0.0065, 0.007),
            (0.019, 0.011),
            (0.0225, 0.0155),
            (0.0215, 0.0185),
            (0.014, 0.0205),
            (0.0125, 0.026),
            (0.0, 0.027),
        ]
        brass.append(move(lathe(cup, 20), (side * 0.11, -0.07, 0.014)))
    drop = [
        (0.0, 0.0),
        (0.005, 0.001),
        (0.0095, 0.006),
        (0.0105, 0.012),
        (0.007, 0.019),
        (0.004, 0.023),
        (0.0052, 0.027),
        (0.0, 0.032),
    ]
    brass.append(move(lathe(drop, 14, "-Z"), (0.0, -0.022, -0.0635)))
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Opal", join(*[tulip((side * 0.11, -0.07, 0.038)) for side in (-1.0, 1.0)]), 60.0)
    return owner


def wall_mirror(at):
    owner = part("wall_mirror", at)
    w, h = 0.44, 0.61
    # A swept frame: a beaded outer fillet, an ogee, a hollow, a slip next the glass.
    rim = ringed(
        [
            (0.0, 0.0),
            (0.0, 0.012),
            (0.003, 0.016),
            (0.008, 0.017),
            (0.0105, 0.014),
            (0.015, 0.0145),
            (0.021, 0.02),
            (0.027, 0.0245),
            (0.0325, 0.025),
        ],
        [
            (0.037, 0.0215),
            (0.0395, 0.0165),
            (0.043, 0.015),
            (0.047, 0.0155),
            (0.049, 0.014),
            (0.05, 0.006),
            (0.05, 0.0),
        ],
    )
    gilt = [moulded(-w - 0.045, w + 0.045, -h - 0.045, h + 0.045, rim)]
    for k in range(44):
        for z in (-h - 0.0395, h + 0.0395):
            gilt.append(rivet((-0.473 + k * 0.022, -0.0155, z), 0.0045))
    for k in range(58):
        for x in (-w - 0.0395, w + 0.0395):
            gilt.append(rivet((x, -0.0155, -0.627 + k * 0.022), 0.0045))
    for sx in (-1.0, 1.0):
        for sz in (-1.0, 1.0):
            # A leaf laid over each mitre.
            x, z = sx * (w + 0.0245), sz * (h + 0.0245)
            reach, wide = 0.05, 0.012
            gilt.append(
                leaf(
                    spline(
                        [
                            (x + sx * 0.012, -0.016, z + sz * 0.012),
                            (x, -0.0245, z),
                            (x - sx * reach, -0.0235, z - sz * 0.002),
                        ],
                        3,
                    ),
                    [0.003, wide, wide, wide * 0.9, wide * 0.7, wide * 0.4, 0.001],
                    (0.0, -1.0, 0.0),
                    0.0015,
                )
            )
            gilt.append(
                leaf(
                    spline(
                        [
                            (x + sx * 0.012, -0.016, z + sz * 0.012),
                            (x, -0.0245, z),
                            (x - sx * 0.002, -0.0235, z - sz * reach),
                        ],
                        3,
                    ),
                    [0.003, wide, wide, wide * 0.9, wide * 0.7, wide * 0.4, 0.001],
                    (0.0, -1.0, 0.0),
                    0.0015,
                )
            )
    top = h + 0.045
    for side in (-1.0, 1.0):
        # Its cresting: a scroll either side of a shell.
        line = [
            (side * 0.215, -0.01, top + 0.004),
            (side * 0.17, -0.011, top + 0.012),
            (side * 0.12, -0.012, top + 0.034),
        ]
        for step in range(13):
            a = math.radians(70.0 + 32.0 * step)
            radius = 0.0235 * (1.0 - step / 15)
            line.append(
                (side * (0.088 + radius * math.cos(a)), -0.0125, top + 0.031 + radius * math.sin(a))
            )
        gilt.append(
            swept(
                line,
                [
                    0.0035 + 0.0035 * min(1.0, k / 3) - 0.0035 * k / len(line)
                    for k in range(len(line))
                ],
                8,
            )
        )
        gilt.append(
            leaf(
                spline(
                    [
                        (side * 0.21, -0.008, top + 0.002),
                        (side * 0.24, -0.012, top + 0.017),
                        (side * 0.275, -0.01, top + 0.005),
                    ],
                    3,
                ),
                [0.003, 0.008, 0.011, 0.01, 0.007, 0.004, 0.001],
                (0.0, -1.0, 0.3),
                0.002,
            )
        )
    for k in range(9):
        a = math.radians(18.0 + 18.0 * k)
        reach = 0.066 + 0.028 * math.sin(a) ** 3
        c, s = math.cos(a), math.sin(a)
        rib = [
            (0.012 * c, -0.012, top + 0.004 + 0.012 * s),
            (reach * 0.6 * c, -0.019, top + 0.004 + reach * 0.6 * s),
            (reach * 0.92 * c, -0.015, top + 0.004 + reach * 0.92 * s),
            (reach * c, -0.008, top + 0.004 + reach * s),
        ]
        gilt.append(leaf(rib, [0.004, 0.0095, 0.0125, 0.006], (0.0, -1.0, 0.0), 0.003))
    gilt.append(slab(-0.21, 0.21, -0.012, 0.0, top - 0.006, top + 0.007, 0.002))
    gilt.append(
        move(
            lathe([(0.016, 0.0), (0.014, 0.008), (0.007, 0.0125), (0.0, 0.0135)], 14, "-Y"),
            (0.0, -0.0115, top + 0.013),
        )
    )
    mesh(owner, "Brass", join(*gilt), 42.0)
    mesh(owner, "Dark", slab(-w, w, -0.004, 0.0, -h, h, 0.0), 35.0)
    # Bevelled an inch round its edge.
    plate = [(0.0, 0.0062), (0.022, 0.0078)]
    mesh(owner, "Mirror", moulded(-w, w, -h, h, plate, filled=True), 1.0)
    return owner


BOOKS = ("Upholstery", "Serge", "Baize", "Leather", "Canvas")


def book(x0, x1, deep, z, tall):
    """A book on its shelf, spine out: its back rounded, its boards square, raised bands across it."""
    half, middle, rows = (x1 - x0) / 2, (x0 + x1) / 2, []
    front = -0.022 - deep
    line = (
        [(x0, -0.024), (x0, front + 0.004)]
        + [
            (middle - half * math.cos(a), front + 0.0035 - 0.006 * math.sin(a))
            for a in (math.radians(20.0 + 35.0 * k) for k in range(5))
        ]
        + [(x1, front + 0.004), (x1, -0.024)]
    )
    for up in (0.0, tall):
        rows.append([(x, y, z + up) for x, y in line])
    return loft(rows)


def bookcase(at):
    owner = part("bookcase", at)
    wood = [
        slab(-0.5, 0.5, -0.02, 0.0, 0.0, 2.3, 0.0),
        slab(-0.49, 0.49, -0.094, -0.02, 0.1, 0.868, 0.0),
    ]
    plinth = [
        (0.0, 0.0),
        (-0.112, 0.0),
        (-0.112, 0.074),
        (-0.108, 0.082),
        (-0.104, 0.086),
        (-0.104, 0.092),
        (-0.1, 0.1),
        (0.0, 0.1),
    ]
    wood.append(drawn(plinth, -0.5, 0.5))
    for x0, x1 in ((-0.462, -0.004), (0.004, 0.462)):
        # A cupboard door: its frame, and a fielded panel sunk in it.
        wood.append(
            moulded(
                x0,
                x1,
                0.112,
                0.856,
                ringed(
                    [(0.0, 0.0), (0.0, 0.012), (0.002, 0.014), (0.05, 0.014)],
                    [(0.054, 0.011), (0.058, 0.006), (0.058, 0.0)],
                ),
                -0.094,
            )
        )
        wood.append(fielded(x0 + 0.056, x1 - 0.056, 0.168, 0.8, -0.0955, out=1.3))
    for x in (-0.481, 0.481):
        # A fluted stile either side, on its block, up to a carved block under the cornice.
        wood.append(slab(x - 0.019, x + 0.019, -0.106, -0.0, 0.1, 2.252, 0.002))
        for low, high in ((0.13, 0.84), (0.95, 2.17)):
            for off in (-0.0095, 0.0, 0.0095):
                wood.append(
                    slab(x + off - 0.0028, x + off + 0.0028, -0.1095, -0.105, low, high, 0.0012)
                )
        wood.append(slab(x - 0.019, x + 0.019, -0.112, 0.0, 0.1, 0.122, 0.002))
        wood.append(
            move(
                lathe(
                    [
                        (0.0145, 0.0),
                        (0.0145, 0.002),
                        (0.011, 0.004),
                        (0.0085, 0.002),
                        (0.005, 0.0045),
                        (0.0, 0.0055),
                    ],
                    16,
                    "-Y",
                ),
                (x, -0.106, 2.215),
            )
        )
    top = [
        (0.0, 0.862),
        (-0.106, 0.862),
        (-0.112, 0.866),
        (-0.115, 0.873),
        (-0.115, 0.887),
        (-0.112, 0.894),
        (-0.106, 0.9),
        (0.0, 0.9),
    ]
    wood.append(drawn(top, -0.5, 0.5))
    shelves = [0.9, 1.35, 1.8]
    for z in shelves[1:]:
        lip = [
            (-0.02, z - 0.02),
            (-0.09, z - 0.02),
            (-0.0935, z - 0.016),
            (-0.0935, z - 0.004),
            (-0.09, z),
            (-0.02, z),
        ]
        wood.append(drawn(lip, -0.465, 0.465))
    for x0, x1 in ((-0.462, -0.003), (0.003, 0.462)):
        # A glazed door: its stiles and rails, and the bars that part its panes.
        wood.append(
            moulded(
                x0,
                x1,
                0.908,
                2.238,
                ringed(
                    [(0.0, 0.0), (0.0, 0.008), (0.002, 0.01), (0.023, 0.01)],
                    [(0.027, 0.0065), (0.027, 0.0)],
                ),
                -0.0965,
            )
        )
        middle, low, high = (x0 + x1) / 2, 1.33, 1.93
        bars = [
            [(middle, 0.93), (middle, low)],
            [(middle, high), (middle, 2.215)],
            [(x0 + 0.025, low + 0.3), (middle - 0.105, low + 0.3)],
            [(middle + 0.105, low + 0.3), (x1 - 0.025, low + 0.3)],
        ]
        for (ax, az), (bx, bz) in bars:
            wood.append(
                slab(
                    min(ax, bx) - 0.0045,
                    max(ax, bx) + 0.0045,
                    -0.104,
                    -0.0985,
                    min(az, bz) - 0.0045,
                    max(az, bz) + 0.0045,
                    0.0018,
                )
            )
        oval = [
            (middle + 0.105 * math.cos(a), -0.1015, low + 0.3 + 0.3 * math.sin(a))
            for a in (2 * math.pi * k / 28 for k in range(28))
        ]
        wood.append(tube(oval, 0.0048, 6, closed=True))
    cornice = [
        (0.0, 2.245),
        (-0.108, 2.245),
        (-0.108, 2.262),
        (-0.104, 2.265),
        (-0.104, 2.289),
        (-0.108, 2.292),
        (-0.112, 2.302),
        (-0.121, 2.312),
        (-0.1265, 2.322),
        (-0.1265, 2.33),
        (-0.13, 2.333),
        (-0.13, 2.347),
        (-0.127, 2.35),
        (0.0, 2.35),
    ]
    wood.append(drawn(cornice, -0.51, 0.51))
    for k in range(34):
        x = -0.495 + k * 0.03
        wood.append(slab(x - 0.0085, x + 0.0085, -0.1145, -0.1035, 2.268, 2.2875, 0.0))
    brass = [move(knob(0.0095), (side * 0.028, -0.108, 0.5)) for side in (-1.0, 1.0)]
    for side in (-1.0, 1.0):
        brass.append(slab(*sorted((side * 0.009, side * 0.02)), -0.1085, -0.106, 1.6, 1.65, 0.001))
        brass.append(move(cylinder(0.0032, 0.006, 8, "-Y", 0.001), (side * 0.0145, -0.108, 1.635)))
        for z in (1.02, 2.12, 0.2, 0.76):
            brass.append(
                move(cylinder(0.0045, 0.045, 8, "Z", 0.001, -0.0225), (side * 0.463, -0.108, z))
            )
    glass = [slab(-0.44, 0.44, -0.0995, -0.098, 0.93, 2.215, 0.0)]
    books, labels = {name: [] for name in BOOKS}, []
    spine = 0
    for low, high in zip(shelves, [*shelves[1:], 2.245]):
        x, clear_tall = -0.458, high - low - 0.045
        while x < 0.448:
            # A run of one set, or books by themselves, a gap where one is out.
            run = 5 if spine % 4 == 1 else 1
            wide = 0.026 + 0.009 * ((spine * 7) % 4)
            tall, deep = (
                clear_tall * (0.66 + 0.075 * ((spine * 5) % 4)),
                0.054 + 0.004 * ((spine * 3) % 4),
            )
            binding = BOOKS[(spine * 3 + spine // 5) % len(BOOKS)]
            for _ in range(run):
                if x + wide > 0.458:
                    break
                books[binding].append(book(x + 0.0008, x + wide - 0.0008, deep, low, tall))
                for share in (0.1, 0.72, 0.88):
                    z = low + tall * share
                    labels.append(
                        slab(
                            x + wide * 0.16,
                            x + wide * 0.84,
                            -0.0252 - deep,
                            -0.022 - deep,
                            z,
                            z + (0.0028 if share != 0.72 else 0.024),
                            0.0,
                        )
                    )
                x += wide
            spine += 1
            x += 0.034 if spine % 9 == 0 else 0.0004
            if x + 0.026 > 0.458:
                break
    mesh(owner, "Wood", join(*wood), 35.0)
    mesh(owner, "Brass", join(*brass, *labels), 40.0)
    mesh(owner, "Glass", join(*glass), 35.0)
    for name, pieces in books.items():
        mesh(owner, name, join(*pieces), 40.0)
    return owner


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


def clock_face(centre, radius=0.16):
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
    # Ten past ten.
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
    for outline, turn_, out in ((hour_hand, 305.0, 0.0345), (minute_hand, 60.0, 0.0365)):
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


def wall_clock(at):
    owner = part("wall_clock", at)
    brass, dial, marks = clock_face((0.0, 0.0, 0.0))
    mesh(owner, "Brass", brass, 40.0)
    mesh(owner, "White", dial, 35.0)
    mesh(owner, "Iron", marks, 35.0)
    return owner


def relief(rows, folds=0.0, count=9, across=24):
    """A form carved in half round out of a panel: at each height its middle, half its breadth, how far it
    stands out, and how deep its folds are cut."""
    loops = []
    for x, z, half, deep, cut in rows:
        line = []
        for k in range(across + 1):
            a = math.pi * k / across
            fold = 1.0 - (folds * cut) * (0.5 + 0.5 * math.cos(count * a))
            line.append(
                (
                    x - half * math.cos(a) * (0.94 + 0.06 * fold),
                    -0.012 - deep * math.sin(a) ** 0.75 * fold,
                    z,
                )
            )
        loops.append([*line, (x + half * 0.98, -0.006, z), (x - half * 0.98, -0.006, z)])
    return loft(loops)


def figure(x, side):
    """A robed and winged figure in relief, leaning in to the clock, an arm out to its wreath."""
    pieces = []
    lean = -side * 0.02
    robe = [
        (0.0, 1.0, 0.105, 0.034, 1.0),
        (0.004, 1.03, 0.11, 0.045, 1.0),
        (0.0, 1.12, 0.1, 0.047, 1.0),
        (0.0, 1.25, 0.09, 0.046, 0.9),
        (0.2, 1.38, 0.083, 0.048, 0.75),
        (0.5, 1.48, 0.075, 0.049, 0.55),
        (0.7, 1.55, 0.063, 0.045, 0.3),
        (0.8, 1.6, 0.06, 0.044, 0.35),
        (0.9, 1.67, 0.071, 0.049, 0.3),
        (1.0, 1.73, 0.077, 0.048, 0.15),
        (1.0, 1.775, 0.07, 0.038, 0.0),
        (1.0, 1.8, 0.038, 0.028, 0.0),
        (1.05, 1.82, 0.021, 0.026, 0.0),
        (1.1, 1.845, 0.019, 0.026, 0.0),
    ]
    pieces.append(
        relief([(x + lean * a, z, half, deep, cut) for a, z, half, deep, cut in robe], 0.42)
    )
    # A sash at the waist, a fold of the robe thrown over the arm.
    pieces.append(
        relief(
            [
                (x + lean * 0.75, 1.548, 0.066, 0.049, 0.0),
                (x + lean * 0.78, 1.558, 0.067, 0.051, 0.0),
                (x + lean * 0.8, 1.572, 0.064, 0.049, 0.0),
            ]
        )
    )
    head = x + lean * 1.3 - side * 0.006
    pieces.append(
        relief(
            [
                (head, 1.84, 0.012, 0.026, 0.0),
                (head, 1.85, 0.026, 0.037, 0.0),
                (head, 1.87, 0.034, 0.045, 0.0),
                (head, 1.895, 0.037, 0.047, 0.0),
                (head, 1.918, 0.034, 0.044, 0.0),
                (head, 1.935, 0.024, 0.034, 0.0),
                (head, 1.943, 0.008, 0.02, 0.0),
            ],
            across=14,
        )
    )
    for k in range(7):
        # Its hair, in locks back from the brow.
        a = math.radians(20.0 + 23.0 * k)
        pieces.append(
            swept(
                [
                    (head + 0.03 * math.cos(a), -0.046, 1.898 + 0.03 * math.sin(a)),
                    (head + 0.041 * math.cos(a), -0.036, 1.898 + 0.042 * math.sin(a)),
                    (head + 0.041 * math.cos(a), -0.016, 1.893 + 0.042 * math.sin(a)),
                ],
                [0.005, 0.0085, 0.0075],
                7,
            )
        )
    shoulder = (x + lean - side * 0.05, -0.044, 1.752)
    arm = spline(
        [
            shoulder,
            (x - side * 0.112, -0.055, 1.71),
            (x - side * 0.168, -0.055, 1.715),
            (x - side * 0.215, -0.05, 1.735),
        ],
        3,
    )
    pieces.append(
        swept(arm, [0.026, 0.0245, 0.022, 0.0195, 0.018, 0.0165, 0.0145, 0.012, 0.0125, 0.009], 10)
    )
    far = spline(
        [
            (x + lean + side * 0.055, -0.04, 1.745),
            (x + side * 0.098, -0.05, 1.66),
            (x + side * 0.066, -0.06, 1.585),
            (x + side * 0.015, -0.064, 1.6),
        ],
        3,
    )
    pieces.append(
        swept(far, [0.0255, 0.0235, 0.021, 0.019, 0.017, 0.016, 0.0145, 0.0125, 0.0125, 0.009], 10)
    )
    for k in range(8):
        # The wing behind its shoulder, its feathers laid from the longest down.
        share = k / 7
        root = Vector(
            (
                x + side * (0.045 + 0.055 * share),
                -0.02,
                1.765 + 0.1 * math.sin(math.pi * share * 0.75),
            )
        )
        a = math.radians(-78.0 + 74.0 * share)
        reach = 0.3 - 0.14 * share
        tip = root + Vector((side * math.cos(a) * reach * 0.62, 0.004, math.sin(a) * reach))
        middle = root.lerp(tip, 0.5) + Vector((side * 0.02, -0.007, 0.01))
        pieces.append(
            leaf(
                spline([root, middle, tip], 3),
                [0.011, 0.016, 0.018, 0.018, 0.0165, 0.013, 0.004],
                (0.0, -1.0, 0.0),
                0.004,
            )
        )
    crest = spline(
        [
            (x + side * 0.03, -0.024, 1.765),
            (x + side * 0.075, -0.029, 1.86),
            (x + side * 0.125, -0.026, 1.872),
            (x + side * 0.155, -0.018, 1.842),
        ],
        3,
    )
    pieces.append(
        swept(crest, [0.012, 0.0135, 0.0145, 0.0145, 0.014, 0.0125, 0.011, 0.009, 0.007, 0.004], 8)
    )
    for off in (-0.045, 0.02):
        # Its feet under the hem.
        pieces.append(
            relief(
                [
                    (x + off, 0.978, 0.02, 0.02, 0.0),
                    (x + off, 0.985, 0.024, 0.038, 0.0),
                    (x + off, 1.0, 0.02, 0.034, 0.0),
                ],
                across=8,
            )
        )
    return pieces


def flower(x, z, reach, y):
    """A carved flower on a panel: six petals round its eye."""
    petals = []
    for k in range(6):
        c, s = math.cos(math.pi * k / 3), math.sin(math.pi * k / 3)
        spine = [
            (x + reach * a * c, y - b, z + reach * a * s)
            for a, b in ((0.1, 0.0), (0.6, 0.005), (1.0, 0.001))
        ]
        petals.append(
            leaf(spine, [reach * 0.18, reach * 0.42, reach * 0.14], (0.0, -1.0, 0.0), 0.003)
        )
    petals.append(
        move(lathe([(reach * 0.26, 0.0), (reach * 0.2, 0.006), (0.0, 0.009)], 10, "-Y"), (x, y, z))
    )
    return petals


def clock_panel(at):
    owner = part("clock_panel", at)
    carved = [slab(-0.79, 0.79, -0.012, 0.0, 0.86, 2.34, 0.0)]
    frame = ringed(
        [(0.0, 0.0), (0.0, 0.026), (0.004, 0.031), (0.018, 0.032), (0.022, 0.028), (0.028, 0.027)],
        [
            (0.05, 0.027),
            (0.054, 0.031),
            (0.062, 0.03),
            (0.069, 0.021),
            (0.074, 0.0125),
            (0.074, 0.0),
        ],
    )
    carved.append(moulded(-0.8, 0.8, 0.85, 2.35, frame))
    for k in range(30):
        for x in (-0.761, 0.761):
            # A run of husks down each stile.
            z = 0.94 + k * 0.0452
            carved.append(
                leaf(
                    [(x, -0.026, z + 0.042), (x, -0.031, z + 0.022), (x, -0.027, z)],
                    [0.003, 0.0125, 0.003],
                    (0.0, -1.0, 0.0),
                    0.004,
                )
            )
    # The ledge the figures stand on, its front carved with a festoon.
    carved.append(
        drawn(
            [
                (0.0, 0.955),
                (-0.046, 0.955),
                (-0.05, 0.96),
                (-0.05, 0.968),
                (-0.044, 0.977),
                (0.0, 0.98),
            ],
            -0.7,
            0.7,
        )
    )
    for side in (-1.0, 1.0):
        carved += figure(side * 0.45, side)
        # The scroll that carries the clock from the ledge, a leaf down it.
        line = [
            (side * 0.2, -0.028, 1.0),
            (side * 0.12, -0.032, 1.05),
            (side * 0.1, -0.034, 1.15),
            (side * 0.15, -0.032, 1.27),
        ]
        for step in range(12):
            a = math.radians(-30.0 + 36.0 * step)
            radius = 0.04 * (1.0 - step / 14)
            line.append(
                (side * (0.145 + radius * math.cos(a)), -0.03, 1.315 + radius * math.sin(a))
            )
        line = spline(line, 2)
        carved.append(
            swept(
                line,
                [
                    0.008 + 0.0075 * min(1.0, k / 6) - 0.009 * k / len(line)
                    for k in range(len(line))
                ],
                9,
            )
        )
        for k in range(5):
            z, x = 1.03 + 0.05 * k, side * (0.075 - 0.012 * k)
            carved.append(
                leaf(
                    spline(
                        [(0.0, -0.026, z), (x * 0.7, -0.037, z + 0.02), (x, -0.028, z + 0.055)], 2
                    ),
                    [0.006, 0.014, 0.015, 0.009, 0.002],
                    (0.0, -1.0, 0.0),
                    0.004,
                )
            )
    for k in range(26):
        # A wreath of laurel round the clock, leaf over leaf up either side of it.
        side = 1.0 if k < 13 else -1.0
        a0 = math.radians(-84.0 + 13.2 * (k % 13))
        for reach, tilt in ((0.196, 0.0), (0.182, -0.02), (0.21, 0.02)):
            spine = []
            for share in (0.0, 0.5, 1.0):
                a, r = a0 + 0.3 * share, reach + (tilt * share if tilt else 0.004 * share)
                spine.append(
                    (
                        side * r * math.cos(a),
                        -0.022
                        - 0.014 * math.sin(math.pi * (0.2 + 0.7 * share))
                        - (0.004 if not tilt else 0.0),
                        1.6 + r * math.sin(a),
                    )
                )
            carved.append(leaf(spine, [0.004, 0.012, 0.0015], (0.0, -1.0, 0.0), 0.0035))
    for side in (-1.0, 1.0):
        # A festoon of leaves and flowers under the entablature, from a bow at its end to the middle.
        for k in range(21):
            share = k / 20
            x, z = side * (0.62 - 0.6 * share), 2.215 - 0.135 * math.sin(math.pi * share) ** 0.8
            swell = 0.016 + 0.02 * math.sin(math.pi * share)
            for hand in (-1.0, 1.0):
                spine = [
                    (x, -0.024, z),
                    (x - side * 0.02, -0.03 - swell * 0.45, z + hand * swell * 0.75),
                    (x - side * 0.045, -0.026, z + hand * swell * 1.15),
                ]
                carved.append(leaf(spine, [0.005, 0.0145, 0.002], (0.0, -1.0, 0.0), 0.004))
            if k % 5 == 2:
                carved += flower(x, z, 0.019 + swell * 0.35, -0.032 - swell * 0.4)
        for hand in (-1.0, 1.0):
            bow = spline(
                [
                    (side * 0.63, -0.026, 2.225),
                    (side * 0.63 + hand * 0.03, -0.034, 2.25),
                    (side * 0.63 + hand * 0.05, -0.03, 2.225),
                    (side * 0.63 + hand * 0.02, -0.032, 2.213),
                    (side * 0.63, -0.026, 2.225),
                ],
                3,
            )
            carved.append(swept(bow, [0.0065] * len(bow), 7, 0.6))
            tail = spline(
                [
                    (side * 0.63, -0.026, 2.22),
                    (side * 0.63 + hand * 0.016, -0.03, 2.16),
                    (side * 0.63 + hand * 0.008, -0.028, 2.1),
                    (side * 0.63 + hand * 0.022, -0.026, 2.045),
                ],
                3,
            )
            carved.append(swept(tail, [0.0075] * (len(tail) - 1) + [0.003], 7, 0.5))
    ribbon = [
        (-0.07, -0.03, 1.375),
        (-0.035, -0.04, 1.396),
        (0.0, -0.044, 1.392),
        (0.035, -0.04, 1.396),
        (0.07, -0.03, 1.375),
    ]
    carved.append(swept(spline(ribbon, 3), [0.006] * 6 + [0.0115] + [0.006] * 6, 8))
    # The entablature over it, dentilled, and the broken pediment with an urn between its rakes.
    beam = [
        (0.0, 2.3),
        (-0.05, 2.3),
        (-0.05, 2.325),
        (-0.055, 2.329),
        (-0.055, 2.352),
        (-0.075, 2.358),
        (-0.092, 2.37),
        (-0.1, 2.384),
        (-0.1, 2.396),
        (-0.106, 2.4),
        (-0.11, 2.408),
        (-0.11, 2.42),
        (0.0, 2.42),
    ]
    carved.append(drawn(beam, -0.9, 0.9))
    for k in range(45):
        x = -0.88 + k * 0.04
        carved.append(slab(x - 0.0115, x + 0.0115, -0.071, -0.052, 2.332, 2.3535, 0.0))
    for side in (-1.0, 1.0):
        rows = []
        for share in (0.0, 0.25, 0.5, 0.75, 1.0):
            x, foot = side * (0.9 - 0.6 * share), 2.42 + 0.07 * share**1.4
            rows.append(
                [
                    (x, 0.0, foot),
                    (x, -0.07, foot),
                    (x, -0.074, foot + 0.012),
                    (x, -0.09, foot + 0.022),
                    (x, -0.095, foot + 0.034),
                    (x, -0.095, foot + 0.042),
                    (x, 0.0, foot + 0.042),
                ]
            )
        carved.append(loft(rows))
        carved.append(
            move(
                lathe(
                    [
                        (0.034, 0.0),
                        (0.034, 0.09),
                        (0.029, 0.094),
                        (0.024, 0.09),
                        (0.016, 0.092),
                        (0.01, 0.098),
                        (0.0, 0.1),
                    ],
                    24,
                    "-Y",
                ),
                (side * 0.292, 0.0, 2.505),
            )
        )
    urn = [
        (0.034, 0.0),
        (0.034, 0.008),
        (0.014, 0.014),
        (0.011, 0.026),
        (0.02, 0.034),
        (0.038, 0.05),
        (0.043, 0.064),
        (0.04, 0.072),
        (0.028, 0.076),
        (0.03, 0.084),
        (0.02, 0.092),
        (0.008, 0.1),
        (0.011, 0.108),
        (0.008, 0.119),
        (0.0, 0.13),
    ]
    carved.append(move(lathe(urn, 24), (0.0, -0.05, 2.42)))
    brass, dial, marks = clock_face((0.0, -0.014, 1.6))
    mesh(owner, "Wood", join(*carved), 45.0)
    mesh(owner, "Brass", brass, 40.0)
    mesh(owner, "White", dial, 35.0)
    mesh(owner, "Iron", marks, 35.0)
    return owner


def sideboard(at):
    owner = part("sideboard", at)
    wood, brass = [slab(-0.87, 0.87, -0.088, 0.0, 0.1, 0.95, 0.0)], []
    plinth = [
        (0.0, 0.0),
        (-0.106, 0.0),
        (-0.106, 0.07),
        (-0.102, 0.077),
        (-0.098, 0.08),
        (-0.096, 0.088),
        (-0.092, 0.095),
        (0.0, 0.1),
    ]
    wood.append(drawn(plinth, -0.89, 0.89))
    door = ringed(
        [(0.0, 0.0), (0.0, 0.01), (0.002, 0.012), (0.045, 0.012)],
        [(0.049, 0.0095), (0.053, 0.005), (0.053, 0.0)],
    )
    for k in range(3):
        x0, x1 = -0.843 + k * 0.569, -0.843 + k * 0.569 + 0.548
        for a, b in ((x0, (x0 + x1) / 2 - 0.002), ((x0 + x1) / 2 + 0.002, x1)):
            wood.append(moulded(a, b, 0.115, 0.672, door, -0.088))
            wood.append(fielded(a + 0.05, b - 0.05, 0.166, 0.621, -0.0895, out=1.2))
        # A drawer over each pair of doors, cockbeaded, a pull at either end and its lock between.
        wood.append(
            moulded(
                x0,
                x1,
                0.692,
                0.9,
                [(0.0, 0.0), (0.0, 0.0115), (0.0015, 0.013), (0.004, 0.0125), (0.0055, 0.0095)],
                -0.088,
                filled=True,
            )
        )
        middle = (x0 + x1) / 2
        for side in (-1.0, 1.0):
            brass.append(drop_handle(middle + side * 0.14, -0.0975, 0.808))
            brass.append(move(knob(0.008), (middle + side * 0.022, -0.1, 0.44)))
        brass.append(
            move(
                lathe([(0.0085, 0.0), (0.0085, 0.0012), (0.0055, 0.002), (0.0, 0.002)], 14, "-Y"),
                (middle, -0.0975, 0.82),
            )
        )
    for x in (-0.866, -0.2845, 0.2845, 0.866):
        # A stile between the bays: a turned and reeded half column on its block, a rosette over it.
        wide = 0.022 if abs(x) > 0.5 else 0.0098
        wood.append(slab(x - wide, x + wide, -0.104, 0.0, 0.1, 0.95, 0.002))
        for step in range(3 if wide > 0.02 else 1):
            off = (step - 1) * 0.0125 if wide > 0.02 else 0.0
            wood.append(tube([(x + off, -0.104, 0.145), (x + off, -0.104, 0.642)], 0.0048, 8))
        if wide > 0.02:
            z = 0.796
            wood.append(
                move(
                    lathe(
                        [
                            (0.0195, 0.0),
                            (0.0195, 0.003),
                            (0.0155, 0.006),
                            (0.012, 0.003),
                            (0.0075, 0.0055),
                            (0.0, 0.0075),
                        ],
                        20,
                        "-Y",
                    ),
                    (x, -0.104, z),
                )
            )
            for k in range(8):
                a = 2 * math.pi * k / 8
                wood.append(
                    rivet((x + 0.0135 * math.cos(a), -0.107, z + 0.0135 * math.sin(a)), 0.003)
                )
    top = [
        (0.0, 0.925),
        (-0.1, 0.925),
        (-0.104, 0.933),
        (-0.106, 0.942),
        (-0.112, 0.949),
        (-0.118, 0.956),
        (-0.12, 0.966),
        (-0.118, 0.978),
        (-0.112, 0.986),
        (-0.104, 0.99),
        (0.0, 0.99),
    ]
    wood.append(drawn(top, -0.9, 0.9))
    for z, r in ((1.115, 0.0062), (1.045, 0.004)):
        brass.append(tube([(-0.865, -0.02, z), (0.865, -0.02, z)], r, 10))
    for k in range(9):
        x, end = -0.865 + k * 0.21625, k in (0, 8)
        post = [
            (0.012, 0.0),
            (0.012, 0.003),
            (0.006, 0.006),
            (0.0045, 0.02),
            (0.0065, 0.05),
            (0.0045, 0.054),
            (0.0045, 0.118),
        ]
        post += (
            [
                (0.0105, 0.121),
                (0.0105, 0.13),
                (0.006, 0.134),
                (0.0095, 0.144),
                (0.0085, 0.153),
                (0.0, 0.16),
            ]
            if end
            else [(0.0075, 0.121), (0.0075, 0.129), (0.0, 0.132)]
        )
        brass.append(move(lathe(post, 12), (x, -0.02, 0.99)))
    mesh(owner, "Wood", join(*wood), 38.0)
    mesh(owner, "Brass", join(*brass), 42.0)
    return owner


def serving_hatch(at):
    owner = part("serving_hatch", at)
    w, h = 0.55, 0.35
    # An architrave round three sides of it, mitred; a cornice over.
    line = [
        (0.0, 0.0),
        (0.0, 0.022),
        (0.004, 0.028),
        (0.012, 0.03),
        (0.016, 0.026),
        (0.022, 0.0215),
        (0.04, 0.0195),
        (0.044, 0.0165),
        (0.05, 0.0165),
        (0.056, 0.0135),
        (0.06, 0.013),
        (0.06, 0.0),
    ]
    rows = []
    for x, z in (
        (-w - 0.06, -h - 0.02),
        (-w - 0.06, h + 0.06),
        (w + 0.06, h + 0.06),
        (w + 0.06, -h - 0.02),
    ):
        sx, sz = -1.0 if x > 0.0 else 1.0, 0.0 if z < 0.0 else -1.0
        rows.append([(x + sx * a, -b, z + sz * a) for a, b in line])
    white = [loft(rows)]
    crown = [
        (0.0, h + 0.054),
        (-0.03, h + 0.054),
        (-0.033, h + 0.062),
        (-0.043, h + 0.07),
        (-0.052, h + 0.078),
        (-0.054, h + 0.084),
        (-0.06, h + 0.087),
        (-0.06, h + 0.097),
        (-0.057, h + 0.1),
        (0.0, h + 0.1),
    ]
    white.append(drawn(crown, -w - 0.08, w + 0.08))
    wood = [slab(-w, w, -0.012, 0.0, -h, h, 0.0)]
    door = ringed(
        [(0.0, 0.0), (0.0, 0.0125), (0.0015, 0.014), (0.042, 0.014)],
        [(0.046, 0.011), (0.05, 0.005), (0.05, 0.0)],
    )
    for x0, x1 in ((-w + 0.002, -0.0015), (0.0015, w - 0.002)):
        wood.append(moulded(x0, x1, -h + 0.002, h - 0.002, door, -0.012))
        wood.append(fielded(x0 + 0.048, x1 - 0.048, -h + 0.05, h - 0.05, -0.0135, out=1.3))
    shelf = [
        (0.0, -h - 0.05),
        (-0.088, -h - 0.05),
        (-0.096, -h - 0.044),
        (-0.1, -h - 0.036),
        (-0.0985, -h - 0.026),
        (-0.092, -h - 0.02),
        (0.0, -h - 0.02),
    ]
    wood.append(drawn(shelf, -w - 0.1, w + 0.1, 0.002))
    for x in (-w + 0.05, 0.0, w - 0.05):
        # A scrolled bracket under it.
        curve = [
            (0.0, -h - 0.15),
            (-0.012, -h - 0.148),
            (-0.018, -h - 0.136),
            (-0.017, -h - 0.115),
            (-0.026, -h - 0.09),
            (-0.05, -h - 0.074),
            (-0.074, -h - 0.069),
            (-0.084, -h - 0.061),
            (-0.085, -h - 0.05),
            (0.0, -h - 0.05),
        ]
        wood.append(side_prism(curve, 0.022, x, 0.002))
    brass = [move(knob(0.0085), (x, -0.026, -h + 0.09)) for x in (-0.026, 0.026)]
    for side in (-1.0, 1.0):
        for z in (-h + 0.09, h - 0.09):
            brass.append(
                move(
                    cylinder(0.005, 0.05, 10, "Z", 0.0012, -0.025), (side * (w - 0.002), -0.0275, z)
                )
            )
    mesh(owner, "White", join(*white), 38.0)
    mesh(owner, "Wood", join(*wood), 38.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def notice_board(at):
    owner = part("notice_board", at)
    w, h = 0.325, 0.245
    rim = ringed(
        [
            (0.0, 0.0),
            (0.0, 0.019),
            (0.003, 0.0235),
            (0.008, 0.0255),
            (0.013, 0.0245),
            (0.017, 0.0205),
            (0.021, 0.0195),
            (0.03, 0.0195),
        ],
        [(0.034, 0.0165), (0.038, 0.0115), (0.04, 0.009), (0.04, 0.0)],
    )
    wood = [moulded(-w, w, -h, h, rim)]
    papers, brass, words = [], [], []
    for x, z, half, tall, tilt in (
        (-0.17, 0.075, 0.066, 0.09, 1.5),
        (0.022, 0.082, 0.078, 0.102, -0.8),
        (0.2, 0.055, 0.06, 0.084, 2.4),
        (-0.135, -0.115, 0.068, 0.07, -1.7),
        (0.06, -0.128, 0.056, 0.064, 0.9),
        (0.205, -0.112, 0.055, 0.074, -2.1),
    ):
        place = Matrix.Translation((x, 0.0, z)) @ Matrix.Rotation(math.radians(tilt), 4, "Y")
        # A sheet pinned at its head, its foot lifted off the cork.
        rows = []
        for share in (0.0, 0.35, 0.7, 1.0):
            b, lift = tall - 2 * tall * share, 0.0045 * share**2.5
            rows.append(
                [
                    (-half, -0.0095 - lift, b),
                    (half, -0.0095 - lift * 0.4, b),
                    (half, -0.0102 - lift * 0.4, b),
                    (-half, -0.0102 - lift, b),
                ]
            )
        papers.append(move(loft(rows), matrix=place))
        words.append(
            move(
                slab(-half * 0.6, half * 0.6, -0.0108, -0.0103, tall * 0.62, tall * 0.76, 0.0),
                matrix=place,
            )
        )
        for row in range(7):
            b = tall * (0.42 - 0.18 * row)
            long = half * (0.76 if row % 3 != 2 else 0.35)
            share = (tall - b) / (2 * tall)
            lift = 0.0045 * share**2.5
            words.append(
                move(
                    slab(
                        -half * 0.78, long, -0.0108 - lift, -0.0103 - lift * 0.4, b, b + 0.0032, 0.0
                    ),
                    matrix=place,
                )
            )
        brass.append(
            move(
                lathe([(0.0045, 0.0), (0.0048, 0.002), (0.003, 0.0035), (0.0, 0.004)], 10, "-Y"),
                matrix=place @ Matrix.Translation((0.0, -0.0102, tall - 0.009)),
            )
        )
    mesh(owner, "Wood", join(*wood), 38.0)
    mesh(
        owner,
        "Leather",
        slab(-w + 0.036, w - 0.036, -0.0092, 0.0, -h + 0.036, h - 0.036, 0.0),
        35.0,
    )
    mesh(owner, "Linen", join(*papers), 35.0)
    mesh(owner, "Iron", join(*words), 35.0)
    mesh(owner, "Brass", join(*brass), 40.0)
    return owner


def hanging_basket(at):
    owner = part("hanging_basket", at)
    iron = [
        lathe(
            [
                (0.0, 0.0),
                (0.032, 0.0),
                (0.032, -0.004),
                (0.026, -0.009),
                (0.012, -0.013),
                (0.008, -0.022),
                (0.0, -0.024),
            ],
            20,
        )
    ]
    hook = spline(
        [
            (0.0, 0.0, -0.02),
            (0.0, 0.0, -0.034),
            (0.013, 0.0, -0.046),
            (0.008, 0.0, -0.062),
            (-0.006, 0.0, -0.063),
            (-0.013, 0.0, -0.053),
        ],
        3,
    )
    iron.append(tube(hook, 0.003, 6))
    for k in range(3):
        # A chain to the rim, its links on edge and flat by turns.
        angle = 2 * math.pi * k / 3
        head = Vector((0.0, 0.0, -0.063))
        foot = Vector((0.176 * math.cos(angle), 0.176 * math.sin(angle), -0.352))
        way = (foot - head).normalized()
        side = way.orthogonal().normalized()
        other, count = way.cross(side), 15
        for link in range(count):
            middle = head.lerp(foot, (link + 0.5) / count)
            across = side if link % 2 else other
            half = (foot - head).length / count * 0.66
            ring = [
                middle + way * half * math.cos(a) + across * 0.0058 * math.sin(a)
                for a in (2 * math.pi * j / 8 for j in range(8))
            ]
            iron.append(tube(ring, 0.0016, 4, closed=True))
    # The basket: canes woven in and out of its ribs.
    wicker, ribs = [], 18
    shape = [
        (0.075, -0.505),
        (0.112, -0.487),
        (0.14, -0.463),
        (0.158, -0.436),
        (0.169, -0.408),
        (0.175, -0.381),
        (0.178, -0.357),
    ]
    line = spline([(r, 0.0, z) for r, z in shape], 2)
    for level, point in enumerate(line):
        ring = []
        for j in range(ribs * 2):
            a = math.pi * j / ribs
            weave = 0.0042 * (1.0 if (j + level) % 2 else -1.0)
            ring.append(((point.x + weave) * math.cos(a), (point.x + weave) * math.sin(a), point.z))
        wicker.append(tube(ring, 0.0082, 5, closed=True))
    for lift, off in ((0.004, 0.0), (0.012, 0.09)):
        ring = [
            (
                (0.181 + 0.004 * math.cos(9 * a + off * 30)) * math.cos(a),
                (0.181 + 0.004 * math.cos(9 * a + off * 30)) * math.sin(a),
                -0.355 + lift + 0.003 * math.sin(9 * a + off * 30),
            )
            for a in (2 * math.pi * j / 36 for j in range(36))
        ]
        wicker.append(tube(ring, 0.0075, 6, closed=True))
    wicker.append(
        lathe(
            [
                (0.0, -0.508),
                (0.074, -0.508),
                (0.084, -0.498),
                (0.12, -0.474),
                (0.15, -0.436),
                (0.168, -0.39),
                (0.17, -0.36),
                (0.0, -0.362),
            ],
            24,
        )
    )
    # Ferns out of it: fronds arched up and over its rim, each a rib with its leaflets.
    green = [
        move(
            lathe([(0.168, 0.0), (0.15, 0.03), (0.1, 0.055), (0.045, 0.066), (0.0, 0.068)], 16),
            (0.0, 0.0, -0.362),
        )
    ]
    for k in range(20):
        angle = k * 2.39996
        high = k % 3
        reach = (0.292, 0.25, 0.19)[high] - 0.01 * (k % 4)
        fall = (0.301, 0.16, 0.0)[high] - 0.012 * (k % 5)
        c, s = math.cos(angle), math.sin(angle)
        rise = (0.035, 0.075, 0.12)[high]
        spine = spline(
            [
                (0.05 * c, 0.05 * s, -0.31),
                (0.115 * c, 0.115 * s, -0.31 + rise * 0.85),
                (reach * 0.82 * c, reach * 0.82 * s, -0.31 + rise * 0.6 - fall * 0.25),
                (reach * c, reach * s, -0.35 - fall),
            ],
            4,
        )
        green.append(tube(spine, 0.0017, 4))
        for index in range(2, len(spine)):
            share = index / (len(spine) - 1)
            ahead = (spine[index] - spine[index - 1]).normalized()
            flat = ahead.cross(Vector((c, s, 1.0))).normalized()
            long = 0.047 * math.sin(math.pi * (0.16 + 0.8 * share)) + 0.006
            for hand in (-1.0, 1.0):
                for half_step in (0.0,):
                    root = spine[index].lerp(spine[index - 1], half_step)
                    tip = (
                        root
                        + (flat * hand + ahead * 0.55).normalized() * long
                        - Vector((0.0, 0.0, long * 0.22))
                    )
                    side = ahead * 0.0105
                    up = Vector((c * 0.35, s * 0.35, 1.0)).normalized() * 0.0016
                    middle = root.lerp(tip, 0.45)
                    green.append(leaflet(root, middle, tip, side, up))
    mesh(owner, "Iron", join(*iron), 45.0)
    mesh(owner, "Tread", join(*wicker), 50.0)
    mesh(owner, "Baize", join(*green), 60.0)
    return owner


def leaflet(root, middle, tip, side, up):
    """A leaflet: four corners, its face up and its back down."""
    bm = bmesh.new()
    top = [bm.verts.new(point + up) for point in (root, middle - side, tip, middle + side)]
    low = [bm.verts.new(point - up) for point in (root, middle - side, tip, middle + side)]
    bm.faces.new(top)
    bm.faces.new(list(reversed(low)))
    for k in range(4):
        bm.faces.new((top[k], low[k], low[(k + 1) % 4], top[(k + 1) % 4]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def drop(tall, wide):
    """A cut crystal drop hung by its point, six-sided."""
    return lathe(
        [
            (0.0, 0.0),
            (wide * 0.45, -tall * 0.12),
            (wide * 0.7, -tall * 0.42),
            (wide, -tall * 0.68),
            (wide * 0.72, -tall * 0.86),
            (0.0, -tall),
        ],
        6,
    )


def chandelier(at):
    owner = part("chandelier", at)
    brass, opal, glass = [], [], []
    rose = [
        (0.0, 0.0),
        (0.165, 0.0),
        (0.168, -0.004),
        (0.165, -0.009),
        (0.157, -0.0115),
        (0.15, -0.009),
        (0.142, -0.0105),
        (0.115, -0.021),
        (0.092, -0.032),
        (0.078, -0.035),
        (0.072, -0.0415),
        (0.052, -0.047),
        (0.03, -0.049),
        (0.0, -0.05),
    ]
    brass.append(lathe(rose, 48))
    for k in range(16):
        a = 2 * math.pi * k / 16
        c, s = math.cos(a), math.sin(a)
        brass.append(
            leaf(
                [
                    (0.076 * c, 0.076 * s, -0.037),
                    (0.1 * c, 0.1 * s, -0.034),
                    (0.126 * c, 0.126 * s, -0.024),
                    (0.147 * c, 0.147 * s, -0.013),
                ],
                [0.007, 0.0155, 0.0165, 0.003],
                (0.0, 0.0, -1.0),
                0.003,
            )
        )
    for k in range(3):
        angle = 2 * math.pi * k / 3 + math.pi / 6
        c, s = math.cos(angle), math.sin(angle)
        head, foot = (
            Vector((0.062 * c, 0.062 * s, -0.044)),
            Vector((0.405 * c, 0.405 * s, -CORONA + 0.012)),
        )
        brass.append(tube([head, foot], 0.0052, 8))
        for share in (0.05, 0.5, 0.95):
            # A turned knop on each rod.
            knop = lathe(
                [
                    (0.0055, -0.014),
                    (0.009, -0.0105),
                    (0.0065, -0.006),
                    (0.0125, 0.0),
                    (0.0065, 0.006),
                    (0.009, 0.0105),
                    (0.0055, 0.014),
                ],
                10,
            )
            way = Vector((0.0, 0.0, 1.0)).rotation_difference(foot - head).to_matrix().to_4x4()
            brass.append(move(knop, matrix=Matrix.Translation(head.lerp(foot, share)) @ way))
    # The corona: a moulded hoop, its face set with bosses, a beaded edge under it.
    hoop = [
        (0.405, 0.014),
        (0.418, 0.014),
        (0.423, 0.0105),
        (0.4205, 0.0065),
        (0.4225, 0.003),
        (0.4225, -0.0155),
        (0.4205, -0.019),
        (0.4245, -0.0235),
        (0.4215, -0.0275),
        (0.411, -0.0285),
        (0.405, -0.0265),
        (0.405, 0.014),
    ]
    brass.append(move(lathe(hoop, 60), (0.0, 0.0, -CORONA)))
    for k in range(36):
        a = 2 * math.pi * k / 36
        stud = lathe([(0.0068, 0.0), (0.0052, 0.003), (0.0, 0.0046)], 8, "X")
        brass.append(
            move(
                stud,
                matrix=Matrix.Translation((0.0, 0.0, -CORONA - 0.006))
                @ Matrix.Rotation(a, 4, "Z")
                @ Matrix.Translation((0.422, 0.0, 0.0)),
            )
        )
    for k in range(6):
        angle = 2 * math.pi * k / 6
        c, s = math.cos(angle), math.sin(angle)
        arm = spline(
            [
                (0.42 * c, 0.42 * s, -CORONA - 0.006),
                (0.444 * c, 0.444 * s, -CORONA - 0.036),
                (0.474 * c, 0.474 * s, -CORONA - 0.046),
                (0.497 * c, 0.497 * s, -CORONA - 0.029),
                (0.5 * c, 0.5 * s, -CORONA - 0.008),
            ],
            4,
        )
        brass.append(swept(arm, [0.0075 - 0.0028 * j / len(arm) for j in range(len(arm))], 8))
        cup = [
            (0.0, 0.0),
            (0.005, 0.0),
            (0.0065, 0.0035),
            (0.0055, 0.006),
            (0.0175, 0.0095),
            (0.0205, 0.0135),
            (0.0195, 0.016),
            (0.0125, 0.0175),
            (0.0, 0.018),
        ]
        brass.append(move(lathe(cup, 18), (0.5 * c, 0.5 * s, -CORONA - 0.012)))
        opal.append(tulip((0.5 * c, 0.5 * s, -CORONA + 0.003)))
        glass.append(move(drop(0.07, 0.0115), (0.474 * c, 0.474 * s, -CORONA - 0.051)))
        # A chain of cut beads slung from arm to arm.
        after = angle + 2 * math.pi / 6
        for bead in range(1, 12):
            share = bead / 12
            a = angle + (after - angle) * share
            sag = -CORONA - 0.034 - 0.062 * math.sin(math.pi * share)
            r = 0.424 + 0.02 * abs(math.cos(math.pi * share))
            glass.append(
                move(
                    lathe([(0.0, -0.0075), (0.0068, 0.0), (0.0, 0.0075)], 6),
                    (r * math.cos(a), r * math.sin(a), sag),
                )
            )
        middle = (angle + after) / 2
        glass.append(
            move(
                drop(0.062, 0.0105),
                (0.424 * math.cos(middle), 0.424 * math.sin(middle), -CORONA - 0.103),
            )
        )
    for k in range(30):
        a = 2 * math.pi * (k + 0.5) / 30
        glass.append(
            move(
                drop(0.052 + 0.016 * (k % 2), 0.0092),
                (0.409 * math.cos(a), 0.409 * math.sin(a), -CORONA - 0.0265),
            )
        )
    for k in range(3):
        # Three stays under the globe to the finial, beaded.
        angle = 2 * math.pi * k / 3 + math.pi / 6
        c, s = math.cos(angle), math.sin(angle)
        stay = spline(
            [
                (0.406 * c, 0.406 * s, -CORONA - 0.022),
                (0.27 * c, 0.27 * s, -CORONA - 0.115),
                (0.12 * c, 0.12 * s, -CORONA - 0.142),
                (0.018 * c, 0.018 * s, -CORONA - 0.128),
            ],
            5,
        )
        brass.append(tube(stay, 0.0038, 6))
        for index in range(2, len(stay) - 1, 2):
            glass.append(move(drop(0.036, 0.008), stay[index] - Vector((0.0, 0.0, 0.002))))
    finial = [
        (0.0, 0.0),
        (0.015, -0.003),
        (0.0245, -0.0125),
        (0.021, -0.024),
        (0.011, -0.03),
        (0.014, -0.036),
        (0.0265, -0.049),
        (0.028, -0.062),
        (0.0195, -0.077),
        (0.009, -0.086),
        (0.0125, -0.093),
        (0.009, -0.1),
        (0.0, -0.104),
    ]
    brass.append(move(lathe(finial, 20), (0.0, 0.0, -CORONA - 0.112)))
    glass.append(move(drop(0.034, 0.01), (0.0, 0.0, -0.4055)))
    mesh(owner, "Brass", join(*brass), 45.0)
    mesh(owner, "Opal", join(*opal), 60.0)
    mesh(owner, "Glass", join(*glass), 20.0)
    return owner


def dome(at):
    owner = part("dome", at)
    radius = 1.5
    # The rim round the glass, the well's side and the coaming moulded down round it.
    rim = [
        (radius - 0.06, 0.0),
        (radius - 0.06, -0.03),
        (radius - 0.052, -0.037),
        (radius - 0.02, -0.04),
        (radius - 0.012, -0.048),
        (radius + 0.02, -0.05),
        (radius + 0.035, -0.058),
        (radius + 0.045, -0.071),
        (radius + 0.06, -0.076),
        (radius + 0.12, -0.077),
        (radius + 0.132, -0.084),
        (radius + 0.142, -0.094),
        (radius + 0.16, -0.1),
        (radius + 0.245, -0.1),
        (radius + 0.262, -0.095),
        (radius + 0.27, -0.083),
        (radius + 0.282, -0.071),
        (radius + 0.3, -0.064),
        (radius + 0.33, -0.058),
        (radius + 0.352, -0.043),
        (radius + 0.366, -0.024),
        (radius + 0.385, -0.014),
        (radius + 0.42, -0.01),
        (radius + 0.42, 0.0),
        (radius - 0.06, 0.0),
    ]
    white = [lathe(rim, 72)]
    for k in range(72):
        turn_ = Matrix.Rotation(2 * math.pi * k / 72, 4, "Z")
        white.append(
            move(
                slab(radius + 0.067, radius + 0.112, -0.032, 0.032, -0.088, -0.074, 0.0),
                matrix=turn_,
            )
        )
        if k % 2 == 0:
            husk = [
                (radius + 0.158, 0.0, -0.093),
                (radius + 0.202, 0.0, -0.098),
                (radius + 0.246, 0.0, -0.093),
            ]
            white.append(
                move(leaf(husk, [0.012, 0.032, 0.005], (0.0, 0.0, -1.0), 0.004), matrix=turn_)
            )
    # Panes dished up between the ribs, so the light breaks across them.
    glass, iron = [], []
    rings, ribs = (0.0, 0.18, 0.55, 0.98, 1.46), 16
    for inner, outer in zip(rings, rings[1:]):
        for k in range(ribs):
            a0, a1 = 2 * math.pi * k / ribs, 2 * math.pi * (k + 1) / ribs
            grid = []
            for i in range(4):
                r = inner + (outer - inner) * i / 3
                grid.append(
                    [
                        (
                            r * math.cos(a0 + (a1 - a0) * j / 3),
                            r * math.sin(a0 + (a1 - a0) * j / 3),
                            -0.02 + 0.012 * math.sin(math.pi * i / 3) * math.sin(math.pi * j / 3),
                        )
                        for j in range(4)
                    ]
                )
            glass.append(
                faced(
                    loft(grid, first=False, last=False, closed=False), lambda face: (0.0, 0.0, -1.0)
                )
            )
    for k in range(ribs):
        a = 2 * math.pi * k / ribs
        c, s = math.cos(a), math.sin(a)
        rib = [
            (0.14 * c, 0.14 * s, -0.034),
            (0.98 * c, 0.98 * s, -0.036),
            (1.46 * c, 1.46 * s, -0.036),
        ]
        iron.append(swept(rib, [0.0095, 0.0135, 0.0165], 8, 1.0))
        # Leaded tracery in the outer panes: an arch from rib to rib, a lozenge in the ring within.
        a1 = a + math.pi / ribs
        arch = []
        for j in range(9):
            share = j / 8
            t = a + 2 * math.pi / ribs * share
            r = 1.02 + 0.33 * math.sin(math.pi * share) ** 0.7
            arch.append((r * math.cos(t), r * math.sin(t), -0.026))
        iron.append(tube(arch, 0.0055, 5))
        kite = [(0.58, a1), (0.765, a + 0.05), (0.95, a1), (0.765, a + 2 * math.pi / ribs - 0.05)]
        iron.append(
            tube(
                [(r * math.cos(t), r * math.sin(t), -0.026) for r, t in kite],
                0.0048,
                5,
                closed=True,
            )
        )
    for r, thick in ((0.18, 0.0105), (0.55, 0.0105), (0.98, 0.012)):
        iron.append(
            tube(
                [
                    (r * math.cos(a), r * math.sin(a), -0.034)
                    for a in (2 * math.pi * j / 56 for j in range(56))
                ],
                thick,
                7,
                closed=True,
            )
        )
    iron.append(
        lathe(
            [
                (0.0, -0.03),
                (0.17, -0.03),
                (0.166, -0.042),
                (0.15, -0.046),
                (0.135, -0.041),
                (0.11, -0.045),
                (0.07, -0.058),
                (0.045, -0.062),
                (0.03, -0.074),
                (0.014, -0.08),
                (0.0, -0.081),
            ],
            36,
        )
    )
    mesh(owner, "White", join(*white), 40.0)
    mesh(owner, "Glass", join(*glass), 60.0)
    mesh(owner, "Iron", join(*iron), 45.0)
    return owner


clear()
stage()
places = (
    (pilaster_base, (-0.5, 0.0, 0.0)),
    (pilaster_shaft, (-0.5, 0.0, 0.15)),
    (capital, (-0.5, 0.0, 2.6)),
    (sconce, (0.2, 0.0, 1.7)),
    (wall_mirror, (1.0, 0.0, 1.55)),
    (bookcase, (2.3, 0.0, 0.0)),
    (wall_clock, (3.3, 0.0, 1.8)),
    (clock_panel, (4.5, 0.0, 0.0)),
    (sideboard, (6.5, 0.0, 0.0)),
    (serving_hatch, (8.2, 0.0, 1.3)),
    (notice_board, (3.3, 0.0, 1.3)),
    (hanging_basket, (1.0, -1.2, 2.6)),
    (chandelier, (3.0, -1.4, 2.6)),
    (dome, (6.0, -2.5, 2.6)),
)
for make, place in places:
    make(place)
print(triangles())
if bpy.app.background:
    save("public")
