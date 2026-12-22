"""Her doors, built in Blender: exec this file in the live Blender (it reads kit.py beside it), or run
it headless, and it writes art/models/doors/doors.blend, which tools/export_assets.py exports as
assets/models/doors.glb. Carried over from the Unity repo and made again here (ADR 0328).

    blender -b --factory-startup -P tools/models/doors.py

Every part is modelled for a doorway 1.1 m wide and 2.1 m high, the size nearly all of her data's are,
and the game fits it to the doorway it finds (`door_fittings`): a leaf is scaled a little, a frame is
laid from short pieces, a sill and a lining are drawn out. A part that stands on a wall has the wall's
face as Y = 0 and stands out toward -Y.

Steel, for a doorway to the open deck or in her working spaces:
  steel_leaf          a weathertight door: a plate with dished panels, a stiffening frame inside, six
                      dogs, a fixed light, hinge straps. Pivot: its hinge pin at the sill, PIN_OUT
                      proud of the wall and PIN_ASIDE outside the jamb.
  steel_hinge         the bracket on the frame that carries a hinge pin. Pivot: the pin.
  steel_frame_corner  the frame round an upper corner, rounded: a flat bar on the wall and a lip
                      standing at the doorway's edge. Pivot: the doorway's corner.
  steel_frame_bar     BAR of the frame's straight run, with one rivet. Pivot: the edge.
  steel_sill          a metre of threshold bar. Pivot: its end, on the wall's face.
  wt_leaf             a watertight door's sliding leaf: a plate stiffened on both faces, a rack along
                      its foot. Pivot: the foot of its leading edge, the middle of its thickness; it
                      runs back toward +X.
Wood, for a doorway between rooms people live in:
  wood_leaf           a six-panelled door, its panels fielded in ovolo mouldings, with brass knobs, a
                      finger plate and hinges. Pivot: its hinge pin at the sill, WOOD_PIN_OUT proud of
                      the wall, at the jamb.
  wood_frame_bar      a metre of moulded casing. Pivot: the doorway's edge on the wall.
  wood_frame_block    the turned block where two casings meet. Pivot: the doorway's corner.
  wood_lining         a metre square of the board that lines the doorway through the wall, its stop
                      down its middle.
  wood_sill           a metre of reeded brass threshold.
  wood_transom        a metre square of the panelled board that fills a doorway over its door.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else KIT_DIR  # noqa: F821
sys.path.insert(0, HERE)
from kit import (  # noqa: E402
    band,
    box,
    clear,
    cylinder,
    fielded,
    hexagon,
    join,
    lathe,
    mesh,
    moulded,
    move,
    part,
    prism,
    rivet,
    rounded,
    save,
    slab,
    stage,
    timber,
    triangles,
    tube,
)

WIDE, HIGH = 1.1, 2.1
PIN_OUT, PIN_ASIDE = 0.085, 0.045
BAR = 0.15
CORNER = 0.26
BAND, LIP, PROUD = 0.06, 0.008, 0.04
WOOD_PIN_OUT = 0.012
CASING = 0.075


def dog(x, z, angle_deg, face, inner):
    """A dog: a boss on the leaf, a lever to work it by on one face and the arm that bears on the
    frame on the other."""
    boss = lathe(
        [(0.0, 0.0), (0.03, 0.0), (0.03, 0.004), (0.024, 0.0085), (0.022, 0.012), (0.0, 0.012)],
        14,
        "-Y",
    )
    bits = [move(boss, (0.0, face, 0.0))]
    # The lever: an eye round the spindle, tapering to a grip that turns out to the hand.
    outline = [(-0.02, -0.016), (0.0, -0.0235), (0.03, -0.017), (0.115, -0.0095), (0.148, -0.011)]
    outline += [(0.155, 0.0)] + [(a, -b) for a, b in reversed(outline)] + [(-0.026, 0.0)]
    lever = prism(outline, 0.014, "-Y", 0.004, 1)
    bits.append(move(lever, (0.0, face - 0.019, 0.0)))
    bits.append(move(hexagon(0.022, 0.008, "-Y"), (0.0, face - 0.0255, 0.0)))
    bits.append(move(cylinder(0.0065, 0.006, 8, "-Y", 0.0015), (0.0, face - 0.0325, 0.0)))
    bits.append(move(cylinder(0.011, inner - face, 8, "Y"), (0.0, face, 0.0)))
    bits.append(box((0.085, 0.012, 0.03), (-0.03, inner + 0.006, 0.0), 0.004, 1))
    turned_to = Matrix.Translation((x, 0.0, z)) @ Matrix.Rotation(math.radians(angle_deg), 4, "Y")
    return move(join(*bits), matrix=turned_to)


def steel_leaf(at):
    owner = part("steel_leaf", at)
    jamb = PIN_ASIDE
    face, back, inner = 0.015, 0.023, 0.045
    outline = rounded(jamb - 0.025, 0.012, jamb + WIDE + 0.025, HIGH + 0.025, 0.11, 8)
    white = [move(prism(outline, back - face, "-Y", 0.0025, 1), (0.0, (face + back) / 2, 0.0))]
    white.append(
        band(
            rounded(jamb + 0.03, 0.067, jamb + WIDE - 0.03, HIGH - 0.03, 0.07),
            rounded(jamb - 0.01, 0.027, jamb + WIDE + 0.01, HIGH + 0.01, 0.095),
            back,
            inner,
            closed=True,
        )
    )
    # Panels pressed in the plate: a swage round each, its field dished back.
    swage = (
        (0.0, 0.0),
        (0.006, 0.006),
        (0.014, 0.0085),
        (0.024, 0.0075),
        (0.04, 0.0025),
        (0.05, 0.0018),
    )
    middle = jamb + WIDE / 2
    for z0, z1 in ((0.17, 0.89), (1.05, 1.94)):
        for y, side in ((face, -1), (back, 1)):
            white.append(
                moulded(middle - 0.43, middle + 0.43, z0, z1, swage, y, side, 0.075, 5, True)
            )
    edge = rounded(jamb + 0.005, 0.042, jamb + WIDE - 0.005, HIGH - 0.005, 0.085, 3)
    for index, (x, z) in enumerate(edge):
        after = edge[(index + 1) % len(edge)]
        span = math.hypot(after[0] - x, after[1] - z)
        count = max(1, round(span / 0.13))
        for step in range(count):
            share = step / count
            spot = (x + (after[0] - x) * share, face, z + (after[1] - z) * share)
            white.append(rivet(spot, 0.0075))
    mesh(owner, "White", join(*white))

    iron = []
    latch, hinge = jamb + WIDE - 0.035, jamb + 0.06
    for z in (0.42, 1.05, 1.68):
        iron.append(dog(latch, z, 135, face, inner))
    for z in (0.72, 1.38):
        iron.append(dog(hinge, z, 45, face, inner))
    iron.append(dog(middle + 0.2, HIGH - 0.03, 45, face, inner))
    # A bow handle on each face, on its palms.
    grip_x = jamb + WIDE - 0.2
    for y, side in ((face, -1), (back, 1)):
        out = y + side * 0.044
        grip = [(y, 1.215), (y + side * 0.03, 1.217), (out - side * 0.004, 1.226), (out, 1.245)]
        grip += [(a, 2.58 - b) for a, b in reversed(grip)]
        iron.append(tube([(grip_x, a, b) for a, b in grip], 0.0082, 8))
        for z in (1.215, 1.365):
            iron.append(
                move(cylinder(0.017, 0.004, 10, "-Y" if side < 0 else "Y", 0.0015), (grip_x, y, z))
            )
    for z in (0.38, 1.72):
        iron.append(move(cylinder(0.017, 0.11, 12, "Z", 0.002, -0.055), (0.0, 0.0, z)))
        # A strap forged to a spade at its end.
        strap = [
            (0.01, -0.0275),
            (0.29, -0.0225),
            (0.325, -0.031),
            (0.36, 0.0),
            (0.325, 0.031),
            (0.29, 0.0225),
            (0.01, 0.0275),
        ]
        iron.append(move(prism(strap, 0.008, "-Y", 0.002, 1), (0.0, face - 0.004, z)))
        iron.append(box((0.024, 0.026, 0.055), (0.012, 0.006, z), 0.003, 1))
        for along in (0.10, 0.20, 0.32):
            iron.append(rivet((along, face - 0.008, z), 0.008))
    mesh(owner, "Iron", join(*iron))

    # The fixed light in its upper panel: a brass rim bolted over a thick glass.
    light = Vector((middle, face - 0.0018, 1.50))
    rim = [
        (0.086, 0.004),
        (0.09, 0.012),
        (0.098, 0.0165),
        (0.106, 0.0165),
        (0.112, 0.0125),
        (0.126, 0.0115),
        (0.131, 0.008),
        (0.131, 0.0),
    ]
    bolts = []
    for step in range(6):
        angle = math.radians(30 + 60 * step)
        spot = (0.1195 * math.cos(angle), -0.0115, 0.1195 * math.sin(angle))
        bolts.append(move(hexagon(0.013, 0.0065, "-Y", 0.0, 0.0015), spot))
    mesh(owner, "Brass", move(join(lathe(rim, 32, "-Y"), *bolts), light))
    mesh(owner, "Dark", move(lathe([(0.0, 0.006), (0.09, 0.006)], 32, "-Y"), light))
    return owner


def steel_hinge(at):
    owner = part("steel_hinge", at)
    iron = []
    for z in (-0.071, 0.071):
        iron.append(move(cylinder(0.017, 0.03, 12, "Z", 0.002, -0.015), (0.0, 0.0, z)))
        # Its arm, webbed down to the plate.
        web = [(0.008, -0.011), (PIN_OUT - 0.012, -0.018), (PIN_OUT - 0.012, 0.018), (0.008, 0.011)]
        iron.append(
            move(
                prism([(z_, y) for y, z_ in web], 0.028, "X", 0.0025, 1),
                matrix=Matrix.Translation((0.0, 0.0, z)) @ Matrix.Scale(-1.0, 4, (0, 0, 1)),
            )
        )
    iron.append(box((0.07, 0.008, 0.2), (0.0, PIN_OUT - 0.012, 0.0), 0.003, 1))
    for x in (-0.022, 0.022):
        for z in (-0.036, 0.036):
            iron.append(rivet((x, PIN_OUT - 0.016, z), 0.006))
    iron.append(
        move(
            lathe([(0.012, 0.0), (0.012, 0.003), (0.008, 0.007), (0.0, 0.009)], 10, "Z"),
            (0.0, 0.0, 0.086),
        )
    )
    mesh(owner, "Iron", join(*iron))
    return owner


def corner_lines(radius, tail, offset, steps=8):
    """The line round an upper corner, offset outward: up the jamb, round, along the head."""
    line = [(-offset, -tail)]
    for step in range(steps + 1):
        angle = math.radians(180 - 90 * step / steps)
        reach = radius + offset
        line.append((radius + reach * math.cos(angle), -radius + reach * math.sin(angle)))
    line.append((tail, offset))
    return line


def steel_frame_corner(at):
    owner = part("steel_frame_corner", at)
    radius = 0.11
    inner = corner_lines(radius, CORNER, 0.0)
    plate = band(inner, corner_lines(radius, CORNER, BAND), 0.0, -0.008)
    lip = band(inner, corner_lines(radius, CORNER, LIP), -0.008, -PROUD)
    rivets = [rivet((-0.034, -0.008, -0.185)), rivet((0.185, -0.008, 0.034))]
    for angle in (180, 135, 90):
        turn = math.radians(angle)
        reach = radius + 0.034
        rivets.append(
            rivet((radius + reach * math.cos(turn), -0.008, -radius + reach * math.sin(turn)))
        )
    mesh(owner, "White", join(plate, lip, *rivets))
    return owner


def steel_frame_bar(at):
    owner = part("steel_frame_bar", at)
    # One rolled section: its toe eased, a fillet where the lip stands off the bar.
    section = [
        (0.0, 0.0),
        (0.0, -PROUD),
        (-LIP, -PROUD),
        (-LIP, -0.012),
        (-LIP - 0.004, -0.008),
        (-BAND + 0.002, -0.008),
        (-BAND, -0.006),
        (-BAND, 0.0),
    ]
    bar = move(prism(section, BAR, "Z"), (0.0, 0.0, BAR / 2))
    mesh(owner, "White", join(bar, rivet((-0.034, -0.008, BAR / 2))), 40.0)
    return owner


def steel_sill(at):
    owner = part("steel_sill", at)
    section = [
        (0.0, 0.03),
        (0.0, -0.05),
        (-0.003, -0.05),
        (-0.0105, -0.045),
        (-0.014, -0.036),
        (-0.014, 0.024),
        (-0.012, 0.03),
    ]
    mesh(owner, "Iron", move(prism(section, 1.0, "X"), (0.5, 0.0, 0.0)), 40.0)
    return owner


def wt_leaf(at):
    owner = part("wt_leaf", at)
    long = WIDE + 0.08
    iron = [slab(0.0, long, -0.006, 0.006, 0.0, HIGH, 0.002)]
    iron.append(slab(0.0, 0.022, -0.026, 0.026, 0.0, HIGH, 0.007))
    for side in (-1, 1):
        axis = "-Y" if side < 0 else "Y"
        for x in (0.07, long - 0.04):
            iron.append(slab(x - 0.035, x + 0.035, side * 0.006, side * 0.022, 0.0, HIGH))
        for z in (0.05, 0.55, 1.05, 1.55, HIGH - 0.05):
            # A bulb angle across it: its flat on the plate, its toe standing out.
            iron.append(slab(0.106, long - 0.074, side * 0.006, side * 0.0215, z - 0.03, z + 0.03))
            iron.append(
                slab(0.106, long - 0.074, side * 0.021, side * 0.0262, z + 0.016, z + 0.03, 0.0025)
            )
            for step in range(7):
                iron.append(rivet((0.19 + step * 0.14, side * 0.0215, z - 0.008), 0.008, axis))
        for z in (0.17, 0.3, 0.43, 0.67, 0.8, 0.93, 1.17, 1.3, 1.43, 1.67, 1.8, 1.93):
            for x in (0.07, long - 0.04):
                iron.append(rivet((x, side * 0.022, z), 0.008, axis))
        # Between the bars, the plate's own butt strap down its middle.
        for z0, z1 in ((0.082, 0.518), (0.582, 1.018), (1.082, 1.518), (1.582, 2.018)):
            iron.append(
                slab(long / 2 - 0.03, long / 2 + 0.03, side * 0.006, side * 0.0125, z0, z1, 0.002)
            )
    mesh(owner, "Iron", join(*iron))
    return owner


# A door's ovolo and its panel: the quirk at the stile, the round, the sunk margin, the raised field.
OVOLO = (
    (0.0, 0.0),
    (0.0015, -0.003),
    (0.006, -0.0045),
    (0.012, -0.0095),
    (0.0135, -0.0135),
    (0.0155, -0.0135),
    (0.045, -0.006),
)


def wood_leaf(at):
    owner = part("wood_leaf", at)
    face, thick = WOOD_PIN_OUT, 0.04
    x0, x1, z0, z1 = 0.004, WIDE - 0.004, 0.008, HIGH - 0.006
    stile, muntin = 0.115, 0.085
    rails = [(z0, 0.23), (0.86, 1.02), (1.52, 1.62), (z1 - 0.12, z1)]
    wood = []
    for low, high in ((x0, x0 + stile), (x1 - stile, x1)):
        wood.append(slab(low, high, face, face + thick, z0, z1, 0.0025))
    for low, high in rails:
        wood.append(slab(x0 + stile, x1 - stile, face, face + thick, low, high, 0.001))
    middle = (x0 + x1) / 2
    for (_, low), (high, _) in zip(rails, rails[1:]):
        wood.append(
            slab(middle - muntin / 2, middle + muntin / 2, face, face + thick, low, high, 0.001)
        )
        for left, right in ((x0 + stile, middle - muntin / 2), (middle + muntin / 2, x1 - stile)):
            for y, side in ((face, -1), (face + thick, 1)):
                wood.append(moulded(left, right, low, high, OVOLO, y, side, filled=True))
    mesh(owner, "Wood", join(*wood), 40.0)

    brass = []
    knob = [
        (0.0, 0.0),
        (0.030, 0.0),
        (0.032, 0.002),
        (0.029, 0.005),
        (0.018, 0.0075),
        (0.011, 0.012),
    ]
    knob += [
        (0.0095, 0.03),
        (0.014, 0.036),
        (0.024, 0.043),
        (0.0285, 0.052),
        (0.0265, 0.061),
        (0.017, 0.068),
        (0.0, 0.070),
    ]
    plate = ((0.0, 0.0), (0.0, 0.0018), (0.003, 0.0032), (0.006, 0.0022))
    for side, y in ((-1, face), (1, face + thick)):
        way = "-Y" if side < 0 else "Y"
        x = x1 - 0.058
        brass.append(move(lathe(knob, 16, way), (x, y, 1.0)))
        # An escutcheon, its cover hung over the keyhole; a finger plate over the lock.
        brass.append(moulded(x - 0.013, x + 0.013, 0.855, 0.915, plate, y, side, 0.011, 4, True))
        brass.append(move(cylinder(0.0085, 0.0045, 12, way, 0.001), (x, y, 0.885)))
        brass.append(moulded(x - 0.032, x + 0.032, 1.12, 1.4, plate, y, side, 0.008, 2, True))
        for z in (1.128, 1.392):
            brass.append(move(cylinder(0.0032, 0.0038, 8, way, 0.001), (x, y, z)))
    for z in (0.25, 1.05, 1.85):
        for step in range(5):
            brass.append(
                move(cylinder(0.0085, 0.0192, 10, "Z", 0.001, -0.05 + step * 0.0202), (0.0, 0.0, z))
            )
        brass.append(slab(0.0, 0.016, 0.005, 0.009, z - 0.05, z + 0.05, 0.001))
        for end in (-1, 1):
            ball = lathe(
                [(0.0055, 0.0), (0.0045, 0.002), (0.0065, 0.005), (0.004, 0.0085), (0.0, 0.009)],
                8,
                "Z" if end > 0 else "-Z",
            )
            brass.append(move(ball, (0.0, 0.0, z + end * 0.05)))
    mesh(owner, "Brass", join(*brass), 45.0)
    return owner


def wood_frame_bar(at):
    owner = part("wood_frame_bar", at)
    # An architrave: a bead at the doorway, a flat, a scotia rising to a round back band.
    section = [
        (0.0, 0.0),
        (0.0, -0.0125),
        (-0.0025, -0.0175),
        (-0.0075, -0.02),
        (-0.0125, -0.0175),
        (-0.0145, -0.0125),
    ]
    section += [
        (-0.0165, -0.0125),
        (-0.044, -0.0145),
        (-0.049, -0.0155),
        (-0.0545, -0.0195),
        (-0.0585, -0.0245),
    ]
    section += [(-0.0655, -0.0255), (-0.0725, -0.0235), (-CASING, -0.019), (-CASING, 0.0)]
    mesh(owner, "Wood", move(prism(section, 1.0, "Z"), (0.0, 0.0, 0.5)), 48.0)
    return owner


def wood_frame_block(at):
    owner = part("wood_frame_block", at)
    block = box((0.082, 0.029, 0.082), (-0.039, -0.0145, 0.039), 0.003, 1)
    rose = [
        (0.034, 0.0),
        (0.033, 0.004),
        (0.0295, 0.0055),
        (0.026, 0.003),
        (0.0225, 0.0015),
        (0.0185, 0.004),
        (0.0145, 0.008),
        (0.008, 0.0105),
        (0.0, 0.0115),
    ]
    mesh(owner, "Wood", join(block, move(lathe(rose, 18, "-Y"), (-0.039, -0.0285, 0.039))), 48.0)
    return owner


def wood_lining(at):
    owner = part("wood_lining", at)
    stop = slab(0.0115, 0.02, 0.38, 0.62, 0.0, 1.0, 0.003)
    board = timber(slab(0.0, 0.012, 0.0, 1.0, 0.0, 1.0, 0.0), length=2)
    mesh(owner, "Wood", join(board, stop))
    return owner


def wood_sill(at):
    owner = part("wood_sill", at)
    section = [(0.0, 0.03), (0.0, -0.03), (-0.003, -0.03), (-0.0105, -0.0245)]
    for index in range(5):
        # Reeded where feet cross it.
        y = -0.0205 + index * 0.0095
        section += [(-0.012, y), (-0.012, y + 0.0055), (-0.0102, y + 0.0075)]
    section += [(-0.012, 0.0275), (-0.012, 0.03)]
    mesh(owner, "Brass", move(prism(section, 1.0, "X"), (0.5, 0.0, 0.0)), 40.0)
    return owner


def wood_transom(at):
    owner = part("wood_transom", at)
    wood = [slab(0.0, 1.0, 0.03, 0.04, 0.0, 1.0, 0.0)]
    for x0, x1, z0, z1 in (
        (0.0, 0.09, 0.0, 1.0),
        (0.91, 1.0, 0.0, 1.0),
        (0.09, 0.91, 0.0, 0.14),
        (0.09, 0.91, 0.86, 1.0),
    ):
        wood.append(slab(x0, x1, 0.02, 0.05, z0, z1, 0.002))
    wood.append(fielded(0.09, 0.91, 0.14, 0.86, 0.03, -1, 1.0, 0.07))
    wood.append(fielded(0.09, 0.91, 0.14, 0.86, 0.04, 1, 1.0, 0.07))
    mesh(owner, "Wood", join(*wood), 40.0)
    return owner


clear()
stage()
makers = (
    steel_leaf,
    steel_hinge,
    steel_frame_corner,
    steel_frame_bar,
    steel_sill,
    wt_leaf,
    wood_leaf,
    wood_frame_bar,
    wood_frame_block,
    wood_lining,
    wood_sill,
    wood_transom,
)
for index, make in enumerate(makers):
    make((index * 1.6, 3.0, 0.0))
print(triangles())
if bpy.app.background:
    save("doors")
