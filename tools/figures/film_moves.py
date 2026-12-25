"""The film's own moves (ADR 0369), keyed on the person's rig as the port keyed the game's.

A pose is told as a person would say it: where a limb points as (to his left, ahead of him, up),
where a hand is held in metres over his feet, how far his trunk leans and turns. Those the free
library has already (talking, sitting, a formal walk) are named in tools/export_gltf.py.
Run by tools/figures/film.py on the person; the export carries them to the other figures.
"""

import math

import bpy
from mathutils import Quaternion, Vector

FPS = 30

STANDING = (
    ("aim", "upperarm_l", (0.16, 0.02, -1.0)),
    ("aim", "lowerarm_l", (0.10, 0.16, -1.0)),
    ("aim", "upperarm_r", (-0.16, 0.02, -1.0)),
    ("aim", "lowerarm_r", (-0.10, 0.16, -1.0)),
)
FINGERS = ("index", "middle", "ring", "pinky")
# How far a thumb rolls under and bends for each degree the fingers close.
THUMB_UNDER, THUMB_MEETS = 0.55, 0.30
# Fingers laid over a teak rail and down its far side, joint by joint.
ROUND_A_RAIL = (58.0, 36.0, 34.0)


def feet(wide=0.09, ahead=0.10, turn=0.2):
    """Planted a little apart, the left one ahead."""
    return (
        ("aim", "thigh_l", (wide, ahead, -1.0)),
        ("aim", "calf_l", (wide * 0.5, -ahead * 0.6, -1.0)),
        ("aim", "foot_l", (turn, 1.0, -0.42)),
        ("aim", "thigh_r", (-wide, -ahead, -1.0)),
        ("aim", "calf_r", (-wide * 0.5, -ahead * 1.4, -1.0)),
        ("aim", "foot_r", (-turn, 1.0, -0.42)),
    )


def wave(share, times=1.0, by=0.0):
    return math.sin(2.0 * math.pi * (share * times + by))


def peer(share):
    """Leaning on the crow's nest's rim, eyes on the dark, shifting in the cold."""
    breath, sway = wave(share, 2.0), wave(share)
    return (
        *(("curl", side, 38.0, 0.0) for side in "lr"),
        ("hips", (0.012 * sway, -0.03, -0.012)),
        *feet(0.10, 0.12),
        ("lean", "pelvis", 7.0),
        ("lean", "spine_01", 6.0),
        ("lean", "spine_02", 5.0 - 0.7 * breath),
        ("turn", "spine_02", 2.0 * sway),
        ("lean", "neck_01", -5.0),
        ("lean", "head", -9.0 + 0.8 * breath),
        ("turn", "head", 7.0 * wave(share, 1.0, 0.12)),
        ("hand", "l", (0.27, 0.40, 1.13), (0.7, -0.4, -0.6), (-0.35, 1.0, -0.10)),
        ("hand", "r", (-0.25, 0.41, 1.13), (-0.7, -0.4, -0.6), (0.35, 1.0, -0.10)),
    )


# Where the bell hangs from one who rings it, and how far down its lanyard his fist is.
BELL, LANYARD = (-0.14, 0.42, 2.44), 0.665


def ring(share):
    """The lanyard snapped aside, its clapper on the bell at 0.4, and let swing back."""
    snaps = share / 0.4 if share < 0.4 else 1.0 - (share - 0.4) / 0.6
    pull = 0.5 - 0.5 * math.cos(math.pi * snaps)
    aside = math.radians(34.0 * pull - 9.0)
    out = LANYARD * math.sin(aside)
    fist = (BELL[0] - 0.76 * out, BELL[1] - 0.65 * out, BELL[2] - LANYARD * math.cos(aside))
    return (
        ("curl", "r", 78.0, 0.0),
        ("curl", "l", 38.0, 0.0),
        ("hips", (-0.02 - 0.02 * pull, 0.01, -0.012 - 0.012 * pull)),
        *feet(0.11, 0.10),
        ("lean", "spine_01", 1.0 + 2.0 * pull),
        ("lean", "spine_02", -4.0 + 3.0 * pull),
        ("turn", "spine_03", -5.0 - 8.0 * pull),
        ("lean", "neck_01", -6.0),
        ("lean", "head", -12.0),
        ("hand", "l", (0.27, 0.40, 1.13), (0.7, -0.4, -0.6), (-0.35, 1.0, -0.10)),
        ("hand", "r", fist, (-0.9, -0.2, -0.5), (0.35, 0.75, 0.45)),
        ("roll", "lowerarm_r", 45.0),
        ("roll", "hand_r", 45.0),
    )


def shout(share):
    """A hand cupped to his mouth, his whole trunk behind each word; the other grips the rim."""
    word = abs(wave(share, 1.5)) ** 0.7
    return (
        *(("curl", side, 26.0, 0.0) for side in "lr"),
        ("hips", (0.0, 0.03 + 0.012 * word, -0.02)),
        *feet(0.11, 0.16),
        ("lean", "pelvis", 3.0),
        ("lean", "spine_01", 3.0 + 3.0 * word),
        ("lean", "spine_02", 2.0 + 4.0 * word),
        ("lean", "neck_01", 3.0),
        ("lean", "head", -9.0 + 3.0 * word),
        ("cup", "l", (0.108, 0.004, -0.090)),
        ("hand", "r", (-0.25, 0.42, 1.13), (-0.7, -0.4, -0.6), (0.35, 1.0, -0.10)),
    )


def point(share):
    """An arm flung out ahead, the other hand clenched at his side."""
    shake = wave(share, 3.0)
    return (
        ("curl", "r", 74.0, 74.0),
        ("curl", "l", 62.0, 0.0),
        ("hips", (0.01, 0.05, -0.02)),
        *feet(0.11, 0.18),
        ("lean", "spine_01", 6.0),
        ("lean", "spine_02", 5.0),
        ("turn", "spine_02", 9.0),
        ("turn", "spine_03", 8.0),
        ("lean", "neck_01", -5.0),
        ("lean", "head", -7.0),
        ("turn", "head", -13.0),
        ("aim", "clavicle_r", (-1.0, 0.45, 0.10)),
        ("aim", "upperarm_r", (-0.14, 1.0, 0.03 + 0.012 * shake)),
        ("aim", "lowerarm_r", (0.02, 1.0, 0.05 + 0.02 * shake)),
        ("aim", "hand_r", (0.02, 1.0, 0.02)),
        ("hand", "l", (0.31, 0.10 + 0.01 * shake, 0.90), (0.55, -0.80, -0.2), (0.02, 0.45, -0.90)),
    )


