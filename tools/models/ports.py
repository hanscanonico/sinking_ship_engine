"""Her portholes and deckhouse windows, built in Blender: exec this file in the live Blender (it reads
kit.py beside it), or run it headless, and it writes art/models/ports/ports.blend, which
tools/export_assets.py exports as assets/models/ports.glb. Carried over from the Unity repo and made
again here (ADR 0328).

    blender -b --factory-startup -P tools/models/ports.py

Fittings on a wall or on her shell where her data has a porthole or a window (`port_fittings`): no
hole is cut for them, and their glass is a dark pane. Each part's pivot is the middle of its glass on
the face it stands on; it stands out toward -Y.

  porthole_outer  what shows on her side: a moulded brass rim bolted round a glass GLASS across, and
                  the rigol over it that turns the water running down her plating.
  porthole_inner  what shows in a cabin: the brass frame bolted to her side, the glazed ring hinged in
                  it and held by two swing bolts with wing nuts, and the brass deadlight hooked up over
                  it, dished and ringed and with no flat face to mirror a lamp.
  window_frame    a deckhouse window WIDE by HIGH: a moulded brass frame with rounded corners, bolted
                  on, round its pane. The same part on both faces of the wall.

And each pane broken, as the sinking breaks it: a part set over its fitting at the same place, shown
once the pane gives way: the dark of the bore over the pane, and jagged shards of glass left standing
round its rim.

  porthole_inner_broken  over porthole_inner's glazed ring.
  porthole_outer_broken  over porthole_outer's glass.
  window_broken          over window_frame's pane, inside its frame.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    bolt,
    box,
    clear,
    cylinder,
    join,
    lathe,
    loft,
    mesh,
    moulded,
    move,
    part,
    prism,
    rounded,
    save,
    spline,
    stage,
    triangles,
    tube,
)

GLASS = 0.32
WIDE, HIGH = 0.55, 0.60


def ring(profile, segments=36):
    """A profile turned about -Y into a ring: closed on itself."""
    return lathe([*profile, profile[0]], segments, "-Y")


def round_the(count, radius, start, make):
    """As many of a thing, each set round a circle on the wall."""
    placed = []
    for step in range(count):
        angle = math.radians(start + 360 / count * step)
        placed.append(move(make(), (radius * math.cos(angle), 0.0, radius * math.sin(angle))))
    return placed


def porthole_outer(at):
    owner = part("porthole_outer", at)
    rim = ring(
        [
            (0.158, 0.0),
            (0.158, 0.0055),
            (0.1615, 0.0115),
            (0.1675, 0.0145),
            (0.1735, 0.0135),
            (0.178, 0.0105),
            (0.198, 0.0095),
            (0.2035, 0.007),
            (0.206, 0.0025),
            (0.206, 0.0),
        ]
    )
    bolts = round_the(8, 0.1885, 22.5, lambda: bolt((0.0, -0.0095, 0.0), 0.0145, "-Y", 0.005))
    mesh(owner, "Brass", join(rim, *bolts), 45.0)
    mesh(owner, "Dark", lathe([(0.0, 0.004), (0.160, 0.004)], 36, "-Y"))
    # The rigol: a half-round lipped up at its front, its ends turned out to throw the drip clear.
    rows = []
    for step in range(23):
        share = step / 22
        angle = math.radians(14 + 152 * share)
        flare = 0.012 * max(0.0, abs(2 * share - 1) - 0.86) / 0.14
        row = []
        for out, up in (
            (0.0, 0.0),
            (-0.0125, 0.001),
            (-0.0155, 0.0055),
            (-0.0145, 0.0095),
            (-0.0115, 0.0085),
            (-0.0095, 0.005),
            (0.0, 0.0085),
        ):
            reach = 0.2325 + flare + up
            row.append((reach * math.cos(angle), out, reach * math.sin(angle)))
        rows.append(row)
    mesh(owner, "Iron", loft(rows), 45.0)
    return owner


def swing_bolt():
    """A swing bolt lying out along +X in its lugs, its wing nut run down on the ring's ear."""
    lug = [(0.176, -0.011), (0.226, -0.0095), (0.234, 0.0), (0.226, 0.0095), (0.176, 0.011)]
    bits = [move(prism(lug, 0.014, "-Y", 0.002, 1), (0.0, -0.023, 0.0))]
    bits.append(move(cylinder(0.006, 0.05, 8, "-Y", 0.001), (0.198, -0.014, 0.0)))
    nut = [(0.0115, 0.0), (0.0115, 0.004), (0.0085, 0.0085), (0.0075, 0.0135), (0.0, 0.0145)]
    bits.append(move(lathe(nut, 10, "-Y"), (0.198, -0.044, 0.0)))
    for side in (-1, 1):
        wing = [
            (0.004, 0.002),
            (0.012, 0.003),
            (0.0225, 0.0115),
            (0.0235, 0.0185),
            (0.0175, 0.0205),
            (0.0095, 0.0145),
            (0.004, 0.011),
        ]
        flat = prism([(side * a, b) for a, b in wing], 0.0045, "X", 0.0012, 1)
        # Prism along X lies in (-Z, Y): the wings stand up and down, out from the wall.
        bits.append(
            move(
                flat,
                matrix=Matrix.Translation((0.198, -0.044, 0.0)) @ Matrix.Rotation(math.pi, 4, "Z"),
            )
        )
    return join(*bits)


