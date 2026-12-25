"""What the film's people do once (ADR 0431): moments keyed as poses and gone between as a body goes.

A pose is told as film_moves.py tells one. Between two of them every joint eases, level where it
turns back, and each part of a body follows the one that bears it a little late: hips, trunk, head
and arms, hands, fingers. The reel plays them with `once`, and brings a hand that holds a thing, or
another's hand, to it (`grasps`).
"""

import math

import bpy
import film_moves
import numpy as np
from film_moves import FPS, ROUND_A_RAIL, feet, seated
from mathutils import Quaternion

# Seconds each part comes after his hips.
LATE = {
    "spine_01": 0.02,
    "spine_02": 0.035,
    "spine_03": 0.05,
    "neck_01": 0.06,
    "head": 0.085,
    "clavicle": 0.05,
    "upperarm": 0.065,
    "lowerarm": 0.095,
    "hand": 0.12,
}
FINGERS_LATE = 0.14


def bent(*by, over=("spine_01", "spine_02", "spine_03")):
    """His trunk leant forward, turned to his left and tilted to his right by so many degrees."""
    kinds = ("lean", "turn", "tilt")
    return tuple(
        (kind, bone, much / len(over)) for kind, much in zip(kinds, by) if much for bone in over
    )


def headed(lean=0.0, turn=0.0, tilt=0.0):
    return tuple(
        (kind, bone, much * share)
        for kind, much in (("lean", lean), ("turn", turn), ("tilt", tilt))
        if much
        for bone, share in (("neck_01", 0.4), ("head", 0.6))
    )


def fingers(left, right=None):
    right = left if right is None else right
    return tuple(("curl", side, by, 0.0) for side, by in (("l", left), ("r", right)))


def hails():
    """Round to the bridge, a gasp, and both his cries thrown at it with all of him; his breath after.

    Its seconds are those of `voice/iceberg.wav` as the reel plays it: the words fall where he is
    furthest out. The reel brings his hands to the rim and the mast; never upright, he keeps them there."""
    stood = feet(0.14, 0.20)

    def cry(lean, neck, chin, high, *hands, hips=0.0, low=0.0, turn=0.0):
        return (
            *fingers(34.0),
            ("hips", (0.0, hips, -0.015 - low)),
            *stood,
            ("lean", "pelvis", lean * 0.25),
            *bent(lean * 0.75, turn),
            # A throat stretched to be heard: the neck goes out after the chest, the chin up.
            ("lean", "neck_01", neck),
            ("lean", "head", -chin),
            *headed(0.0, -turn * 0.7),
            ("aim", "clavicle_l", (0.9, 0.22, high)),
            ("aim", "clavicle_r", (-0.9, 0.22, high)),
            *hands,
        )

    braced = (
        ("hand", "l", (0.38, 0.52, 1.36), (0.8, -0.3, -0.4), (0.2, 0.9, 0.3)),
        ("hand", "r", (-0.36, 0.36, 1.10), (-0.8, -0.3, -0.4), (0.0, 1.0, -0.1)),
    )
    flung = (
        braced[0],
        ("aim", "clavicle_r", (-0.95, -0.25, 0.20)),
        ("aim", "upperarm_r", (-0.80, -0.52, 0.10)),
        ("aim", "lowerarm_r", (-0.72, -0.66, 0.16)),
        ("aim", "hand_r", (-0.70, -0.70, 0.10)),
    )
    return 3.2, (
        (0.00, cry(4.0, 0.0, 0.0, 0.10, *braced, turn=-14.0)),
        (0.28, cry(5.0, -4.0, 6.0, 0.34, *braced, hips=0.01)),
        (0.52, cry(28.0, 20.0, 38.0, 0.20, *braced, hips=0.07, low=0.02)),
        (0.80, cry(24.0, 17.0, 32.0, 0.18, *braced, hips=0.06)),
        (0.98, cry(30.0, 21.0, 40.0, 0.22, *braced, hips=0.08, low=0.02)),
        (1.30, cry(13.0, 3.0, 8.0, 0.36, *braced, hips=0.04, turn=-6.0)),
        (1.50, cry(23.0, 18.0, 34.0, 0.20, *flung, hips=0.06, turn=-20.0)),
        (1.72, cry(19.0, 14.0, 26.0, 0.18, *flung, hips=0.06, turn=-18.0)),
        (1.95, cry(30.0, 23.0, 42.0, 0.24, *flung, hips=0.08, low=0.02, turn=-24.0)),
        (2.28, cry(27.0, 20.0, 38.0, 0.22, *flung, hips=0.08, turn=-22.0)),
        (2.52, cry(15.0, 5.0, 6.0, 0.32, *flung, hips=0.05, turn=-18.0)),
        (2.74, cry(20.0, 8.0, 8.0, 0.14, *flung, hips=0.06, turn=-20.0)),
        (2.96, cry(15.0, 5.0, 4.0, 0.32, *flung, hips=0.05, turn=-22.0)),
        (3.20, cry(19.0, 7.0, 6.0, 0.14, *flung, hips=0.06, turn=-24.0)),
    )


def pins():
    """At table, leant over its corner to him: the flower set in his coat, a pat, her hand left there."""

    def at_him(share, up=0.0):
        far = (0.54 * share + 0.27 * (1 - share), 0.82 * share + 0.40 * (1 - share))
        return (
            ("curl", "l", 30.0 - 12.0 * share, 0.0),
            ("curl", "r", 26.0, 0.0),
            *seated(6.0, 14.0),
            ("hips", (0.05 * share, 0.10 * share, 0.0)),
            *bent(24.0 * share, 26.0 * share, -6.0 * share),
            *headed(4.0 - 10.0 * share, 10.0 * share, -5.0),
            ("aim", "clavicle_l", (0.75, 0.10 + 0.55 * share, 0.10 + 0.12 * share)),
            (
                "hand",
                "l",
                (*far, 0.815 + 0.12 * share + up),
                (0.55, -0.35, -0.75),
                (0.45 * share + 0.1, 0.85, 0.15 * share),
            ),
            ("palm", "l", (0.1, 0.45 * share, -1.0 + 0.4 * share)),
            (
                "hand",
                "r",
                (-0.17, 0.42, 0.80),
                (-0.8, -0.5, -0.3),
                (0.50, 0.85, -0.1),
            ),
        )

    return 3.4, (
        (0.00, at_him(0.93, 0.03)),
        (0.45, at_him(1.0, 0.012)),
        (0.70, at_him(0.97, -0.006)),
        (0.95, at_him(1.0, 0.008)),
        (1.35, at_him(0.92, 0.03)),
        (2.10, at_him(0.86, 0.02)),
        (3.40, at_him(0.96, 0.01)),
    )


def proud():
    """At table, his chin down to see what she has set in his coat; then up, and nearer to her."""

    def sat(lean, turn, chin, aside, right):
        return (
            ("curl", "r", 30.0, 0.0),
            ("curl", "l", 30.0, 0.0),
            *seated(lean, turn),
            *headed(chin, aside, 3.0),
            ("hand", "r", right, (-0.75, -0.45, -0.25), (-0.12, 1.0, -0.12)),
            ("hand", "l", (0.13, 0.36, 0.800), (0.8, -0.4, -0.3), (-0.75, 0.65, -0.05)),
        )

    low, out = (-0.17, 0.34, 0.805), (-0.31, 0.43, 0.845)
    return 3.4, (
        (0.00, sat(-1.0, -10.0, 15.0, 4.0, low)),
        (0.90, sat(-2.0, -9.0, 17.0, 5.0, low)),
        (1.45, sat(1.0, -14.0, 1.0, -6.0, low)),
        (2.20, sat(9.0, -14.0, -1.0, -8.0, out)),
        (3.40, sat(14.0, -12.0, 0.0, -8.0, out)),
    )