def steer(share):
    """The wheel put hard over: his hands on its rim, his weight thrown on it."""
    turn = math.radians(34.0) * wave(share)
    wheel, wide = Vector((0.0, 0.52, 1.13)), 0.37
    hands = []
    for side, at in (("l", 0.45), ("r", math.pi - 0.45)):
        angle = at + turn
        hands.append(
            (
                "hand",
                side,
                tuple(wheel + Vector((math.cos(angle) * wide, 0.0, math.sin(angle) * wide))),
                (0.7 if side == "l" else -0.7, -0.2, -0.7),
                (-0.2 if side == "l" else 0.2, 1.0, 0.25),
            )
        )
    lean = wave(share)
    return (
        *(("curl", side, 78.0, 0.0) for side in "lr"),
        ("hips", (-0.05 * lean, 0.0, -0.04 - 0.02 * abs(lean))),
        *feet(0.17, 0.12),
        ("lean", "spine_01", 5.0),
        ("lean", "spine_02", 4.0),
        ("tilt", "spine_01", 5.0 * lean),
        ("tilt", "spine_02", 5.0 * lean),
        ("lean", "neck_01", -4.0),
        ("lean", "head", -4.0),
        ("tilt", "head", -4.0 * lean),
        *hands,
    )


def shield(share):
    """Thrown back from water that bursts in, his arms before his face."""
    shake = wave(share, 2.0)
    return (
        *(("curl", side, 20.0, 0.0) for side in "lr"),
        ("hips", (-0.03, -0.12, -0.13 + 0.01 * shake)),
        *feet(0.13, 0.32),
        ("lean", "pelvis", -3.0),
        ("lean", "spine_01", 5.0),
        ("lean", "spine_02", 8.0 + 1.5 * shake),
        ("turn", "spine_01", -9.0),
        ("turn", "spine_02", -11.0),
        ("turn", "spine_03", -8.0),
        ("lean", "neck_01", 10.0),
        ("lean", "head", 9.0),
        ("turn", "head", -20.0),
        ("hand", "l", (0.00, 0.40, 1.44 + 0.012 * shake), (0.8, 0.3, -0.4), (-0.6, 0.1, 0.8)),
        ("hand", "r", (-0.26, 0.34, 1.47 - 0.01 * shake), (-0.8, 0.3, -0.4), (0.3, 0.3, 1.0)),
    )


def cling(share):
    """Holding to a rail as the deck stands up under him."""
    pull = wave(share)
    return (
        *(("curl", side, 80.0, 0.0) for side in "lr"),
        ("hips", (0.0, -0.20 + 0.012 * pull, -0.14)),
        *feet(0.13, 0.26),
        ("lean", "pelvis", 12.0),
        ("lean", "spine_01", 9.0),
        ("lean", "spine_02", 7.0 + pull),
        ("lean", "neck_01", -6.0),
        ("lean", "head", -14.0),
        ("turn", "head", 12.0 * wave(share, 1.0, 0.2)),
        ("hand", "l", (0.22, 0.34, 1.04), (0.6, -0.5, -0.5), (0.0, 1.0, -0.2)),
        ("hand", "r", (-0.22, 0.34, 1.04), (-0.6, -0.5, -0.5), (0.0, 1.0, -0.2)),
    )


# Each hand's place on a shovel and his trunk's, by the share of a stroke.
STROKE = (
    (0.00, (0.10, 0.62, 0.42), (-0.24, 0.12, 0.86), 38.0, -16.0, -0.17),
    (0.16, (0.10, 0.80, 0.34), (-0.20, 0.32, 0.72), 44.0, -10.0, -0.20),
    (0.34, (0.12, 0.62, 0.74), (-0.26, 0.10, 0.92), 26.0, -22.0, -0.10),
    (0.52, (0.10, 0.88, 1.02), (-0.18, 0.44, 0.98), 20.0, 16.0, -0.07),
    (0.66, (0.10, 0.90, 0.96), (-0.18, 0.46, 0.94), 22.0, 18.0, -0.07),
    (0.84, (0.12, 0.62, 0.66), (-0.26, 0.12, 0.90), 28.0, -8.0, -0.11),
    (1.00, (0.10, 0.62, 0.42), (-0.24, 0.12, 0.86), 38.0, -16.0, -0.17),
)


def shovel(share):
    """Coal from the plates to the fire."""
    after = next(i for i, key in enumerate(STROKE) if key[0] >= share)
    before = max(after - 1, 0)
    a, b = STROKE[before], STROKE[after]
    t = 0.0 if a is b else (share - a[0]) / (b[0] - a[0])
    t = t * t * (3.0 - 2.0 * t)
    low, high = Vector(a[1]).lerp(Vector(b[1]), t), Vector(a[2]).lerp(Vector(b[2]), t)
    lean, turn, down = (a[i] + (b[i] - a[i]) * t for i in (3, 4, 5))
    return (
        *(("curl", side, 82.0, 0.0) for side in "lr"),
        ("hips", (0.0, -0.06, down)),
        *feet(0.16, 0.30),
        ("lean", "pelvis", lean * 0.35),
        ("lean", "spine_01", lean * 0.35),
        ("lean", "spine_02", lean * 0.30),
        ("turn", "spine_01", turn * 0.4),
        ("turn", "spine_02", turn * 0.6),
        ("lean", "neck_01", -lean * 0.25),
        ("lean", "head", -lean * 0.2),
        ("hand", "l", tuple(low), (0.7, -0.2, -0.4), (0.0, 0.8, -0.5)),
        ("hand", "r", tuple(high), (-0.8, -0.5, 0.1), (0.2, 0.8, -0.4)),
    )