def porthole_inner(at):
    owner = part("porthole_inner", at)
    frame = [
        (0.166, 0.0),
        (0.166, 0.016),
        (0.188, 0.0165),
        (0.193, 0.0195),
        (0.1985, 0.0205),
        (0.204, 0.0185),
        (0.208, 0.0145),
        (0.2275, 0.0135),
        (0.2335, 0.01),
        (0.236, 0.004),
        (0.236, 0.0),
    ]
    brass = [ring(frame, 36)]
    brass += round_the(6, 0.2175, 0.0, lambda: bolt((0.0, -0.0135, 0.0), 0.016, "-Y", 0.006))
    # The glazed ring that swings in the frame.
    swung = [
        (0.150, 0.016),
        (0.150, 0.0335),
        (0.1535, 0.0395),
        (0.159, 0.0425),
        (0.1655, 0.0415),
        (0.17, 0.0375),
        (0.1795, 0.0365),
        (0.1845, 0.0335),
        (0.186, 0.028),
        (0.186, 0.016),
    ]
    brass.append(ring(swung, 36))
    # Its hinge, to the left: two knuckles on the frame, one on the ring, a pin through them.
    pin = [
        (0.0, -0.058),
        (0.0065, -0.0565),
        (0.0085, -0.053),
        (0.0055, -0.05),
        (0.0055, 0.05),
        (0.0085, 0.053),
        (0.0065, 0.0565),
        (0.0, 0.058),
    ]
    brass.append(move(lathe(pin, 10), (-0.212, -0.034, 0.0)))
    for z in (-0.036, 0.036):
        brass.append(move(cylinder(0.0115, 0.024, 12, "Z", 0.0015, -0.012), (-0.212, -0.034, z)))
        brass.append(box((0.021, 0.026, 0.024), (-0.212, -0.0225, z), 0.002, 1))
    brass.append(move(cylinder(0.0115, 0.042, 12, "Z", 0.0015, -0.021), (-0.212, -0.034, 0.0)))
    brass.append(box((0.04, 0.0125, 0.038), (-0.194, -0.0305, 0.0), 0.002, 1))
    # Two swing bolts to the right.
    for angle in (38, -38):
        brass.append(move(swing_bolt(), matrix=Matrix.Rotation(math.radians(-angle), 4, "Y")))
    mesh(owner, "Dark", lathe([(0.0, 0.030), (0.151, 0.030)], 36, "-Y"))

    # The deadlight, swung up on its hinge over the port and hooked there: a cast disc, a bead round
    # its rim, a ring half way in and a boss in its middle where the dog bears when it is closed.
    # No flat face on it: a flat one mirrored one bright texel of the room's probe (#278).
    lid = [
        (0.0, 0.0),
        (0.174, 0.0),
        (0.1785, 0.003),
        (0.180, 0.008),
        (0.1775, 0.0135),
        (0.171, 0.0155),
        (0.1645, 0.0135),
        (0.158, 0.0128),
        (0.122, 0.0185),
        (0.112, 0.0225),
        (0.101, 0.0232),
        (0.0915, 0.0212),
    ]
    lid += [
        (0.064, 0.0238),
        (0.04, 0.0255),
        (0.0335, 0.0295),
        (0.0265, 0.036),
        (0.0155, 0.0398),
        (0.0, 0.041),
    ]
    brass.append(move(lathe(lid, 36, "-Y"), (0.0, -0.030, 0.418)))
    brass.append(box((0.07, 0.03, 0.026), (0.0, -0.018, 0.236), 0.003, 1))
    for x in (-0.026, 0.026):
        brass.append(move(cylinder(0.0105, 0.024, 12, "X", 0.0015, -0.012), (x, -0.034, 0.238)))
    pin = [
        (0.0, -0.047),
        (0.0075, -0.045),
        (0.0075, -0.041),
        (0.0055, -0.039),
        (0.0055, 0.039),
        (0.0075, 0.041),
        (0.0075, 0.045),
        (0.0, 0.047),
    ]
    brass.append(move(lathe(pin, 10, "X"), (0.0, -0.034, 0.238)))
    hook = spline(
        [
            (0.0, -0.004, 0.650),
            (0.0, -0.034, 0.654),
            (0.0, -0.057, 0.643),
            (0.0, -0.0585, 0.618),
            (0.0, -0.053, 0.600),
        ],
        4,
    )
    brass.append(tube(hook, 0.005, 8))
    brass.append(
        move(
            lathe(
                [(0.0, 0.0), (0.016, 0.0), (0.0165, 0.002), (0.012, 0.005), (0.006, 0.0065)],
                14,
                "-Y",
            ),
            (0.0, 0.0, 0.650),
        )
    )
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def window_frame(at):
    owner = part("window_frame", at)
    half_w, half_h, border = WIDE / 2, HIGH / 2, 0.055
    # From its edge on the wall in to the glass: a flange, a step, the bead that holds the pane.
    profile = (
        (0.0, 0.0),
        (0.0, 0.0065),
        (0.0025, 0.0095),
        (0.031, 0.0105),
        (0.0345, 0.013),
        (0.0385, 0.0185),
        (0.0435, 0.0205),
        (0.0485, 0.0185),
        (0.0525, 0.0135),
        (border, 0.0075),
        (border, 0.003),
    )
    frame = moulded(
        -half_w - border,
        half_w + border,
        -half_h - border,
        half_h + border,
        profile,
        radius=0.125,
        steps=8,
    )
    brass = [frame]
    edge = rounded(-half_w - 0.037, -half_h - 0.037, half_w + 0.037, half_h + 0.037, 0.105, 2)
    for index, (x, z) in enumerate(edge):
        after = edge[(index + 1) % len(edge)]
        span = math.hypot(after[0] - x, after[1] - z)
        count = max(1, round(span / 0.16))
        for step in range(count):
            spot = (x + (after[0] - x) * step / count, -0.0098, z + (after[1] - z) * step / count)
            head = lathe([(0.0068, 0.0), (0.0062, 0.0022), (0.0035, 0.0036), (0.0, 0.004)], 8, "-Y")
            brass.append(move(head, spot))
    mesh(owner, "Brass", join(*brass), 45.0)
    inner = rounded(-half_w, -half_h, half_w, half_h, 0.07, 8)
    mesh(owner, "Dark", move(prism(inner, 0.002, "-Y"), (0.0, -0.005, 0.0)))
    return owner