def weathers():
    """Both arms round a stair's pier ahead of her: sees the sea come, is struck, her face away from it
    to her left and her legs taken; and comes up for air."""

    def held(up, aside, lean, tilt, head, legs, *arms, near=0.0):
        """`legs` how far they are swept to her left, 0 to 1; `head` its lean and its turn."""
        swept, trail = legs, 0.55 * legs
        return (
            *fingers(34.0),
            ("hips", (aside, near, -up)),
            ("aim", "thigh_l", (0.16 + 0.62 * swept, 0.20 - trail, -1.0)),
            ("aim", "calf_l", (0.08 + 0.75 * swept, -0.35 - trail, -0.90)),
            ("aim", "foot_l", (0.3 + 0.5 * swept, 0.8 - trail, -0.6)),
            ("aim", "thigh_r", (-0.16 + 0.70 * swept, 0.02 - trail, -1.0)),
            ("aim", "calf_r", (-0.06 + 0.85 * swept, -0.60 - trail, -0.75)),
            ("aim", "foot_r", (0.0 + 0.5 * swept, 0.7 - trail, -0.7)),
            ("lean", "pelvis", 0.3 * lean),
            *bent(0.7 * lean, 0.0, tilt),
            *headed(*head),
            ("aim", "clavicle_l", (0.75, 0.62, 0.10)),
            ("aim", "clavicle_r", (-0.75, 0.62, 0.10)),
            *arms,
        )

    left = ("hand", "l", (0.16, 0.52, 1.18), (0.85, 0.1, -0.35), (-0.35, 0.92, 0.10))
    right = ("hand", "r", (-0.16, 0.54, 1.10), (-0.85, 0.1, -0.35), (0.35, 0.92, 0.10))
    both = (left, ("palm", "l", (-1.0, 0.1, 0.0)), right, ("palm", "r", (1.0, 0.1, 0.0)))

    return 1.6, (
        (0.00, held(0.05, 0.00, 8.0, 0.0, (4.0, -34.0), 0.0, *both)),
        (0.24, held(0.12, 0.02, 14.0, 4.0, (8.0, -26.0), 0.15, *both)),
        (0.44, held(0.10, 0.14, 18.0, -10.0, (18.0, 34.0, -8.0), 0.80, *both)),
        (0.74, held(0.03, 0.19, 16.0, -16.0, (20.0, 42.0, -6.0), 1.0, *both)),
        (1.04, held(0.05, 0.16, 10.0, -10.0, (-10.0, 40.0, 4.0), 0.75, *both)),
        (1.60, held(0.07, 0.10, 6.0, -4.0, (-6.0, 26.0, 4.0), 0.45, *both)),
    )


def anchors():
    """An arm hooked round a pier at her left, the other out to him in the current: she is drawn out
    along it, all but loses him, and has him in to her."""

    def drawn(out, down, lean, aside, head, far, high, knee):
        """`out` how far toward him her hips go, `aside` how far she hangs from the pier."""
        return (
            ("curl", "l", 52.0, 0.0),
            ("curl", "r", 62.0, 0.0),
            ("hips", (-0.04 - 0.10 * aside, out, -down)),
            ("aim", "thigh_l", (0.26, 0.62 * knee + 0.10, -1.0)),
            ("aim", "calf_l", (0.05, -0.75 * knee, -1.0)),
            ("aim", "foot_l", (0.45, 1.0, -0.40)),
            ("aim", "thigh_r", (-0.24, 0.95 * knee + 0.18, -1.0)),
            ("aim", "calf_r", (-0.10, -0.30 * knee, -1.0)),
            ("aim", "foot_r", (-0.15, 1.0, -0.38)),
            ("lean", "pelvis", lean * 0.45),
            ("tilt", "pelvis", 5.0 * aside),
            *bent(lean * 0.55, 14.0 - 6.0 * aside, 13.0 * aside),
            *headed(*head),
            ("aim", "clavicle_l", (0.92, -0.10, 0.18)),
            ("aim", "clavicle_r", (-0.70, 0.72, 0.02)),
            ("hand", "l", (0.50, 0.24, 1.16), (0.55, -0.70, -0.30), (0.30, 0.95, 0.05)),
            ("palm", "l", (1.0, -0.2, 0.0)),
            ("hand", "r", (-0.12, far, high), (-0.85, -0.10, -0.45), (0.20, 0.96, -0.15)),
            ("palm", "r", (0.9, 0.0, -0.3)),
        )

    return 2.7, (
        (0.00, drawn(-0.02, 0.16, 26.0, 0.8, (-12.0, -6.0), 0.66, 0.92, 0.9)),
        (0.42, drawn(-0.12, 0.20, 14.0, 0.5, (-4.0, -8.0), 0.58, 0.98, 1.0)),
        (0.78, drawn(-0.08, 0.17, 20.0, 0.6, (-8.0, -6.0), 0.62, 0.94, 0.9)),
        (0.98, drawn(0.14, 0.22, 46.0, 1.4, (-24.0, -10.0), 0.76, 0.66, 0.8)),
        (1.24, drawn(0.12, 0.25, 42.0, 1.5, (-20.0, -4.0, 6.0), 0.75, 0.68, 0.9)),
        (1.72, drawn(-0.16, 0.26, 10.0, 0.6, (6.0, -8.0), 0.52, 0.96, 1.2)),
        (2.12, drawn(-0.22, 0.22, -4.0, 0.2, (12.0, -6.0), 0.36, 1.08, 1.1)),
        (2.70, drawn(-0.18, 0.14, 2.0, 0.0, (16.0, -8.0, 6.0), 0.26, 1.12, 0.8)),
    )