def fiddle(share):
    """A violin under his chin, the bow drawn down and up."""
    draw = wave(share)
    sway = wave(share, 0.5)
    return (
        ("curl", "l", 55.0, 0.0),
        ("curl", "r", 52.0, 14.0),
        ("hips", (0.012 * wave(share, 1.0, 0.1), 0.0, -0.008)),
        *feet(0.10, 0.08),
        ("lean", "spine_01", 2.0),
        ("turn", "spine_02", 5.0 + 1.5 * draw),
        ("lean", "spine_03", 1.0),
        ("turn", "neck_01", 16.0),
        ("turn", "head", 18.0),
        ("lean", "head", 9.0 + 1.2 * abs(sway)),
        ("tilt", "head", 9.0),
        ("hand", "l", (0.35, 0.40, 1.35), (0.35, 0.35, -0.9), (-0.5, -0.2, 0.75)),
        (
            "hand",
            "r",
            (-0.15 - 0.13 * draw, 0.42 + 0.07 * draw, 1.35 - 0.05 * draw),
            (-0.85, 0.05, -0.30),
            (0.28, 0.62, -0.73),
        ),
    )


def cello(share):
    """Seated at one, its neck by his left ear and its body between his knees, the bow drawn across."""
    draw, sway = wave(share), wave(share, 0.5)
    return (
        ("curl", "l", 58.0, 0.0),
        ("curl", "r", 50.0, 14.0),
        ("hips", (0.0, -0.05, -0.47)),
        ("aim", "thigh_l", (0.62, 1.0, -0.06)),
        ("aim", "calf_l", (0.10, -0.06, -1.0)),
        ("aim", "foot_l", (0.55, 1.0, -0.42)),
        ("aim", "thigh_r", (-0.62, 1.0, -0.06)),
        ("aim", "calf_r", (-0.10, 0.0, -1.0)),
        ("aim", "foot_r", (-0.55, 1.0, -0.42)),
        ("lean", "spine_01", 5.0),
        ("lean", "spine_02", 4.0),
        ("turn", "spine_02", 2.5 * draw),
        ("turn", "neck_01", -9.0),
        ("turn", "head", -9.0 + 3.0 * sway),
        ("lean", "head", 11.0 + 2.0 * abs(sway)),
        ("tilt", "head", -6.0),
        ("hand", "l", (0.17, 0.21, 1.04), (0.85, -0.05, -0.55), (-0.45, 0.20, 0.87)),
        (
            "hand",
            "r",
            (-0.24 - 0.15 * draw, 0.42 + 0.03 * draw, 0.62 + 0.02 * draw),
            (-0.85, 0.0, -0.10),
            (0.45, 0.62, -0.62),
        ),
    )


def wade(share):
    """Through water to the thigh: each knee driven up in turn, the arms out over it to stay upright."""
    step, raised = wave(share), wave(share, 1.0, 0.25)
    legs = []
    for side, out, way in (("l", 1.0, 1.0), ("r", -1.0, -1.0)):
        swung, lifted = way * step, max(way * raised, 0.0)
        legs += [
            ("aim", "thigh_" + side, (out * 0.12, 0.50 * swung + 0.42 * lifted, -1.0)),
            ("aim", "calf_" + side, (out * 0.04, 0.22 * swung - 0.12 - 0.72 * lifted, -1.0)),
            ("aim", "foot_" + side, (out * 0.2, 1.0, -0.42 - 0.25 * lifted)),
        ]
    return (
        ("curl", "l", 26.0, 0.0),
        ("curl", "r", 34.0, 0.0),
        ("hips", (0.035 * raised, 0.02, -0.07 - 0.025 * abs(step))),
        *legs,
        ("lean", "pelvis", 6.0),
        ("lean", "spine_01", 7.0),
        ("lean", "spine_02", 5.0),
        ("turn", "spine_01", -7.0 * step),
        ("turn", "spine_02", -8.0 * step),
        ("tilt", "spine_02", 5.0 * raised),
        ("lean", "neck_01", -5.0),
        ("lean", "head", -9.0),
        ("turn", "head", 12.0 * step),
        (
            "hand",
            "l",
            (0.32 + 0.05 * step, 0.24 - 0.17 * step, 1.09 - 0.05 * step),
            (0.55, -0.55, -0.80),
            (0.10, 0.93, 0.20),
        ),
        (
            "hand",
            "r",
            (-0.29 + 0.05 * step, 0.27 + 0.17 * step, 1.13 + 0.05 * step),
            (-0.55, -0.55, -0.80),
            (-0.05, 0.93, 0.28),
        ),
        ("palm", "l", (-0.25, 0.10, -1.0)),
        ("palm", "r", (0.35, 0.10, -1.0)),
    )


def hasten(share):
    """Up a stair two at a time, her skirts held clear in both hands."""
    step, raised = wave(share), wave(share, 1.0, 0.25)
    legs = []
    for side, out, way in (("l", 1.0, 1.0), ("r", -1.0, -1.0)):
        swung, lifted = way * step, max(way * raised, 0.0)
        legs += [
            ("aim", "thigh_" + side, (out * 0.10, 0.34 + 0.52 * swung + 0.55 * lifted, -1.0)),
            ("aim", "calf_" + side, (out * 0.03, 0.10 * swung - 0.26 - 0.66 * lifted, -1.0)),
            ("aim", "foot_" + side, (out * 0.14, 1.0, -0.30 - 0.30 * lifted)),
        ]
    bob = 0.02 * abs(step)
    return (
        *(("curl", side, 66.0, 0.0) for side in "lr"),
        ("hips", (0.022 * raised, 0.05, -0.06 - bob)),
        *legs,
        ("lean", "pelvis", 12.0),
        ("lean", "spine_01", 9.0),
        ("lean", "spine_02", 5.0),
        ("turn", "spine_01", -5.0 * step),
        ("turn", "spine_02", -5.0 * step),
        ("tilt", "spine_02", 3.0 * raised),
        ("lean", "neck_01", -9.0),
        ("lean", "head", -13.0),
        (
            "hand",
            "l",
            (0.20, 0.31 - 0.03 * step, 0.83 - bob),
            (0.55, -0.70, -0.25),
            (-0.18, 0.35, -0.9),
        ),
        (
            "hand",
            "r",
            (-0.20, 0.31 + 0.03 * step, 0.83 - bob),
            (-0.55, -0.70, -0.25),
            (0.18, 0.35, -0.9),
        ),
    )