# A broken pane: how many shards stand round its rim, and how far in toward its middle each reaches,
# as a share of the way, at least and at most; how thick a shard is.
SHARDS = 13
REACH = (0.07, 0.42)
SHARD_THICK = 0.004


def spread(index, scale):
    """A share 0..1 for a shard, the same every time: so many golden turns along."""
    return math.fmod(index * 0.618034 * scale + 0.13 * scale, 1.0)


def shard(points, depth):
    """A shard of glass: its outline of (x, z) points drawn out SHARD_THICK about a depth toward -Y,
    its broken edge catching the light."""
    return move(prism(points, SHARD_THICK, "-Y", 0.0008, 1), (0.0, -depth, 0.0))


def round_broken(name, at, radius, depth):
    """A round pane broken at a depth over its glass: the bore's dark, and shards round its rim."""
    owner = part(name, at)
    mesh(owner, "Bore", lathe([(0.0, depth), (radius, depth)], 36, "-Y"))
    shards = []

    def on(angle, out):
        return (out * math.cos(angle), out * math.sin(angle))

    for index in range(SHARDS):
        middle = 2 * math.pi * (index + 0.5 * (spread(index, 4.0) - 0.5)) / SHARDS
        width = math.pi / SHARDS * (0.62 + 0.5 * spread(index, 3.0))
        reach = REACH[0] + (REACH[1] - REACH[0]) * spread(index, 1.0) ** 1.6
        tip = middle + width * 1.1 * (spread(index, 2.0) - 0.5)
        rim = [on(middle - width + 2 * width * k / 4, radius) for k in range(5)]
        left = on(middle - width * 0.62, radius * (1.0 - reach * (0.25 + 0.3 * spread(index, 5.0))))
        right = on(middle + width * 0.55, radius * (1.0 - reach * (0.3 + 0.3 * spread(index, 7.0))))
        shards.append(shard([*rim, right, on(tip, radius * (1.0 - reach)), left], depth + 0.002))
    mesh(owner, "Shard", join(*shards), 30.0)
    return owner