def towed():
    """Hung in the current by his right arm; under, and up again; then the stair is under his knees."""

    def in_it(up, ahead, lean, head, held, free, legs, turn=0.0):
        """`up` his hips' height over standing; `legs` 0 streaming behind him to 1 under him."""
        limbs = []
        for side, out, off in (("r", -1.0, 0.10), ("l", 1.0, -0.12)):
            bends = min(max(legs + off, 0.0), 1.0)
            limbs += [
                ("aim", "thigh_" + side, (out * 0.18, -0.95 + 1.75 * bends, -0.42 - 0.35 * bends)),
                ("aim", "calf_" + side, (out * 0.08, -1.0 + 0.35 * bends, -0.10 - 0.75 * bends)),
                ("aim", "foot_" + side, (out * 0.12, -0.80 + 1.4 * bends, -0.60)),
            ]
        return (
            ("curl", "r", 62.0, 0.0),
            ("curl", "l", 20.0, 0.0),
            ("hips", (0.0, ahead, up)),
            ("lean", "pelvis", 0.62 * lean),
            *limbs,
            *bent(0.38 * lean, turn),
            *headed(*head),
            ("aim", "clavicle_r", (-0.55, 0.65, 0.50)),
            ("aim", "clavicle_l", (0.85, 0.30, 0.15)),
            ("hand", "r", held, (-0.80, -0.30, -0.45), (0.15, 0.90, 0.35)),
            ("palm", "r", (0.8, 0.1, 0.3)),
            ("hand", "l", free, (0.85, -0.30, -0.35), (0.30, 0.80, -0.20)),
            ("palm", "l", (0.0, 0.1, -1.0)),
        )

    return 2.7, (
        (
            0.00,
            in_it(0.10, 0.0, 62.0, (-44.0, 6.0), (-0.10, 0.92, 1.30), (0.50, 0.50, 1.02), 0.1, 8.0),
        ),
        (
            0.42,
            in_it(
                0.13, 0.05, 56.0, (-40.0, 4.0), (-0.10, 0.90, 1.34), (0.46, 0.66, 1.08), 0.35, 4.0
            ),
        ),
        (
            0.80,
            in_it(
                0.10, 0.03, 60.0, (-42.0, 8.0), (-0.10, 0.90, 1.30), (0.52, 0.56, 1.02), 0.15, 6.0
            ),
        ),
        (
            1.00,
            in_it(
                -0.12, -0.10, 76.0, (-4.0, 26.0), (-0.08, 0.86, 1.14), (0.62, 0.22, 0.86), 0.0, 20.0
            ),
        ),
        (
            1.24,
            in_it(
                -0.08,
                -0.12,
                72.0,
                (-22.0, 18.0),
                (-0.08, 0.88, 1.16),
                (0.58, 0.44, 1.02),
                0.05,
                16.0,
            ),
        ),
        (
            1.70,
            in_it(
                -0.06, 0.02, 52.0, (-40.0, 4.0), (-0.10, 0.82, 1.26), (0.34, 0.74, 1.16), 0.7, 2.0
            ),
        ),
        (
            2.12,
            in_it(-0.16, 0.10, 34.0, (-30.0, 2.0), (-0.12, 0.60, 1.30), (0.20, 0.62, 1.24), 1.0),
        ),
        (
            2.70,
            in_it(-0.20, 0.14, 22.0, (-14.0, 0.0), (-0.12, 0.46, 1.26), (0.16, 0.48, 1.26), 1.0),
        ),
    )


def knelt(lean, low=0.42, apart=0.15):
    """On both knees, upright at 0.42 m lower than he stands, sunk to his heels at 0.58."""
    sits = (low - 0.42) / 0.16
    legs = []
    for side, out in (("l", 1.0), ("r", -1.0)):
        legs += [
            ("aim", "thigh_" + side, (out * apart, 0.08 + 0.75 * sits, -1.0 + 0.45 * sits)),
            ("aim", "calf_" + side, (out * 0.04, -1.0, -0.05)),
            ("aim", "foot_" + side, (out * 0.06, -1.0, -0.30)),
        ]
    return (
        ("hips", (0.0, -0.04 - 0.18 * sits, -low)),
        *legs,
        ("lean", "pelvis", lean * 0.4),
        *bent(lean * 0.6),
    )


def embraced():
    """On his knees, his face lifted between her hands; his arms close round her, his brow on hers."""

    def his(lean, chin, chest, tight, aside=0.0, low=0.44):
        near = 0.50 - 0.10 * tight
        return (
            *fingers(18.0),
            *knelt(lean, low),
            *headed(chin, 0.0, aside),
            ("aim", "clavicle_l", (0.80, 0.50, 0.06 + chest)),
            ("aim", "clavicle_r", (-0.80, 0.50, 0.04 + chest)),
            (
                "hand",
                "l",
                (0.20 - 0.08 * tight, near, 0.74),
                (0.85, -0.2, -0.4),
                (-0.65, 0.65, 0.1),
            ),
            ("palm", "l", (-0.7, -0.7, 0.0)),
            (
                "hand",
                "r",
                (-0.20 + 0.06 * tight, near, 0.66),
                (-0.85, -0.2, -0.4),
                (0.65, 0.6, 0.3),
            ),
            ("palm", "r", (0.7, -0.7, 0.0)),
        )

    return 3.4, (
        (0.00, his(12.0, 26.0, 0.20, 0.0, 4.0, 0.52)),
        (0.35, his(16.0, 16.0, 0.04, 0.2, 2.0, 0.50)),
        (0.75, his(11.0, 6.0, 0.24, 0.5, -2.0, 0.46)),
        (1.15, his(15.0, 10.0, 0.05, 0.9, -5.0, 0.45)),
        (1.55, his(13.0, 12.0, 0.18, 1.0, -6.0, 0.45)),
        (1.95, his(15.0, 13.0, 0.04, 1.0, -6.0, 0.45)),
        (2.40, his(12.0, 6.0, 0.16, 1.0, -4.0, 0.45)),
        (2.90, his(12.0, 2.0, 0.06, 0.9, -2.0, 0.45)),
        (3.40, his(11.0, 1.0, 0.12, 0.9, -2.0, 0.45)),
    )


def embraces():
    """Knelt before him with his face in her hands: she looks if he lives, then holds on to him."""

    def hers(lean, chin, chest, near, high, aside=0.0, low=0.42):
        return (
            *fingers(14.0),
            *knelt(lean, low, 0.10),
            *headed(chin, 0.0, aside),
            ("aim", "clavicle_l", (0.75, 0.55, 0.16 + chest)),
            ("aim", "clavicle_r", (-0.75, 0.55, 0.14 + chest)),
            # Her elbows out over his arms, which are round her.
            ("hand", "l", (0.10, near, high), (0.96, 0.20, -0.18), (-0.25, 0.45, 0.85)),
            ("palm", "l", (-1.0, 0.25, 0.0)),
            ("hand", "r", (-0.10, near, high + 0.01), (-0.96, 0.20, -0.18), (0.25, 0.45, 0.85)),
            ("palm", "r", (1.0, 0.25, 0.0)),
        )

    return 3.4, (
        (0.00, hers(16.0, 6.0, 0.10, 0.46, 0.98, 6.0, 0.44)),
        (0.40, hers(13.0, -2.0, 0.02, 0.45, 1.02, 8.0, 0.43)),
        (0.80, hers(15.0, -6.0, 0.16, 0.43, 1.05, 7.0)),
        (1.20, hers(18.0, -4.0, 0.03, 0.40, 1.06, 5.0)),
        (1.60, hers(17.0, -5.0, 0.14, 0.38, 1.07, 4.0)),
        (2.00, hers(18.0, -4.0, 0.02, 0.38, 1.07, 4.0)),
        (2.45, hers(15.0, -8.0, 0.14, 0.38, 1.06, 3.0)),
        (2.95, hers(14.0, -10.0, 0.04, 0.38, 1.05, 2.0)),
        (3.40, hers(14.0, -10.0, 0.10, 0.38, 1.05, 2.0)),
    )