def flee(share):
    """Up a stair for her life: bent to it, her skirts hauled up in one fist, the other arm ahead."""
    step, raised = wave(share), wave(share, 1.0, 0.25)
    legs = []
    for side, out, way in (("l", 1.0, 1.0), ("r", -1.0, -1.0)):
        swung, lifted = way * step, max(way * raised, 0.0)
        legs += [
            ("aim", "thigh_" + side, (out * 0.13, 0.36 + 0.60 * swung + 0.70 * lifted, -1.0)),
            ("aim", "calf_" + side, (out * 0.04, 0.10 * swung - 0.34 - 0.80 * lifted, -1.0)),
            ("aim", "foot_" + side, (out * 0.16, 1.0, -0.34 - 0.36 * lifted)),
        ]
    bob = 0.035 * abs(step)
    return (
        ("curl", "l", 78.0, 0.0),
        ("curl", "r", 24.0, 0.0),
        ("hips", (0.028 * raised, 0.08, -0.09 - bob)),
        *legs,
        ("lean", "pelvis", 8.0),
        ("lean", "spine_01", 18.0),
        ("lean", "spine_02", 12.0),
        ("turn", "spine_01", -9.0 * step),
        ("turn", "spine_02", -11.0 * step + 6.0),
        ("tilt", "spine_01", 5.0 * raised),
        ("tilt", "spine_02", 6.0 * raised),
        ("lean", "neck_01", -14.0),
        ("lean", "head", -18.0),
        ("tilt", "head", -9.0 * raised),
        ("turn", "head", 17.0 * step),
        ("aim", "clavicle_r", (-0.92, 0.36, 0.16 + 0.10 * step)),
        # Her skirts in her left, high on her hip, its elbow wide of her.
        (
            "hand",
            "l",
            (0.24 + 0.02 * raised, 0.30 - 0.05 * step, 1.02 - bob + 0.03 * raised),
            (0.95, -0.35, 0.10),
            (-0.45, 0.45, -0.75),
        ),
        (
            "hand",
            "r",
            (-0.24 - 0.04 * raised, 0.56 + 0.12 * step, 1.16 + 0.15 * step),
            (-0.70, -0.20, -0.70),
            (0.12, 0.90, 0.40),
        ),
    )


def scramble(share):
    """Up a stair on hands and feet, each hand to the next step but one."""
    step, raised = wave(share), wave(share, 1.0, 0.25)
    legs, arms = [], []
    for side, out, way in (("l", 1.0, 1.0), ("r", -1.0, -1.0)):
        swung, lifted = way * step, max(way * raised, 0.0)
        legs += [
            ("aim", "thigh_" + side, (out * 0.20, 0.62 + 0.52 * swung + 0.45 * lifted, -1.0)),
            ("aim", "calf_" + side, (out * 0.06, -0.52 + 0.10 * swung - 0.55 * lifted, -1.0)),
            ("aim", "foot_" + side, (out * 0.20, 1.0, -0.62)),
        ]
        # An arm goes with the other side's leg.
        ahead, high = -swung, max(-way * raised, 0.0)
        arms += [
            (
                "hand",
                side,
                (out * 0.25, 0.66 + 0.15 * ahead, 0.60 + 0.11 * ahead + 0.16 * high),
                (out * 0.80, -0.20, 0.45),
                (-out * 0.12, 0.92, -0.10 + 0.4 * high),
            )
        ]
    return (
        ("curl", "l", 30.0, 0.0),
        ("curl", "r", 30.0, 0.0),
        ("hips", (0.022 * raised, 0.10, -0.24 + 0.015 * abs(raised))),
        *legs,
        ("lean", "pelvis", 34.0),
        ("lean", "spine_01", 16.0),
        ("lean", "spine_02", 8.0),
        ("turn", "spine_01", -7.0 * step),
        ("turn", "spine_02", -8.0 * step),
        ("tilt", "spine_01", 4.0 * raised),
        ("lean", "neck_01", -24.0),
        ("lean", "head", -26.0),
        ("turn", "head", 14.0 * step),
        ("tilt", "head", -4.0 * raised),
        *arms,
    )


def seated(lean=4.0, turn=0.0, breath=0.0):
    """On a dining chair, his feet on the floor."""
    return (
        ("hips", (0.0, -0.05, -0.47)),
        ("aim", "thigh_l", (0.13, 1.0, -0.04)),
        ("aim", "calf_l", (0.03, -0.10, -1.0)),
        ("aim", "foot_l", (0.2, 1.0, -0.42)),
        ("aim", "thigh_r", (-0.13, 1.0, -0.04)),
        ("aim", "calf_r", (-0.03, 0.06, -1.0)),
        ("aim", "foot_r", (-0.2, 1.0, -0.42)),
        ("lean", "spine_01", lean),
        ("lean", "spine_02", lean * 0.8 - 0.8 * breath),
        ("turn", "spine_02", turn * 0.4),
        ("turn", "spine_03", turn * 0.4),
    )


def hold(share):
    """At table, her left hand out on the cloth for him to take, her head a little aside."""
    breath, sway = wave(share, 2.0), wave(share)
    return (
        ("curl", "l", 24.0, 0.0),
        ("curl", "r", 34.0, 0.0),
        *seated(7.0, 14.0, breath),
        ("lean", "neck_01", 2.0),
        ("turn", "neck_01", 8.0),
        ("turn", "head", 12.0 + 2.0 * sway),
        ("tilt", "head", -7.0 + 1.5 * sway),
        ("lean", "head", 1.0 + breath),
        ("hand", "l", (0.27, 0.40, 0.815), (0.75, -0.45, -0.35), (0.10, 1.0, -0.06)),
        ("hand", "r", (-0.06, 0.24, 0.66), (-0.7, -0.6, -0.3), (0.55, 0.75, -0.25)),
    )