def window_broken(at):
    """window_frame's pane broken: the bore's dark inside its frame, shards along its edges and in its
    corners."""
    owner = part("window_broken", at)
    half_w, half_h = WIDE / 2, HIGH / 2
    inner = rounded(-half_w, -half_h, half_w, half_h, 0.07, 8)
    mesh(owner, "Bore", move(prism(inner, 0.001, "-Y"), (0.0, -0.0065, 0.0)))
    shards = []
    for index in range(SHARDS + 5):
        edge = index % 4
        along = -0.85 + 1.7 * spread(index, 1.0)
        reach = REACH[0] + (REACH[1] - REACH[0]) * spread(index, 2.0) ** 1.4
        width = 0.10 + 0.13 * spread(index, 3.0)
        lean = (spread(index, 5.0) - 0.5) * width
        # Along the bottom edge, then turned to whichever edge it stands on.
        span, deep = (half_w, half_h) if edge < 2 else (half_h, half_w)
        points = [
            (along - width, 0.0),
            (along + width, 0.0),
            (along + width * 0.55 + lean, reach * 0.42),
            (along + lean, reach),
            (along - width * 0.6 + lean * 0.5, reach * 0.36),
        ]
        outline = []
        for a, b in points:
            x, inward = a * span, b * deep
            if edge == 0:
                outline.append((x, -half_h + inward))
            elif edge == 1:
                outline.append((-x, half_h - inward))
            elif edge == 2:
                outline.append((-half_w + inward, -x))
            else:
                outline.append((half_w - inward, x))
        # Kept inside the frame's rounded corners.
        outline = [
            (
                max(-half_w + 0.004, min(half_w - 0.004, x)),
                max(-half_h + 0.004, min(half_h - 0.004, z)),
            )
            for x, z in outline
        ]
        shards.append(shard(outline, 0.008 + 0.0006 * (index % 5)))
    mesh(owner, "Shard", join(*shards), 30.0)
    return owner


clear()
stage()
for index, make in enumerate((porthole_outer, porthole_inner, window_frame)):
    make((index * 1.0, 0.0, 1.2))
round_broken("porthole_outer_broken", (0.0, 0.0, 0.5), 0.160, 0.005)
round_broken("porthole_inner_broken", (1.0, 0.0, 0.5), 0.151, 0.031)
window_broken((2.0, 0.0, 0.5))
print(triangles())
if bpy.app.background:
    save("ports")