def bars():
    """An officer between a man and a boat: his arm shot out across him, the other hand waves her on."""

    def stood(out, lean, turn, head, low, wave_to):
        away = (-0.42 - 0.33 * out, 0.36 + 0.26 * out, -1.0 + 1.02 * out)
        return (
            ("curl", "r", 20.0 - 10.0 * out, 0.0),
            ("curl", "l", 14.0, 0.0),
            ("hips", (0.0, 0.0, -0.02)),
            *feet(0.16, 0.06),
            *bent(lean, turn),
            *headed(*head),
            ("aim", "clavicle_r", (-0.88, 0.34, 0.04 + 0.12 * out)),
            ("aim", "upperarm_r", away),
            ("aim", "lowerarm_r", (away[0] - 0.12, away[1] + 0.05, away[2] + 0.06)),
            ("aim", "hand_r", (away[0] - 0.10, away[1], away[2] + 0.10)),
            ("palm", "r", (-0.4, 0.6, -0.7)),
            ("aim", "clavicle_l", (0.92, 0.12, 0.06 + 0.1 * wave_to[2])),
            ("hand", "l", low, (0.55, -0.65, -0.5), wave_to),
            ("palm", "l", (0.1, 0.9, 0.1)),
        )

    rest, up = (0.30, 0.16, 0.92), (0.44, 0.34, 1.34)
    return 3.6, (
        (0.00, stood(0.55, 3.0, 8.0, (0.0, 0.0, 0.0), rest, (0.2, 0.5, -0.8))),
        (0.30, stood(1.05, 7.0, -8.0, (2.0, -10.0, 0.0), rest, (0.2, 0.6, -0.6))),
        (0.70, stood(1.00, 6.0, -6.0, (0.0, -12.0, 4.0), rest, (0.2, 0.6, -0.6))),
        (1.15, stood(1.02, 5.0, -7.0, (3.0, -4.0, -4.0), up, (0.35, 0.35, 0.85))),
        (1.55, stood(1.00, 5.0, -4.0, (1.0, -14.0, 3.0), (0.50, 0.22, 1.24), (0.85, 0.1, 0.45))),
        (2.10, stood(1.00, 5.0, 2.0, (0.0, 12.0, 0.0), up, (0.35, 0.35, 0.85))),
        (2.60, stood(0.98, 5.0, 4.0, (1.0, 14.0, 0.0), (0.52, 0.18, 1.20), (0.9, 0.0, 0.40))),
        (3.10, stood(0.98, 5.0, -4.0, (2.0, -8.0, 0.0), (0.42, 0.20, 1.02), (0.6, 0.3, 0.1))),
        (3.60, stood(0.96, 5.0, -5.0, (2.0, -10.0, 0.0), rest, (0.2, 0.6, -0.6))),
    )


def barred():
    """An arm across his breast: he leans on it after her, sees what it is, and gives way to it."""

    def stood(lean, turn, head, left, step=0.0, fist=20.0):
        return (
            ("curl", "l", 22.0, 0.0),
            ("curl", "r", fist, 0.0),
            ("hips", (0.0, 0.05 * step, -0.02 - 0.03 * step)),
            *feet(0.13, 0.08 + 0.20 * step),
            *bent(lean, turn),
            *headed(*head),
            ("aim", "clavicle_l", (0.85, 0.40, 0.05)),
            ("hand", "l", left, (0.60, -0.35, -0.75), (0.35, 0.85, 0.1)),
            ("palm", "l", (-0.6, 0.1, -0.7)),
            ("aim", "upperarm_r", (-0.36, 0.10 + 0.05 * step, -1.0)),
            ("aim", "lowerarm_r", (-0.12, 0.42, -0.9)),
            ("aim", "hand_r", (-0.06, 0.45, -0.9)),
        )

    out, low = (0.40, 0.56, 1.16), (0.27, 0.22, 0.88)
    return 3.6, (
        (0.00, stood(8.0, 6.0, (0.0, 10.0, 0.0), out, 0.6)),
        (0.35, stood(17.0, 10.0, (-6.0, 6.0, 0.0), out, 1.0, 50.0)),
        (0.75, stood(13.0, 4.0, (-3.0, -14.0, 0.0), out, 0.9, 60.0)),
        (1.30, stood(9.0, 2.0, (0.0, -16.0, 3.0), out, 0.7, 40.0)),
        (1.80, stood(8.0, 10.0, (2.0, 14.0, 4.0), (0.42, 0.52, 1.10), 0.6)),
        (2.40, stood(5.0, 11.0, (4.0, 16.0, 6.0), (0.40, 0.46, 1.04), 0.4)),
        (3.00, stood(2.0, 9.0, (6.0, 14.0, 6.0), (0.33, 0.32, 0.94), 0.3)),
        (3.60, stood(1.0, 8.0, (7.0, 13.0, 6.0), low, 0.2)),
    )


def in_the_boat():
    """Her hand up in his as the boat goes; torn from it; then what it holds brought to her breast."""

    def after(
        sat,
        lean,
        chin,
        hand,
        shoulder,
        curl,
        bow=0.0,
        elbow=(-0.7, 0.3, -0.5),
        up=(0.02, 0.25, 0.95),
    ):
        return (
            ("curl", "r", curl, 0.0),
            ("curl", "l", ROUND_A_RAIL, 0.0),
            *seated(0.0),
            ("hips", (0.0, 0.03, 0.47 - sat)),
            *bent(lean + bow, 0.0, 6.0),
            *headed(chin),
            ("aim", "clavicle_r", (-0.75, 0.30, shoulder)),
            ("hand", "r", hand, elbow, up),
            ("palm", "r", (0.25, 1.0, -0.1)),
            ("hand", "l", (0.34, 0.22, 0.86), (0.75, -0.55, -0.25), (0.25, 0.95, -0.15)),
        )

    breast = ((-0.02, 0.20, 0.93), 0.15, 58.0)
    return 6.2, (
        (0.00, after(0.44, -4.0, -30.0, (-0.10, 0.34, 1.50), 0.50, 42.0)),
        (1.30, after(0.42, -5.0, -32.0, (-0.10, 0.34, 1.54), 0.60, 40.0)),
        (2.30, after(0.34, -7.0, -36.0, (-0.09, 0.32, 1.66), 0.60, 26.0)),
        (2.95, after(0.29, -8.0, -38.0, (-0.08, 0.30, 1.74), 0.60, 14.0)),
        (3.15, after(0.31, -6.0, -37.0, (-0.09, 0.31, 1.68), 0.60, 20.0)),
        (3.80, after(0.34, -4.0, -35.0, (-0.09, 0.32, 1.60), 0.55, 34.0)),
        (
            4.90,
            after(
                0.43,
                4.0,
                -26.0,
                breast[0],
                breast[1],
                breast[2],
                4.0,
                (-0.7, -0.2, -0.7),
                (0.75, 0.25, 0.55),
            ),
        ),
        (
            6.20,
            after(
                0.46,
                7.0,
                -25.0,
                breast[0],
                breast[1],
                breast[2],
                6.0,
                (-0.7, -0.2, -0.7),
                (0.75, 0.25, 0.55),
            ),
        ),
    )


def over_the_rail():
    """After her as far as he can reach, his hand torn open, shut on nothing, held out still."""

    def leant(over, hand, curl, head, hips=0.07, down=0.06, turn=16.0):
        return (
            ("curl", "l", ROUND_A_RAIL, 0.0),
            ("curl", "r", curl, 0.0),
            ("hips", (0.0, hips, -down)),
            *feet(0.12, 0.22),
            ("lean", "pelvis", over * 0.42),
            *bent(over * 0.58, turn),
            *headed(head, -5.0),
            ("aim", "clavicle_r", (-0.75, 0.75, -0.30)),
            ("hand", "l", (0.37, 0.556, 1.066), (0.75, -0.35, -0.45), (-0.10, 0.93, -0.25)),
            ("hand", "r", hand, (-0.6, -0.4, -0.5), (0.04, 0.62, -0.78)),
            ("palm", "r", (0.55, -0.7, -0.5)),
        )

    return 6.2, (
        (0.00, leant(50.0, (-0.10, 0.92, 0.78), 46.0, -14.0)),
        (1.30, leant(53.0, (-0.10, 0.94, 0.72), 46.0, -15.0)),
        (2.30, leant(62.0, (-0.09, 0.98, 0.58), 34.0, -18.0, 0.10, 0.05)),
        (2.95, leant(68.0, (-0.08, 0.98, 0.48), 16.0, -20.0, 0.12, 0.03, 20.0)),
        (3.15, leant(66.0, (-0.08, 0.98, 0.50), 6.0, -20.0, 0.12, 0.03, 20.0)),
        (3.75, leant(64.0, (-0.08, 0.96, 0.52), 40.0, -20.0, 0.11, 0.04)),
        (4.30, leant(62.0, (-0.09, 0.96, 0.54), 12.0, -20.0, 0.11, 0.04)),
        (6.20, leant(57.0, (-0.10, 0.92, 0.62), 22.0, -18.0, 0.09, 0.05)),
    )