def clasp(share):
    """At table, his right hand laid over hers, his left forearm along the cloth."""
    breath, sway = wave(share, 2.0), wave(share)
    return (
        ("curl", "r", 34.0, 0.0),
        ("curl", "l", 30.0, 0.0),
        *seated(9.0, -13.0, breath),
        ("lean", "neck_01", 1.0),
        ("turn", "neck_01", -8.0),
        ("turn", "head", -11.0 + 2.0 * sway),
        ("tilt", "head", 4.0 + 1.5 * sway),
        ("lean", "head", 3.0 + 1.2 * breath),
        ("hand", "r", (-0.30, 0.44, 0.850), (-0.75, -0.45, -0.25), (-0.12, 1.0, -0.12)),
        ("hand", "l", (0.13, 0.38, 0.800), (0.8, -0.4, -0.3), (-0.75, 0.65, -0.05)),
    )


def huddle(share):
    """Close at his side, both her hands about his arm, looking up."""
    breath, sway = wave(share, 2.0), wave(share)
    return (
        ("curl", "l", 62.0, 0.0),
        ("curl", "r", 58.0, 0.0),
        ("hips", (0.03 + 0.008 * sway, 0.01, -0.02)),
        *feet(0.07, 0.06),
        ("lean", "spine_01", 3.0),
        ("lean", "spine_02", 3.0 - breath),
        ("tilt", "spine_02", -4.0),
        ("turn", "spine_02", 9.0),
        ("lean", "neck_01", -3.0),
        ("lean", "head", -6.0 + 0.8 * breath),
        ("tilt", "head", -6.0),
        ("hand", "l", (0.26, 0.17, 1.13), (0.6, -0.6, -0.5), (0.65, 0.65, 0.25)),
        ("hand", "r", (0.13, 0.30, 1.20), (-0.55, 0.0, -0.8), (0.95, 0.15, 0.25)),
    )


def lend(share):
    """Beside her at a rail: his near arm bent for her to hold, his other hand on the rail."""
    breath, sway = wave(share, 2.0), wave(share)
    return (
        ("curl", "l", 72.0, 0.0),
        ("curl", "r", 46.0, 0.0),
        ("hips", (0.008 * sway, 0.0, -0.01)),
        *feet(0.10, 0.08),
        ("lean", "spine_01", 1.0),
        ("lean", "spine_02", 1.0 - breath),
        ("lean", "neck_01", -3.0),
        ("lean", "head", -4.0 + 0.8 * breath),
        ("turn", "head", 3.0 * sway),
        ("hand", "l", (0.26, 0.45, 1.05), (0.7, -0.45, -0.55), (-0.25, 1.0, -0.15)),
        ("hand", "r", (-0.16, 0.25, 1.12), (-0.55, -0.70, -0.45), (0.75, 0.65, 0.15)),
    )


def give(share):
    """Over the side to a boat going down: one hand on the rail, the other after her."""
    strain, breath = wave(share), wave(share, 2.0)
    return (
        ("curl", "l", ROUND_A_RAIL, 0.0),
        ("curl", "r", 10.0, 0.0),
        ("hips", (0.0, 0.07, -0.06)),
        *feet(0.12, 0.22),
        ("lean", "pelvis", 22.0),
        ("lean", "spine_01", 17.0 + strain),
        ("lean", "spine_02", 13.0 + breath),
        ("turn", "spine_02", 9.0),
        ("turn", "spine_03", 9.0),
        ("lean", "neck_01", -6.0),
        ("lean", "head", -9.0),
        ("turn", "head", -6.0),
        ("aim", "clavicle_r", (-0.75, 0.75, -0.25)),
        ("hand", "l", (0.37, 0.556, 1.066), (0.75, -0.35, -0.45), (-0.10, 0.93, -0.25)),
        (
            "hand",
            "r",
            (-0.10, 0.98 + 0.012 * strain, 0.72),
            (-0.6, -0.4, -0.5),
            (0.04, 0.72, -0.72),
        ),
    )


def cower(share):
    """In a boat, bent double with both arms about his head."""
    shake, breath = wave(share, 3.0), wave(share, 2.0)
    arms = []
    for side, out, way in (("l", 1.0, 1.0), ("r", -1.0, -1.0)):
        arms += [
            ("aim", "clavicle_" + side, (out * 0.80, 0.55, 0.10)),
            (
                "hand",
                side,
                (out * 0.085, 0.40 + 0.012 * way, 0.925 + 0.004 * way * shake),
                (out * 0.75, 0.75, -0.30),
                (-out * 0.70, 0.30, 0.05),
            ),
        ]
    return (
        ("curl", "l", 22.0, 0.0),
        ("curl", "r", 22.0, 0.0),
        *seated(25.0, 0.0, breath),
        ("lean", "spine_03", 13.0),
        ("lean", "neck_01", 12.0),
        ("lean", "head", 10.0 + shake),
        *arms,
    )


def let_go(share):
    """In a boat going down: turned up to him, her arm after his hand."""
    strain, breath = wave(share), wave(share, 2.0)
    return (
        ("curl", "r", 8.0, 0.0),
        ("curl", "l", 40.0, 0.0),
        *seated(-2.0, 0.0, breath),
        ("lean", "spine_03", -5.0),
        ("tilt", "spine_02", 5.0),
        ("lean", "neck_01", -14.0),
        ("lean", "head", -24.0 + breath),
        ("aim", "clavicle_r", (-0.75, 0.35, 0.55)),
        ("hand", "r", (-0.14, 0.36, 1.50 + 0.012 * strain), (-0.7, 0.3, -0.5), (0.02, 0.35, 0.93)),
        ("hand", "l", (0.10, 0.30, 0.80), (0.7, -0.5, -0.4), (-0.7, 0.6, 0.1)),
    )