def bereft():
    """At the rail with nobody's hand in his: it comes up, open, as far as his face; and sinks."""

    def stood(over, chin, hand, finger, curl, tilt=0.0, high=0.0):
        return (
            ("curl", "l", ROUND_A_RAIL, 0.0),
            ("curl", "r", curl, 0.0),
            ("hips", (0.0, 0.05, -0.02)),
            *feet(0.12, 0.18),
            ("lean", "pelvis", over * 0.4),
            *bent(over * 0.6),
            *headed(chin, 0.0, tilt),
            ("aim", "clavicle_r", (-0.9, 0.25, 0.05 + high)),
            ("aim", "clavicle_l", (0.9, 0.25, 0.05 + high)),
            ("hand", "l", (0.37, 0.52, 1.066), (0.75, -0.35, -0.45), (-0.10, 0.93, -0.25)),
            ("hand", "r", hand, (-0.75, -0.15, -0.75), finger),
            ("palm", "r", (0.15, 0.9, -0.25)),
        )

    up = (0.05, 0.12, 0.98)
    return 3.6, (
        (0.00, stood(40.0, -8.0, (-0.20, 0.66, 0.98), (0.05, 0.75, -0.55), 26.0)),
        (0.80, stood(34.0, -4.0, (-0.24, 0.52, 1.18), (0.05, 0.55, 0.60), 22.0, 2.0, 0.05)),
        (1.50, stood(30.0, -2.0, (-0.24, 0.42, 1.33), up, 16.0, 3.0, 0.08)),
        (2.10, stood(29.0, 0.0, (-0.23, 0.42, 1.34), up, 34.0, 4.0, 0.10)),
        (2.80, stood(31.0, 5.0, (-0.25, 0.47, 1.21), (0.10, 0.60, 0.70), 58.0, 3.0, 0.02)),
        (3.60, stood(32.0, 9.0, (-0.28, 0.52, 1.10), (0.10, 0.93, 0.05), 66.0, 2.0)),
    )


def keeps():
    """In the boat, what he gave her held to her lips in both hands; a breath that breaks, twice."""

    def held(lean, chin, high, off=0.0, tilt=3.0):
        return (
            ("curl", "l", 50.0, 0.0),
            ("curl", "r", 56.0, 0.0),
            *seated(lean),
            *headed(chin, 0.0, tilt),
            ("aim", "clavicle_l", (0.9, 0.30, 0.05 + high)),
            ("aim", "clavicle_r", (-0.9, 0.30, 0.05 + high)),
            (
                "cup",
                "r",
                (-0.060, 0.050 + off, -0.125 - off),
                (0.42, 0.10, 0.90),
                (0.75, -0.62, 0.0),
            ),
            (
                "cup",
                "l",
                (0.070, 0.062 + off, -0.170 - off),
                (-0.60, 0.12, 0.78),
                (-0.65, -0.72, 0.0),
            ),
        )

    return 4.2, (
        (0.00, held(10.0, -7.0, 0.02)),
        (0.80, held(8.0, -10.0, 0.14, 0.004)),
        (0.98, held(10.5, -6.0, 0.04)),
        (1.22, held(8.5, -8.0, 0.16, 0.004)),
        (1.46, held(11.0, -4.0, 0.03)),
        (2.40, held(10.0, -5.0, 0.08, 0.002, 5.0)),
        (3.10, held(12.0, 3.0, 0.02, 0.0, 6.0)),
        (4.20, held(13.0, 6.0, 0.00, 0.0, 6.0)),
    )


def flinches():
    """From his shovel round to the wall that bursts behind him, and down under his own arms."""

    def struck(down, lean, turn, head, left, right, open_=20.0, step=0.30):
        return (
            *fingers(open_),
            ("hips", (0.0, -0.06, -down)),
            *feet(0.16, step),
            ("lean", "pelvis", lean * 0.3),
            *bent(lean * 0.7, turn),
            *headed(*head),
            ("hand", "l", left, (0.8, 0.2, -0.4), (-0.5, 0.2, 0.85)),
            ("hand", "r", right, (-0.8, 0.2, -0.4), (0.4, 0.2, 0.90)),
        )

    return 1.2, (
        (
            0.00,
            struck(0.12, 26.0, -8.0, (-8.0, 0.0), (0.12, 0.60, 0.72), (-0.24, 0.14, 0.92), 82.0),
        ),
        (
            0.10,
            struck(0.10, 14.0, 18.0, (-10.0, 26.0), (0.20, 0.50, 0.98), (-0.26, 0.28, 1.06), 40.0),
        ),
        (0.26, struck(0.20, 22.0, 26.0, (8.0, 20.0), (0.10, 0.36, 1.46), (-0.18, 0.34, 1.40))),
        (
            0.52,
            struck(
                0.34, 44.0, 10.0, (16.0, -6.0), (0.12, 0.34, 1.28), (-0.12, 0.36, 1.26), 26.0, 0.36
            ),
        ),
        (
            0.85,
            struck(
                0.30, 38.0, -12.0, (0.0, -14.0), (0.16, 0.42, 1.16), (-0.18, 0.34, 1.20), 30.0, 0.40
            ),
        ),
        (
            1.20,
            struck(
                0.20,
                30.0,
                -16.0,
                (-12.0, -10.0),
                (0.20, 0.44, 1.06),
                (-0.24, 0.20, 1.06),
                36.0,
                0.34,
            ),
        ),
    )


def orders():
    """In at the door with it: a hand to the window's sill, the other arm flung to the side to go."""

    def stands(lean, turn, arm, head, curl=74.0, hips=0.05, weight=0.0):
        return (
            ("curl", "r", curl, curl),
            ("curl", "l", 30.0, 0.0),
            ("hips", (weight, hips, -0.02)),
            *feet(0.12, 0.20),
            *bent(lean, turn),
            *headed(*head),
            *arm,
            ("hand", "l", (0.34, 0.42, 1.12), (0.75, -0.45, -0.45), (0.05, 1.0, -0.10)),
        )

    def out(ahead, high, bend=0.02):
        return (
            ("aim", "clavicle_r", (-1.0, 0.40, 0.12)),
            ("aim", "upperarm_r", (-0.20 - bend, ahead, high)),
            ("aim", "lowerarm_r", (0.02 + bend, ahead, high + 0.03)),
            ("aim", "hand_r", (0.02 + bend, ahead, high - 0.02)),
        )

    drawn = (("hand", "r", (-0.24, 0.26, 1.24), (-0.85, -0.35, -0.35), (0.35, 0.85, 0.30)),)
    return 2.6, (
        (0.00, stands(10.0, 0.0, drawn, (-6.0, -6.0), 40.0, 0.02)),
        (0.24, stands(4.0, -12.0, drawn, (-6.0, 4.0), 50.0, 0.0, -0.02)),
        (0.44, stands(15.0, 20.0, out(1.0, 0.10), (-9.0, -14.0), 74.0, 0.10, 0.03)),
        (0.58, stands(12.0, 16.0, out(1.0, 0.02, 0.05), (-8.0, -12.0), 74.0, 0.08, 0.02)),
        (1.05, stands(13.0, 17.0, out(1.0, 0.04), (-9.0, -12.0), 74.0, 0.08, 0.02)),
        (1.35, stands(7.0, 4.0, drawn, (-7.0, -4.0), 60.0, 0.04, 0.0)),
        (1.62, stands(17.0, 24.0, out(1.0, 0.06), (-10.0, -16.0), 74.0, 0.11, 0.03)),
        (2.60, stands(14.0, 20.0, out(1.0, 0.0, 0.04), (-9.0, -14.0), 74.0, 0.09, 0.02)),
    )


def beckons():
    """Down a stair to those below: come up, an arm swept over and over from them to him."""

    def calls(lean, turn, hand, fingers_, head):
        return (
            ("curl", "l", 70.0, 0.0),
            ("curl", "r", 18.0, 0.0),
            ("hips", (0.02, 0.06, -0.08)),
            *feet(0.13, 0.26),
            ("lean", "pelvis", lean * 0.4),
            *bent(lean * 0.6, turn),
            *headed(*head),
            ("aim", "clavicle_r", (-0.8, 0.5, 0.15)),
            ("hand", "l", (0.34, 0.36, 1.06), (0.7, -0.5, -0.5), (0.0, 0.95, -0.2)),
            ("hand", "r", hand, (-0.85, -0.25, -0.45), fingers_),
        )

    low = calls(36.0, 14.0, (-0.24, 0.72, 0.86), (0.1, 0.85, -0.5), (-24.0, -8.0))
    high = calls(20.0, -14.0, (-0.26, 0.24, 1.44), (0.45, -0.1, 0.9), (-14.0, 8.0))
    return 1.24, ((0.00, low), (0.16, low), (0.52, high), (0.70, high), (1.24, low))


def rises():
    """To his feet in a boat, slowly, his cap off to what is gone."""

    def up(share, lean, chin, hand):
        lifted = 0.47 * (1.0 - share)
        legs = (
            ("aim", "thigh_l", (0.13, 1.0 - 0.94 * share, -0.04 - 0.96 * share)),
            ("aim", "calf_l", (0.03, -0.10 - 0.06 * share, -1.0)),
            ("aim", "foot_l", (0.2, 1.0, -0.42)),
            ("aim", "thigh_r", (-0.13, 1.0 - 1.04 * share, -0.04 - 0.96 * share)),
            ("aim", "calf_r", (-0.03, 0.06 - 0.16 * share, -1.0)),
            ("aim", "foot_r", (-0.2, 1.0, -0.42)),
        )
        return (
            *fingers(50.0),
            ("hips", (0.0, -0.05 + 0.05 * share, -lifted - 0.02)),
            *legs,
            *bent(lean),
            *headed(chin),
            ("hand", "l", (0.14, 0.30, 0.78 + 0.22 * share), (0.7, -0.5, -0.4), (-0.7, 0.6, 0.1)),
            ("hand", "r", hand, (-0.7, -0.4, -0.5), (0.7, 0.6, 0.2)),
        )

    return 3.6, (
        (0.00, up(0.0, 8.0, -4.0, (-0.12, 0.30, 0.78))),
        (0.70, up(0.05, 34.0, -16.0, (-0.14, 0.42, 0.82))),
        (1.60, up(0.85, 18.0, -6.0, (-0.10, 0.30, 0.96))),
        (2.20, up(1.0, 6.0, 0.0, (-0.06, 0.25, 1.04))),
        (3.60, up(1.0, 9.0, 24.0, (-0.04, 0.24, 1.06))),
    )


def bows():
    """In a boat, the head going down into the hands."""

    def sat(lean, chin, near):
        def face(side):
            out = 1.0 if side == "l" else -1.0
            off = (out * (0.075 - 0.030 * near), 0.17 - 0.12 * near, -0.30 + 0.20 * near)
            ways = (-out * 0.18, 0.06 + 0.2 * (1.0 - near), 1.0), (-out * 0.25, -1.0, 0.0)
            return ("cup", side, off, *ways)

        return (*fingers(20.0), *seated(lean), *headed(chin), face("l"), face("r"))

    return 3.0, (
        (0.00, sat(7.0, -6.0, 0.0)),
        (0.95, sat(12.0, 8.0, 0.55)),
        (1.70, sat(24.0, 24.0, 1.0)),
        (2.30, sat(29.0, 27.0, 1.0)),
        (3.00, sat(27.0, 25.0, 1.0)),
    )


def pitched():
    """Running, thrown on his hands as the deck breaks behind him; up on a knee, and looks back at it."""

    def legs(left, right):
        """Each a thigh's way, a calf's and a foot's, out from the middle."""
        return tuple(
            ("aim", part + side, (out * way[0], *way[1:]))
            for side, out, ways in (("l", 1.0, left), ("r", -1.0, right))
            for part, way in zip(("thigh_", "calf_", "foot_"), ways)
        )

    strides = ((0.08, 0.75, -1.0), (0.03, -0.25, -1.0), (0.1, 1.0, -0.4))
    pushes = ((0.08, -0.45, -1.0), (0.04, -0.95, -0.75), (0.1, 0.3, -1.0))
    kneels = ((0.14, 0.12, -1.0), (0.04, -1.0, -0.12), (0.08, -0.75, -0.55))
    trails = ((0.20, -0.42, -0.95), (0.08, -0.95, -0.40), (0.1, -0.2, -1.0))
    planted = ((0.30, 1.0, -0.22), (0.05, -0.08, -1.0), (0.2, 1.0, -0.36))

    def at(ahead, drop, trunk, head, left, right, *stood, open_=14.0):
        lean, turn, tilt = trunk
        return (
            *fingers(open_),
            ("hips", (0.0, ahead, -drop)),
            *legs(*stood),
            ("lean", "pelvis", 0.42 * lean),
            *bent(0.58 * lean, turn, tilt),
            *headed(*head),
            ("aim", "clavicle_l", (0.75, 0.50, 0.05)),
            ("aim", "clavicle_r", (-0.75, 0.50, 0.05)),
            ("hand", "l", *left),
            ("hand", "r", *right),
        )

    def deck(side, x, y):
        """A palm flat on it, that elbow out."""
        return ((side * x, y, 0.075), (side * 0.85, -0.35, 0.30), (side * 0.10, 0.95, 0.12))

    knee = ((0.10, 0.60, 0.58), (-0.80, -0.30, -0.30), (0.45, 0.80, -0.35))

    def air(side, x, y, z):
        return ((side * x, y, z), (side * 0.80, -0.35, -0.45), (side * 0.10, 0.75, 0.65))

    return 2.6, (
        (
            0.00,
            at(
                0.02,
                0.06,
                (12.0, 6.0, 0.0),
                (-4.0, 0.0),
                air(1, 0.30, 0.42, 1.18),
                air(-1, 0.34, 0.20, 1.10),
                strides,
                pushes,
            ),
        ),
        (
            0.20,
            at(
                0.20,
                0.20,
                (44.0, -8.0, 4.0),
                (-22.0, 0.0),
                air(1, 0.34, 0.86, 0.92),
                air(-1, 0.30, 0.92, 0.80),
                strides,
                trails,
            ),
        ),
        (
            0.44,
            at(
                0.36,
                0.43,
                (68.0, -4.0, 6.0),
                (-14.0, 0.0),
                deck(1, 0.30, 0.86),
                deck(-1, 0.28, 0.80),
                trails,
                kneels,
            ),
        ),
        (
            0.66,
            at(
                0.40,
                0.47,
                (76.0, 4.0, 2.0),
                (22.0, 4.0),
                deck(1, 0.30, 0.86),
                deck(-1, 0.28, 0.80),
                kneels,
                kneels,
            ),
        ),
        (
            0.95,
            at(
                0.36,
                0.45,
                (64.0, 14.0, 0.0),
                (-10.0, 34.0),
                deck(1, 0.30, 0.86),
                deck(-1, 0.28, 0.80),
                kneels,
                kneels,
            ),
        ),
        (
            1.35,
            at(
                0.26,
                0.42,
                (34.0, 40.0, -6.0),
                (-12.0, 58.0, 6.0),
                air(1, 0.56, 0.20, 0.92),
                knee,
                planted,
                kneels,
            ),
        ),
        (
            1.80,
            at(
                0.22,
                0.42,
                (24.0, 46.0, -8.0),
                (-10.0, 60.0, 6.0),
                air(1, 0.60, 0.04, 1.02),
                knee,
                planted,
                kneels,
            ),
        ),
        (
            2.60,
            at(
                0.24,
                0.41,
                (28.0, 42.0, -6.0),
                (-12.0, 58.0, 4.0),
                air(1, 0.56, 0.12, 0.98),
                knee,
                planted,
                kneels,
            ),
        ),
    )