def watch(share):
    """In a boat, a shawl's ends held at her throat, unable to look away."""
    breath, shiver = wave(share, 1.0), wave(share, 7.0)
    return (
        ("curl", "l", 70.0, 0.0),
        ("curl", "r", 66.0, 0.0),
        *seated(8.0, 0.0, breath),
        ("lean", "spine_03", 5.0 - 1.2 * breath + 0.25 * shiver),
        ("lean", "neck_01", 2.0),
        ("lean", "head", -9.0 + 0.6 * breath),
        ("tilt", "head", 3.0 + 0.2 * shiver),
        ("hand", "l", (0.07, 0.25, 0.87 + 0.006 * breath), (0.6, -0.4, -0.75), (-0.80, 0.05, 0.60)),
        (
            "hand",
            "r",
            (-0.06, 0.27, 0.81 + 0.006 * breath),
            (-0.6, -0.4, -0.75),
            (0.80, 0.05, 0.60),
        ),
    )


def scrabble(share, high=1.0):
    """His feet after a hold on a deck gone too steep to stand on."""
    legs = []
    for side, out, by in (("l", 1.0, 0.0), ("r", -1.0, 0.5)):
        up = max(wave(share, 1.0, by), 0.0) ** 1.4 * high
        legs += [
            ("aim", "thigh_" + side, (out * 0.14, 0.30 + 0.75 * up, -1.0)),
            ("aim", "calf_" + side, (out * 0.05, -0.16 - 0.55 * up, -1.0)),
            ("aim", "foot_" + side, (out * 0.2, 1.0, -0.75 + 0.35 * up)),
        ]
    return legs


def hang(share):
    """Hung by both hands from a rail over him, his feet at the deck under it."""
    pull = 0.5 + 0.5 * wave(share, 2.0)
    return (
        *(("curl", side, 84.0, 0.0) for side in "lr"),
        ("hips", (0.015 * wave(share), 0.02, 0.02 + 0.02 * pull)),
        *scrabble(share),
        ("lean", "spine_01", -3.0),
        ("lean", "spine_02", -5.0 - 2.0 * pull),
        ("tilt", "spine_02", 4.0 * wave(share)),
        ("lean", "neck_01", -12.0),
        ("lean", "head", -20.0 - 3.0 * pull),
        ("turn", "head", 7.0 * wave(share, 1.0, 0.3)),
        ("aim", "clavicle_l", (0.75, 0.15, 0.70)),
        ("aim", "clavicle_r", (-0.75, 0.15, 0.70)),
        ("hand", "l", (0.24, 0.24, 1.90 + 0.01 * pull), (0.8, 0.3, -0.3), (-0.10, 0.45, 0.88)),
        ("hand", "r", (-0.24, 0.24, 1.90 + 0.01 * pull), (-0.8, 0.3, -0.3), (0.10, 0.45, 0.88)),
    )


def dangle(share):
    """One hand still on the rail over him, the other torn off it and clawing back."""
    claw, swing = 0.5 + 0.5 * wave(share), wave(share, 1.0, 0.2)
    return (
        ("curl", "l", 84.0, 0.0),
        ("curl", "r", 26.0 - 14.0 * claw, 0.0),
        ("hips", (0.10 + 0.03 * swing, 0.0, -0.01)),
        *scrabble(share, 1.2),
        ("lean", "spine_01", -4.0),
        ("lean", "spine_02", -5.0),
        ("tilt", "spine_01", 7.0 + 2.0 * swing),
        ("tilt", "spine_02", 8.0 + 2.0 * swing),
        ("turn", "spine_02", 9.0),
        ("lean", "neck_01", -10.0),
        ("lean", "head", -20.0),
        ("aim", "clavicle_l", (0.60, 0.15, 0.80)),
        ("aim", "clavicle_r", (-0.95, 0.25, 0.20 + 0.3 * claw)),
        ("hand", "l", (0.24, 0.24, 1.92), (0.8, 0.3, -0.3), (-0.10, 0.45, 0.88)),
        (
            "hand",
            "r",
            (-0.34 + 0.04 * claw, 0.34 + 0.05 * swing, 1.34 + 0.36 * claw),
            (-0.9, 0.1, -0.4),
            (0.10, 0.60, 0.78),
        ),
    )


def hooked(share):
    """Both arms hooked over the rail at his breast, his boots after a hold below."""
    pull, tread = 0.5 + 0.5 * wave(share, 2.0), wave(share)
    legs = []
    for side, out, by in (("l", 1.0, 0.0), ("r", -1.0, 0.5)):
        up = 0.5 + 0.5 * wave(share, 1.0, by)
        legs += [
            ("aim", "thigh_" + side, (out * 0.26, 0.35 + 0.95 * up, -1.0 + 0.55 * up)),
            ("aim", "calf_" + side, (out * 0.04, -0.20 - 0.25 * up, -1.0)),
            ("aim", "foot_" + side, (out * 0.25, 1.0, -0.55 + 0.45 * up)),
        ]
    return (
        *(("curl", side, 58.0, 0.0) for side in "lr"),
        ("hips", (0.02 * tread, -0.10, 0.02 * pull)),
        *legs,
        ("lean", "pelvis", 8.0),
        ("lean", "spine_01", 5.0),
        ("lean", "spine_02", 5.0 - 3.0 * pull),
        ("tilt", "spine_02", 3.0 * tread),
        ("lean", "neck_01", 4.0),
        ("lean", "head", -6.0 - 5.0 * pull),
        ("turn", "head", -16.0 + 9.0 * wave(share, 1.0, 0.3)),
        ("aim", "clavicle_l", (0.80, 0.30, 0.55 + 0.08 * pull)),
        ("aim", "clavicle_r", (-0.80, 0.30, 0.55 + 0.08 * pull)),
        ("hand", "l", (0.12, 0.42, 1.16), (0.75, 0.55, 0.65), (-0.75, 0.15, -0.60)),
        ("hand", "r", (-0.10, 0.44, 1.22), (-0.75, 0.55, 0.65), (0.80, 0.15, -0.50)),
    )