def slips():
    """Torn off a rail, dropped on her front, and away feet first down a deck: clawing at its planks,
    reaching back up for who held her, then rolled off her front as it takes her. Laid to that deck."""

    def leg(side, out, thigh, calf):
        return (
            ("aim", "thigh_" + side, (out * thigh[0], *thigh[1:])),
            ("aim", "calf_" + side, (out * calf[0], *calf[1:])),
            ("aim", "foot_" + side, (out * 0.10, calf[1], calf[2] - 0.35)),
        )

    def prone(high, back, lean, arch, head, left, right, legs, roll=0.0, turn=0.0):
        return (
            ("curl", "l", left[3], 0.0),
            ("curl", "r", right[3], 0.0),
            ("hips", (0.0, -back, high - 0.94)),
            *(step for one in legs for step in one),
            ("lean", "pelvis", lean),
            ("tilt", "pelvis", roll),
            *bent(-arch, turn),
            ("lean", "neck_01", head * 0.45),
            ("lean", "head", head * 0.55),
            ("aim", "clavicle_l", (0.62, 0.75, 0.20)),
            ("aim", "clavicle_r", (-0.62, 0.75, 0.20)),
            ("hand", "l", left[0], (0.75, 0.10, left[1]), left[2]),
            ("palm", "l", (0.0, 0.25, -1.0)),
            ("hand", "r", right[0], (-0.75, 0.10, right[1]), right[2]),
            ("palm", "r", (0.0, 0.25, -1.0)),
        )

    straight = ((0.10, -1.0, -0.06), (0.03, -1.0, 0.06))
    trails = ((0.16, -1.0, -0.02), (0.05, -0.75, 0.66))
    drawn = ((0.42, -0.55, -0.12), (0.10, -1.0, 0.05))

    def claw(x, y, curl=30.0):
        return (x, y, 0.07), 0.25, (0.0, 1.0, -0.16), curl

    def reach(x, y, z, curl=8.0):
        return (x, y, z), -0.35, (0.0, 0.90, 0.40), curl

    low = 0.21
    return 3.0, (
        (
            0.00,
            prone(
                0.62,
                0.20,
                34.0,
                6.0,
                -30.0,
                reach(0.20, 0.42, 1.36),
                reach(-0.18, 0.46, 1.30),
                (
                    leg("l", 1.0, (0.12, -0.25, -1.0), (0.05, -1.0, -0.30)),
                    leg("r", -1.0, (0.14, 0.10, -1.0), (0.05, -1.0, -0.45)),
                ),
            ),
        ),
        (
            0.26,
            prone(
                low,
                0.42,
                82.0,
                10.0,
                -26.0,
                claw(0.26, 0.52),
                claw(-0.24, 0.56),
                (leg("l", 1.0, *straight), leg("r", -1.0, *trails)),
            ),
        ),
        (
            0.62,
            prone(
                low,
                0.42,
                80.0,
                22.0,
                -44.0,
                claw(0.24, 0.40, 48.0),
                reach(-0.12, 0.62, 0.52),
                (leg("l", 1.0, *drawn), leg("r", -1.0, *straight)),
                0.0,
                8.0,
            ),
        ),
        (
            1.05,
            prone(
                low,
                0.42,
                80.0,
                24.0,
                -46.0,
                reach(0.14, 0.62, 0.50),
                claw(-0.26, 0.38, 50.0),
                (leg("l", 1.0, *straight), leg("r", -1.0, *drawn)),
                0.0,
                -10.0,
            ),
        ),
        (
            1.50,
            prone(
                low,
                0.42,
                82.0,
                14.0,
                -36.0,
                claw(0.28, 0.50, 40.0),
                claw(-0.22, 0.54, 36.0),
                (leg("l", 1.0, *trails), leg("r", -1.0, *straight)),
                8.0,
                4.0,
            ),
        ),
        (
            2.05,
            prone(
                low + 0.03,
                0.42,
                80.0,
                16.0,
                -34.0,
                reach(0.30, 0.50, 0.44),
                claw(-0.30, 0.46),
                (leg("l", 1.0, *drawn), leg("r", -1.0, *trails)),
                26.0,
                14.0,
            ),
        ),
        (
            3.00,
            prone(
                low + 0.05,
                0.42,
                82.0,
                6.0,
                -18.0,
                reach(0.34, 0.42, 0.40),
                claw(-0.36, 0.40),
                (leg("l", 1.0, *trails), leg("r", -1.0, *straight)),
                44.0,
                20.0,
            ),
        ),
    )


def lays():
    """Knelt at a boat's side, what he gave her at her lips; then down to the water, and let go."""

    def knelt(over, chin, turn=0.0, tilt=0.0, hips=0.05, down=0.45):
        thighs = (
            (side, out, ("aim", "thigh_" + side, (out * 0.10, 0.10, -1.0))) for side, out in OUT
        )
        legs = [
            pose
            for side, out, thigh in thighs
            for pose in (
                thigh,
                ("aim", "calf_" + side, (out * 0.02, -1.0, -0.04)),
                ("aim", "foot_" + side, (0.0, -0.70, -0.70)),
            )
        ]
        return (
            ("hips", (0.0, hips, -down)),
            *legs,
            ("lean", "pelvis", over * 0.30),
            *bent(over * 0.70, turn, tilt),
            *headed(chin, -turn * 0.6, 2.0),
            ("hand", "l", (0.34, 0.435, 0.625), (0.75, -0.45, -0.35), (-0.25, 0.95, -0.10)),
        )

    def kissed(over, chin, off=0.0):
        return (
            ("curl", "l", ROUND_A_RAIL, 0.0),
            ("curl", "r", 54.0, 0.0),
            *knelt(over, chin),
            ("aim", "clavicle_r", (-0.9, 0.40, 0.05)),
            (
                "cup",
                "r",
                (-0.045, 0.060 + off, -0.120 - off),
                (0.42, 0.15, 0.90),
                (0.70, -0.70, 0.0),
            ),
        )

    def reached(over, chin, hand, curl, ways=(0.05, 0.45, -0.90), hips=0.10):
        return (
            ("curl", "l", ROUND_A_RAIL, 0.0),
            ("curl", "r", curl, 0.0),
            *knelt(over, chin, 16.0, 12.0, hips, 0.44),
            ("aim", "clavicle_r", (-0.62, 0.75, -0.42)),
            ("hand", "r", hand, (-0.75, -0.10, 0.10), ways),
            ("palm", "r", (0.75, -0.55, -0.25)),
        )

    return 6.0, (
        (0.00, kissed(26.0, 8.0)),
        (0.70, kissed(28.0, 11.0, 0.002)),
        (1.15, kissed(30.0, 9.0, 0.020)),
        (1.75, reached(48.0, -4.0, (-0.10, 0.66, 0.52), 48.0, (0.10, 0.75, -0.60))),
        (2.50, reached(62.0, -14.0, (-0.09, 0.78, 0.22), 46.0)),
        (2.95, reached(65.0, -16.0, (-0.09, 0.80, 0.16), 42.0)),
        (3.30, reached(65.0, -16.0, (-0.09, 0.80, 0.17), 12.0)),
        (3.90, reached(63.0, -17.0, (-0.10, 0.80, 0.22), 9.0)),
        (4.80, reached(60.0, -18.0, (-0.11, 0.78, 0.27), 22.0)),
        (6.00, reached(57.0, -18.0, (-0.12, 0.76, 0.31), 34.0)),
    )


def rows():
    """At an oar in a boat, his back to where she goes: the pull, and forward for the next; a loop."""

    def pulled(lean, near, high):
        return (
            *fingers(68.0),
            *seated(0.0),
            ("lean", "pelvis", lean * 0.45),
            *bent(lean * 0.55),
            *headed(-lean * 0.55),
            ("aim", "clavicle_l", (0.85, 0.15 + 0.012 * lean, 0.04)),
            ("aim", "clavicle_r", (-0.85, 0.15 + 0.012 * lean, 0.04)),
            ("hand", "l", (0.15, near, high), (0.75, -0.55, -0.35), (-0.12, 0.86, 0.10)),
            ("hand", "r", (-0.15, near, high), (-0.75, -0.55, -0.35), (0.12, 0.86, 0.10)),
            ("palm", "l", (0.0, -0.1, -1.0)),
            ("palm", "r", (0.0, -0.1, -1.0)),
        )

    stroke = (
        (0.00, pulled(26.0, 0.60, 0.90)),
        (0.24, pulled(23.0, 0.57, 1.00)),
        (0.70, pulled(2.0, 0.40, 1.02)),
        (1.10, pulled(-14.0, 0.25, 0.98)),
        (1.34, pulled(-16.0, 0.24, 0.86)),
        (1.62, pulled(-9.0, 0.30, 0.82)),
        (2.30, pulled(16.0, 0.52, 0.82)),
        (2.75, pulled(27.0, 0.61, 0.84)),
    )
    # Told from the stroke before to the one after: what comes late in it comes round.
    seconds = 3.0
    before, after = (stroke[-2:], stroke[:3])
    round_ = (
        *((at - seconds, pose) for at, pose in before),
        *stroke,
        *((at + seconds, pose) for at, pose in after),
    )
    return seconds, round_


# Which way each side of a body is out of it.
OUT = (("l", 1.0), ("r", -1.0))


# One held still, for the fingers alone: a hand brought to a thing takes them from it (`shape`).
def shape(by, straight=0.0):
    return lambda: (0.1, ((0.0, (("curl", "l", by, straight), ("curl", "r", by, straight))),) * 1)


ACTS = {
    "Hails": hails,
    "Pins": pins,
    "Proud": proud,
    "Weathers": weathers,
    "Anchors": anchors,
    "Towed": towed,
    "Embraced": embraced,
    "Embraces": embraces,
    "Bars": bars,
    "Barred": barred,
    "InTheBoat": in_the_boat,
    "OverTheRail": over_the_rail,
    "Bereft": bereft,
    "Keeps": keeps,
    "Flinches": flinches,
    "Pitched": pitched,
    "Slips": slips,
    "Orders": orders,
    "Beckons": beckons,
    "Rises": rises,
    "Bows": bows,
    "Lays": lays,
    "Rows": rows,
    "HandFlat": shape(6.0),
    "HandWraps": shape((46.0, 50.0, 34.0)),
    "HandFist": shape(82.0),
    "HandPinches": shape((52.0, 34.0, 18.0)),
}


def late(bone):
    if bone.rsplit("_", 2)[0] in (*film_moves.FINGERS, "thumb"):
        return FINGERS_LATE
    return LATE.get(bone, LATE.get(bone.rsplit("_", 1)[0], 0.0))


def eased(times, rows, at):
    """Through every row, each of its numbers level where it turns back (Fritsch and Carlson)."""
    if len(times) == 1:
        return rows[0]
    long = np.diff(times)[:, None]
    slope = np.diff(rows, axis=0) / long
    level = np.zeros_like(rows)
    if len(times) > 2:
        a, b = slope[:-1], slope[1:]
        first, second = 2 * long[1:] + long[:-1], long[1:] + 2 * long[:-1]
        with np.errstate(divide="ignore", invalid="ignore"):
            mean = (first + second) / (first / a + second / b)
        level[1:-1] = np.where(a * b > 0.0, mean, 0.0)
    at = min(max(at, times[0]), times[-1])
    k = min(int(np.searchsorted(times, at, side="right")) - 1, len(times) - 2)
    h = times[k + 1] - times[k]
    t = (at - times[k]) / h
    return (
        rows[k] * (1 + 2 * t) * (1 - t) ** 2
        + level[k] * h * t * (1 - t) ** 2
        + rows[k + 1] * t * t * (3 - 2 * t)
        + level[k + 1] * h * t * t * (t - 1)
    )


def solved(rig, told):
    """Every bone's turn and his hips' place, posed so."""
    film_moves.pose(rig, told)
    turns = {bone.name: np.array(bone.rotation_quaternion) for bone in rig.pose.bones}
    return turns, np.array(rig.pose.bones["pelvis"].location)


def put(rig, times, poses, at):
    """The rig as it is `at` seconds in."""
    for bone in rig.pose.bones:
        rows = [poses[0][0][bone.name]]
        for turns, _ in poses[1:]:
            row = turns[bone.name]
            rows.append(-row if np.dot(row, rows[-1]) < 0.0 else row)
        now = eased(times, np.array(rows), at - late(bone.name))
        bone.rotation_quaternion = Quaternion(now).normalized()
    places = np.array([place for _, place in poses])
    rig.pose.bones["pelvis"].location = eased(times, places, at)


def keyed(rig, name):
    seconds, keys = ACTS[name]()
    times = np.array([at for at, _ in keys])
    return seconds, times, [solved(rig, told) for _, told in keys]


def acts(rig):
    """Every one an action of the file."""
    assert not set(ACTS) & (set(film_moves.ROUNDS) | film_moves.GAMES)
    bpy.context.scene.render.fps = FPS
    # All solved before any is laid down: Blender plays the rig's action over the next one's poses.
    rig.animation_data.action = None
    told = {name: keyed(rig, name) for name in ACTS}
    for name, (seconds, times, poses) in told.items():
        made = film_moves.action(rig, name)
        for frame in range(math.ceil(seconds * FPS) + 1):
            put(rig, times, poses, frame / FPS)
            film_moves.key(rig, frame)
        film_moves.whole(made)
    rig.animation_data.action = None
    film_moves.rest(rig)
    print("acts: " + " ".join(ACTS))


def show(rig, name, at):
    """The rig so many seconds into one, to look at."""
    _, times, poses = keyed(rig, name)
    put(rig, times, poses, at)
    bpy.context.view_layer.update()