def clutches(share):
    """Curled about a stanchion, both arms round it and his face hidden against them."""
    shake, breath = wave(share, 5.0), wave(share, 2.0)
    return (
        *(("curl", side, 66.0, 0.0) for side in "lr"),
        ("hips", (0.004 * shake, -0.04, -0.30 + 0.01 * breath)),
        ("aim", "thigh_l", (0.24, 1.0, 0.10)),
        ("aim", "calf_l", (-0.10, -0.55, -0.90)),
        ("aim", "foot_l", (0.1, 0.7, -0.9)),
        ("aim", "thigh_r", (-0.22, 1.0, -0.22)),
        ("aim", "calf_r", (0.12, -0.75, -0.80)),
        ("aim", "foot_r", (-0.1, 0.6, -0.9)),
        ("lean", "pelvis", 10.0),
        ("lean", "spine_01", 9.0),
        ("lean", "spine_02", 9.0 + 1.5 * breath),
        ("lean", "spine_03", 5.0),
        ("lean", "neck_01", 12.0),
        ("lean", "head", 12.0 + 0.8 * shake),
        ("turn", "head", 26.0),
        ("tilt", "head", 7.0),
        ("aim", "clavicle_l", (0.70, 0.55, 0.30)),
        ("aim", "clavicle_r", (-0.70, 0.55, 0.30)),
        ("hand", "l", (-0.10, 0.46, 1.10), (0.90, 0.15, -0.25), (-0.90, 0.10, 0.10)),
        ("hand", "r", (0.10, 0.42, 1.00), (-0.90, 0.15, -0.25), (0.90, 0.20, 0.05)),
    )


# Its pose at a share of the way round, how many are keyed, and the seconds a round takes.
ROUNDS = {
    "Peer": (peer, 24, 6.0),
    "Ring": (ring, 18, 0.6),
    "Shout": (shout, 24, 2.0),
    "Point": (point, 18, 2.4),
    "Steer": (steer, 24, 2.6),
    "Shield": (shield, 16, 1.2),
    "Cling": (cling, 24, 3.6),
    "Shovel": (shovel, 36, 2.7),
    "Fiddle": (fiddle, 24, 2.2),
    "Cello": (cello, 24, 3.0),
    "Wade": (wade, 24, 1.5),
    "Hasten": (hasten, 24, 0.86),
    "Flee": (flee, 24, 0.72),
    "Scramble": (scramble, 24, 0.90),
    "Hold": (hold, 24, 5.0),
    "Clasp": (clasp, 24, 5.6),
    "Huddle": (huddle, 24, 4.6),
    "Lend": (lend, 24, 5.0),
    "Give": (give, 24, 3.0),
    "LetGo": (let_go, 24, 3.0),
    "Cower": (cower, 24, 2.4),
    "Watch": (watch, 36, 4.2),
    "Hang": (hang, 24, 2.6),
    "Dangle": (dangle, 24, 1.5),
    "Hooked": (hooked, 24, 1.9),
    "Clutches": (clutches, 24, 2.4),
}


# Radians a collarbone turns on its chest at the most.
COLLARBONE_GIVES = math.radians(42.0)


def world(direction):
    """(to his left, ahead, up) as the file has it: he looks along -Y, his left is +X."""
    return Vector((direction[0], -direction[1], direction[2]))


def rest(rig):
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
        bone.location = (0.0, 0.0, 0.0)
        bone.rotation_quaternion = (1.0, 0.0, 0.0, 0.0)
        bone.scale = (1.0, 1.0, 1.0)
    bpy.context.view_layer.update()


def turned(rig, name, turn):
    """A bone turned about its head by a turn of the rig's space, its children with it."""
    bone = rig.pose.bones[name]
    matrix = bone.matrix.copy()
    head = matrix.translation.copy()
    spun = turn.to_matrix().to_4x4() @ matrix
    spun.translation = head
    bone.matrix = spun
    bpy.context.view_layer.update()


def aim(rig, name, direction):
    bone = rig.pose.bones[name]
    along = (bone.tail - bone.head).normalized()
    turned(rig, name, along.rotation_difference(direction.normalized()))
    if name.startswith("clavicle"):
        # Told in the room's axes, on a chest turned away from them it left its joint.
        _, far = bone.rotation_quaternion.to_axis_angle()
        far = min(far, 2.0 * math.pi - far)
        if far > COLLARBONE_GIVES:
            still = Quaternion()
            bone.rotation_quaternion = still.slerp(bone.rotation_quaternion, COLLARBONE_GIVES / far)
            bpy.context.view_layer.update()


def reach(rig, side, target, elbow, fingers):
    """The arm bent to bring its wrist there, its elbow toward a way, its fingers along another."""
    upper, lower = rig.pose.bones["upperarm_" + side], rig.pose.bones["lowerarm_" + side]
    shoulder = upper.head.copy()
    a, b = (
        (lower.head - upper.head).length,
        (rig.pose.bones["hand_" + side].head - lower.head).length,
    )
    to = target - shoulder
    far = min(to.length, (a + b) * 0.995)
    line = to.normalized()
    along = (a * a - b * b + far * far) / (2.0 * far)
    out = math.sqrt(max(a * a - along * along, 0.0))
    hint = elbow - line * elbow.dot(line)
    joint = shoulder + line * along + hint.normalized() * out
    aim(rig, "upperarm_" + side, joint - shoulder)
    aim(rig, "lowerarm_" + side, shoulder + line * far - rig.pose.bones["lowerarm_" + side].head)
    if fingers is not None:
        aim(rig, "hand_" + side, fingers)


def looks(rig, side, palm):
    """The hand turned about itself till its palm looks that way, its forearm by half as much."""
    hand, fore = rig.pose.bones["hand_" + side], rig.pose.bones["lowerarm_" + side]
    fingers = (hand.tail - hand.head).normalized()
    out = rig.data.bones[hand.name].matrix_local.to_3x3().inverted() @ Vector((0.0, 0.0, -1.0))

    def rolled(about):
        now = hand.matrix.to_3x3().normalized() @ out
        now, wanted = (way - about * way.dot(about) for way in (now, palm))
        return math.atan2(now.cross(wanted).dot(about), now.dot(wanted))

    along = (fore.tail - fore.head).normalized()
    turned(rig, fore.name, Quaternion(along, 0.5 * rolled(fingers)))
    aim(rig, hand.name, fingers)
    turned(rig, hand.name, Quaternion(fingers, rolled(fingers)))


def pose(rig, told):
    """Worked into the rig from its rest, each thing told in turn."""
    rest(rig)
    told = STANDING + tuple(told)
    # The feet stay where they are told whatever the hips do, so the legs come after them.
    first = [step for step in told if step[0] in ("curl", "hips") or step[1] == "pelvis"]
    legs = [step for step in told if step[0] == "aim" and step[1][:-2] in ("thigh", "calf", "foot")]
    for step in first + legs + [step for step in told if step not in first and step not in legs]:
        kind, *more = step
        if kind == "hips":
            bone = rig.pose.bones["pelvis"]
            matrix = bone.matrix.copy()
            matrix.translation = matrix.translation + world(more[0])
            bone.matrix = matrix
            bpy.context.view_layer.update()
        elif kind == "aim":
            aim(rig, more[0], world(more[1]))
        elif kind == "turn":
            turned(rig, more[0], Quaternion((0.0, 0.0, 1.0), math.radians(more[1])))
        elif kind == "lean":
            # Forward is down his front: a turn about the line through his shoulders.
            turned(rig, more[0], Quaternion((1.0, 0.0, 0.0), math.radians(more[1])))
        elif kind == "tilt":
            turned(rig, more[0], Quaternion((0.0, 1.0, 0.0), math.radians(more[1])))
        elif kind == "curl":
            curl(rig, *more)
        elif kind == "roll":
            bone = rig.pose.bones[more[0]]
            along = (bone.tail - bone.head).normalized()
            turned(rig, more[0], Quaternion(along, math.radians(more[1])))
        elif kind == "hand":
            side, at, elbow, fingers = more
            reach(rig, side, world(at), world(elbow), world(fingers))
        elif kind == "palm":
            looks(rig, more[0], world(more[1]))
        elif kind == "cup":
            side, off, *ways = more
            head = rig.pose.bones["head"]
            turn = head.matrix.to_3x3() @ rig.data.bones["head"].matrix_local.to_3x3().inverted()
            # The mouth, from the head's own joint.
            mouth = head.head + turn @ (world((0.0, 0.11, -0.030)) + world(off))
            out = 1.0 if side == "l" else -1.0
            fingers = turn @ world(ways[0]) if ways else world((-out * 0.10, 0.42, 0.90))
            reach(rig, side, mouth, world((out * 0.8, 0.3, -0.7)), fingers)
            if ways:
                looks(rig, side, turn @ world(ways[1]))
        else:
            raise ValueError(kind)


def curl(rig, side, degrees, straight):
    """The hand closed on what it holds, its first finger by so much less; told before the arm is.

    By as much at every joint, or by three told apart.
    """
    joints = degrees if isinstance(degrees, tuple) else (degrees * 0.9, degrees, degrees)
    degrees = max(joints)
    hand = rig.pose.bones["hand_" + side]
    along = (hand.tail - hand.head).normalized()
    down = Vector((0.0, 0.0, -1.0))
    for finger in FINGERS:
        # At rest the palms look down: each closes about the line across itself.
        root = rig.pose.bones["%s_01_%s" % (finger, side)]
        across = (root.tail - root.head).normalized().cross(down).normalized()
        less = 1.0 - straight / max(degrees, 1e-3) if finger == "index" else 1.0
        for joint, by in enumerate(joints, 1):
            turned(
                rig,
                "%s_%02d_%s" % (finger, joint, side),
                Quaternion(across, math.radians(by * less)),
            )
    # The thumb rolled under the palm, and bent to meet them.
    thumb = rig.pose.bones["thumb_01_" + side]
    line = (thumb.tail - thumb.head).normalized()
    under = 1.0 if along.cross(line).z < 0.0 else -1.0
    turned(rig, thumb.name, Quaternion(along, math.radians(under * degrees * THUMB_UNDER)))
    for joint in (2, 3):
        bone = rig.pose.bones["thumb_%02d_%s" % (joint, side)]
        line = (bone.tail - bone.head).normalized()
        meets = line.cross(along)
        if meets.length > 1e-3:
            turned(
                rig, bone.name, Quaternion(meets.normalized(), math.radians(degrees * THUMB_MEETS))
            )


def key(rig, frame):
    for bone in rig.pose.bones:
        bone.keyframe_insert("rotation_quaternion", frame=frame)
    rig.pose.bones["pelvis"].keyframe_insert("location", frame=frame)


def action(rig, name):
    old = bpy.data.actions.get(name)
    if old is not None:
        bpy.data.actions.remove(old)
    made = bpy.data.actions.new(name)
    made.use_fake_user = True
    if rig.animation_data is None:
        rig.animation_data_create()
    rig.animation_data.action = made
    return made


def whole(made):
    """A quaternion and its negative are one turn: a bone's keys kept on one side."""
    by_bone = {}
    for curve in made.fcurves:
        if curve.data_path.endswith("rotation_quaternion"):
            by_bone.setdefault(curve.data_path, [None] * 4)[curve.array_index] = curve
    for curves in by_bone.values():
        before = None
        for at in range(len(curves[0].keyframe_points)):
            now = Quaternion([curve.keyframe_points[at].co[1] for curve in curves])
            if before is not None and before.dot(now) < 0.0:
                now.negate()
                for index, curve in enumerate(curves):
                    curve.keyframe_points[at].co[1] = now[index]
            before = now
    for curve in made.fcurves:
        for one in curve.keyframe_points:
            one.interpolation = "LINEAR"
        curve.update()


# The person's own takes the game plays: no move of the film has a name of theirs.
GAMES = {"Windup", "Climb"}


def moves(rig):
    """Every one an action of the file."""
    assert not GAMES & set(ROUNDS), GAMES & set(ROUNDS)
    bpy.context.scene.render.fps = FPS
    for name, (told, count, seconds) in ROUNDS.items():
        made = action(rig, name)
        for at in range(count + 1):
            pose(rig, told((at % count) / count))
            key(rig, at * seconds * FPS / count)
        whole(made)
    rig.animation_data.action = None
    rest(rig)
    print("moves: " + " ".join(ROUNDS))


def show(rig, name, share):
    """The rig stood in a move, to look at."""
    pose(rig, ROUNDS[name][0](share))
