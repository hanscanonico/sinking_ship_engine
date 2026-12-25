"""A figure's face in motion, for the film's close shots (ADR 0400): run by tools/figures/film.py.

The figures are MakeHuman's (assets/SOURCES.md), and so are the ways their faces move: its
expression targets, CC0, which MPFB carries. The figures' files have lost the base mesh's own
numbering, so the same human is made again here, each target laid on it, and what it moves found
again on the figure by place. Teeth and a tongue, MakeHuman's too, are fitted the same way, as
parts of their own that only the film's people wear.
"""

import json
import math
import os

import bpy
import numpy as np
from mathutils import Matrix, Vector, bvhtree, kdtree

# Metres, the crown of a figure's bare head.
HEIGHT = 1.70

# MakeHuman's macros, as the port built each figure (its tools/figures/person.py).
MACRO = dict(
    gender=1.0,
    age=0.56,
    muscle=0.55,
    weight=0.5,
    height=0.5,
    proportions=0.5,
    cupsize=0.5,
    firmness=0.5,
)
RACE = dict(asian=0.0, caucasian=1.0, african=0.0)
FIGURES = {
    "person": dict(),
    "stout": dict(age=0.75, weight=1.0, muscle=0.35, proportions=0.35),
    "slight": dict(age=0.42, weight=0.15, muscle=0.35, proportions=0.6),
    "broad": dict(age=0.5, weight=0.7, muscle=0.95, proportions=0.45),
    "woman": dict(gender=0.0, age=0.52, muscle=0.45, weight=0.48),
    "fuller": dict(gender=0.0, age=0.75, muscle=0.35, weight=1.0, proportions=0.35),
    "slender": dict(gender=0.0, age=0.38, muscle=0.4, weight=0.1, proportions=0.65),
}

# What each way of a face is the sum of: the target's name and its share.
WAYS = {
    "MouthOpen": (("mouth-open", 1.0),),
    "MouthWide": (("mouth-retraction", 1.0),),
    "MouthRound": (("mouth-pursing", 0.7), ("mouth-protusion", 0.5)),
    "LipsPressed": (("mouth-compression", 1.0),),
    "MouthDown": (("mouth-depression", 1.0),),
    "Smile": (("mouth-corner-puller", 1.0), ("mouth-upward-retraction", 0.25)),
    "Grimace": (
        ("mouth-upward-retraction", 0.8),
        ("nose-left-elevation", 0.7),
        ("nose-right-elevation", 0.7),
    ),
    # A cry at the top of his lungs: the jaw let down past where a word takes it, the teeth bared.
    # A lip raised or drawn back by more folds over itself at its corner.
    "Screams": (
        ("mouth-open", 1.25),
        ("mouth-upward-retraction", 0.15),
        ("mouth-retraction", 0.1),
        ("nose-left-elevation", 0.5),
        ("nose-right-elevation", 0.5),
    ),
    "EyesWide": (("eye-left-opened-up", 1.0), ("eye-right-opened-up", 1.0)),
    "EyesShut": (("eye-left-closure", 1.0), ("eye-right-closure", 1.0)),
    "EyesSlit": (("eye-left-slit", 1.0), ("eye-right-slit", 1.0)),
    "BrowsUp": (("eyebrows-left-up", 1.0), ("eyebrows-right-up", 1.0)),
    "BrowsGrieved": (("eyebrows-left-inner-up", 1.0), ("eyebrows-right-inner-up", 1.0)),
    "BrowsDown": (("eyebrows-left-down", 1.0), ("eyebrows-right-down", 1.0)),
}
# One of the film's own faces over its figure's build, worn whole and for good: MakeHuman's modelling
# targets and their shares, "{}" for each side. As built the hero had a long lip, a heavy chin and a
# needle of a nose, and was another man from every side.
SCULPTED = "Sculpted"
SCULPTS = {
    "person": {
        "nose/nose-scale-vert-decr": 0.35,
        "nose/nose-scale-depth-decr": 0.35,
        "nose/nose-width1-decr": 0.30,
        "nose/nose-hump-decr": 0.20,
        "nose/nose-point-width-decr": 0.20,
        "eyes/{}-eye-scale-incr": 0.70,
        "eyes/{}-eye-push1-in": 0.20,
        "eyebrows/eyebrows-trans-forward": 0.28,
        "eyebrows/eyebrows-trans-down": 0.25,
        "cheek/{}-cheek-inner-decr": 0.35,
        "cheek/{}-cheek-bones-incr": 0.55,
        "cheek/{}-cheek-volume-decr": 0.40,
        "head/head-fat-decr": 0.25,
        "chin/chin-cleft-incr": 0.30,
        "chin/chin-jaw-drop-incr": 0.25,
        "chin/chin-prominent-incr": 0.25,
        "chin/chin-width-decr": 0.45,
        "chin/chin-height-decr": 0.20,
        "mouth/mouth-angles-down": 0.35,
        "mouth/mouth-scale-horiz-decr": 0.15,
        "mouth/mouth-cupidsbow-incr": 0.40,
        "mouth/mouth-lowerlip-volume-decr": 0.20,
    },
}
# What lies on a brow and must go with it.
SCULPTED_HAIR = ("HairSlick", "HairSlickLocks", "HairSlickSoakedLocks")
# Degrees an eye turns at a look's full weight, to its owner's left and up.
LOOKS = {
    "LookLeft": (24.0, 0.0),
    "LookRight": (-24.0, 0.0),
    "LookUp": (0.0, 18.0),
    "LookDown": (0.0, -18.0),
}

WORN = {
    "eyes": ("Eyes", "eyes/low-poly/low-poly.mhclo"),
    "brows": ("Eyebrows", "eyebrows/eyebrow001/eyebrow001.mhclo"),
    "lashes": ("Eyelashes", "eyelashes/eyelashes01/eyelashes01.mhclo"),
    "teeth": ("Teeth", "teeth/teeth_base/teeth_base.mhclo"),
    "tongue": ("Tongue", "tongue/tongue01/tongue01.mhclo"),
}
MOUTH = {"Teeth": "teeth", "Tongue": "tongue"}

# Metres from the middle of the teeth, across, ahead and up: the chin, which goes as the jaw does.
CHIN = ((-0.020, 0.020), (-0.060, 0.006), (-0.054, -0.028))
# A tongue at rest: how much of its width and height, and metres back and up: down behind the teeth,
# or a mouth wide open shows a slab of it from lip to lip.
TONGUE_WIDE, TONGUE_HIGH, TONGUE_BACK, TONGUE_UP = 0.86, 0.60, 0.008, -0.004
# The share of their width the back teeth are drawn in by.
TEETH_IN = 0.15
# How square a tooth's biting corners are: 2 is round.
SQUARE = 5.0
# Metres over which the gums part, upper from lower.
GUMS_PART = 0.004
# Of how a tooth takes the light, what is its row's and not its own, and metres from the foremost back
# to the middle that row bends round: each lit as a ball of its own, a smile was a string of beads.
ROWS, ROWS_BEHIND = 0.7, 0.028
# Metres under where the lips meet that the upper front teeth bite, and the lower: MakeHuman hangs
# both so high that a parted mouth shows the lower ones alone.
BITES = (0.0024, 0.0004)
# Metres each way from the same middle within which the mouth's own lining lies; the ways, ahead and
# up for one aside, that an eye may see a cheek from, and that it may see a face from; how many rows
# of faces in from what is seen at rest are the lips; and the most times the lining is drawn in,
# and what shows its back, a millimetre each.
MOUTHS = (0.050, 0.060, 0.055)
ASIDE = [(ahead, up) for ahead in (-0.2, 0.0, 0.2, 0.45) for up in (-0.4, -0.15, 0.0, 0.15, 0.4)]
ALL_ROUND = [(ahead, up) for ahead in (-0.2, 0.0, 0.5, 1.0, 2.0, 9.0) for up in (-1.0, 0.0, 1.0)]
LIPS, DRAWN_IN, BACKS_IN = 2, 10, 4

# The base mesh's own vertices at a mouth's left corner, over it and under it; metres in from there
# over which the lips come to part, out from there and from their seam over which they are held.
CORNER = (11942, 7122)
PARTS_OVER, HELD_OUT, HELD_UP = 0.0085, 0.0070, (0.005, 0.014)

# Metres: a vertex this near another in the two builds is the same one.
SAME = 4e-4
# Metres under which a way moves nothing worth keeping.
STILL = 2e-5


def points(mesh):
    out = np.empty(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", out)
    return out.reshape(-1, 3)


def shown(obj):
    """Its vertices in the world with its shape keys as they stand."""
    mixed = obj.shape_key_add(name="mixed", from_mix=True) if obj.data.shape_keys else None
    if mixed is None:
        found = points(obj.data)
    else:
        found = np.empty(len(obj.data.vertices) * 3)
        mixed.data.foreach_get("co", found)
        found = found.reshape(-1, 3)
        obj.shape_key_remove(mixed)
    turn = np.array(obj.matrix_world)
    return found @ turn[:3, :3].T + turn[:3, 3]


def similarity(from_points, to_points):
    """Scale, turn and shift bringing one set of points onto another (Umeyama)."""
    a, b = from_points.mean(0), to_points.mean(0)
    x, y = from_points - a, to_points - b
    u, s, vt = np.linalg.svd(y.T @ x / len(x))
    flip = np.diag([1.0, 1.0, np.sign(np.linalg.det(u @ vt))])
    turn = u @ flip @ vt
    scale = np.trace(np.diag(s) @ flip) / (x**2).sum(1).mean()
    return scale, turn, b - scale * turn @ a


class Human:
    """MakeHuman's own human of a figure's build, before and after it was made the figure."""

    def __init__(self, figure):
        from bl_ext.user_default.mpfb.services.clothesservice import ClothesService
        from bl_ext.user_default.mpfb.services.humanservice import HumanService
        from bl_ext.user_default.mpfb.services.locationservice import LocationService
        from bl_ext.user_default.mpfb.services.rigservice import RigService
        from bl_ext.user_default.mpfb.services.targetservice import TargetService

        before = set(bpy.data.objects)
        macro = dict(MACRO, race=dict(RACE))
        macro.update(FIGURES[figure])
        base = HumanService.create_human(
            mask_helpers=True,
            detailed_helpers=True,
            extra_vertex_groups=True,
            feet_on_ground=True,
            scale=0.1,
            macro_detail_dict=macro,
        )
        bpy.context.view_layer.update()
        pack = LocationService.get_user_data()
        worn = {}
        for name, (kind, path) in WORN.items():
            worn[name] = HumanService.add_mhclo_asset(
                os.path.join(pack, *path.split("/")),
                base,
                asset_type=kind,
                subdiv_levels=0,
                material_type="MAKESKIN",
            )
        bpy.context.view_layer.update()
        self.meshes = {
            name: [tuple(face.vertices) for face in obj.data.polygons] for name, obj in worn.items()
        }
        self.uvs = {
            name: [tuple(loop.uv) for loop in obj.data.uv_layers.active.data]
            for name, obj in worn.items()
        }
        self.meshes["skin"] = [tuple(face.vertices) for face in base.data.polygons]
        rest = {"skin": shown(base), **{name: shown(obj) for name, obj in worn.items()}}
        kept = LocationService.get_mpfb_data("targets")
        units = os.path.join(kept, "expression", "units", "caucasian")
        ways = {
            way: [(os.path.join(units, target), share) for target, share in targets]
            for way, targets in WAYS.items()
        }
        if figure in SCULPTS:
            ways[SCULPTED] = [
                (os.path.join(kept, *target.format(side).split("/")), share)
                for target, share in SCULPTS[figure].items()
                for side in ("lr" if "{}" in target else "l")
            ]
        self.moved = {}
        for way, targets in ways.items():
            keys = [
                TargetService.load_target(base, target + ".target.gz", weight=share, name="way")
                for target, share in targets
            ]
            for one, (_, share) in zip(keys, targets):
                # A key's weight stops at 1 unless it is told of more.
                one.slider_max = max(one.slider_max, share)
                one.value = share
            for obj in worn.values():
                ClothesService.fit_clothes_to_human(obj, base, set_parent=False)
            bpy.context.view_layer.update()
            self.moved[way] = {
                "skin": shown(base) - rest["skin"],
                **{name: shown(obj) - rest[name] for name, obj in worn.items()},
            }
            for key in keys:
                base.shape_key_remove(key)
        for way, (across, up) in LOOKS.items():
            self.moved[way] = {"eyes": turned_eyes(rest["eyes"], across, up) - rest["eyes"]}

        # The figure's own build: a T-pose made its rest, then the sim's height.
        body = ~helpers(base)
        rig = HumanService.add_builtin_rig(base, "game_engine", import_weights=True)
        poses = LocationService.get_mpfb_data("poses")
        with open(os.path.join(poses, "game_engine_fk", "t-pose.json")) as file:
            pose = json.load(file)
        bpy.ops.object.select_all(action="DESELECT")
        rig.select_set(True)
        bpy.context.view_layer.objects.active = rig
        bpy.ops.object.mode_set(mode="POSE")
        RigService.set_pose_from_dict(rig, pose, from_rest_pose=True)
        bpy.ops.object.mode_set(mode="OBJECT")
        RigService.apply_pose_as_rest_pose(rig)
        bpy.context.view_layer.update()
        made = shown(base)
        made *= HEIGHT / made[body][:, 2].max()
        head = base.vertex_groups["head"].index
        firm = np.array(
            [
                any(group.group == head and group.weight > 0.999 for group in vertex.groups)
                for vertex in base.data.vertices
            ]
        )
        firm &= body
        scale, turn, shift = similarity(rest["skin"][firm], made[firm])
        off = np.abs(scale * rest["skin"][firm] @ turn.T + shift - made[firm]).max()
        print("faces: the head carried over to %.2f mm" % (off * 1000.0))
        # Everything on the head goes as the head does; the skin's own places are as posed.
        self.rest = {name: scale * at @ turn.T + shift for name, at in rest.items()}
        self.rest["skin"] = made
        for name in list(self.moved):
            self.moved[name] = {part: scale * by @ turn.T for part, by in self.moved[name].items()}
        self.body = body
        for obj in [obj for obj in bpy.data.objects if obj not in before]:
            bpy.data.objects.remove(obj, do_unlink=True)


def helpers(base):
    names = {group.index: group.name for group in base.vertex_groups}
    return np.array(
        [
            any(names[group.group] in ("HelperGeometry", "JointCubes") for group in vertex.groups)
            for vertex in base.data.vertices
        ]
    )


def turned_eyes(at, across, up):
    """Both balls turned about their own middles."""
    out = at.copy()
    for side in (at[:, 0] > 0.0, at[:, 0] <= 0.0):
        ball = at[side]
        # The sphere through them, by least squares.
        lines = np.column_stack([2.0 * ball, np.ones(len(ball))])
        middle = np.linalg.lstsq(lines, (ball**2).sum(1), rcond=None)[0][:3]
        # He looks along -Y with his left at +X.
        turn = Matrix.Rotation(math.radians(across), 3, "Z") @ Matrix.Rotation(
            math.radians(-up), 3, "X"
        )
        out[side] = (ball - middle) @ np.array(turn).T + middle
    return out


def tree_over(places):
    tree = kdtree.KDTree(len(places))
    for index, at in enumerate(places):
        tree.insert(Vector(at), index)
    tree.balance()
    return tree


def key(obj, way, by):
    """A shape key of what moves, or none."""
    old = obj.data.shape_keys.key_blocks.get(way) if obj.data.shape_keys else None
    if old is not None:
        obj.shape_key_remove(old)
    if np.abs(by).max(initial=0.0) < STILL:
        return
    if obj.data.shape_keys is None:
        obj.shape_key_add(name="Basis", from_mix=False)
    made = obj.shape_key_add(name=way, from_mix=False)
    back = np.array(obj.matrix_world.inverted())[:3, :3]
    made.data.foreach_set("co", (points(obj.data) + by @ back.T).ravel())
    made.value = 0.0


def material(name):
    return bpy.data.materials.get(name) or bpy.data.materials.new(name)


def single(places, faces):
    """Which places are each tooth's, one by one: the gums, one piece for both jaws, are left out."""
    owner = np.arange(len(places))

    def root(index):
        while owner[index] != index:
            owner[index] = owner[owner[index]]
            index = owner[index]
        return index

    for face in faces:
        for index in face[1:]:
            owner[root(index)] = root(face[0])
    roots = np.array([root(index) for index in range(len(places))])
    return sorted([roots == one for one in set(roots)], key=lambda one: one.sum())[:-1]


def squared(places, teeth):
    """Each tooth's corners filled out where it bites: rounded off, they part in dark wedges."""
    middles = np.array([places[one].mean(0) for one in teeth])
    slope, foot = np.polyfit(middles[:, 1], middles[:, 2], 1)
    low = middles[:, 2] < foot + slope * middles[:, 1]
    centre = middles.mean(0)
    for jaw_of in (low, ~low):
        row = np.nonzero(jaw_of)[0]
        off = middles[row] - centre
        row = row[np.argsort(np.arctan2(off[:, 0], -off[:, 1]))]
        for at, index in enumerate(row):
            before, after = row[max(at - 1, 0)], row[min(at + 1, len(row) - 1)]
            along = (middles[after] - middles[before]) * (1.0, 1.0, 0.0)
            along /= np.linalg.norm(along)
            own = places[teeth[index]]
            across = (own - middles[index]) @ along
            wide = np.abs(across).max()
            bites = 1.0 if low[index] else -1.0
            belly = np.median(own[np.abs(across) > 0.9 * wide, 2])
            down = (own[:, 2] - belly) * bites
            deep = max(down.max(), 1e-6)
            u, v = across / wide, np.maximum(down, 0.0) / deep
            round_ = np.hypot(u, v)
            square = (np.abs(u) ** SQUARE + v**SQUARE) ** (1.0 / SQUARE)
            grows = np.where(v > 0.0, round_ / np.maximum(square, 1e-6), 1.0)
            own = own + np.outer(across * (grows - 1.0), along)
            own[:, 2] += np.maximum(down, 0.0) * (grows - 1.0) * bites
            places[teeth[index]] = own


def lower(places, teeth):
    """How far each of the teeth is the lower jaw's: a tooth whole, the gums by the plane teeth meet in."""
    middles = np.array([places[one].mean(0) for one in teeth])
    slope, foot = np.polyfit(middles[:, 1], middles[:, 2], 1)
    over = places[:, 2] - (foot + slope * places[:, 1])
    share = np.clip(0.5 - over / GUMS_PART, 0.0, 1.0)
    for one, middle in zip(teeth, middles):
        share[one] = float(middle[2] < foot + slope * middle[1])
    return share


def jaw(human, way):
    """The turn and the shift the chin's skin makes in a way, as one stiff piece; none if it lies still."""
    by = human.moved[way].get("skin")
    if by is None:
        return None
    at = human.rest["skin"]
    off = at - human.rest["teeth"].mean(0)
    chin = human.body.copy()
    for axis, (low, high) in enumerate(CHIN):
        chin &= (off[:, axis] > low) & (off[:, axis] < high)
    if np.abs(by[chin]).max(initial=0.0) < STILL:
        return None
    _, turn, _ = similarity(at[chin], at[chin] + by[chin])
    return turn, (at[chin] + by[chin]).mean(0) - turn @ at[chin].mean(0)


def lips_meet(human):
    """The height of the seam between the lips: the top of what goes down with the jaw before the teeth."""
    at, falls = human.rest["skin"], human.moved["MouthOpen"]["skin"][:, 2]
    teeth = human.rest["teeth"]
    off = at - teeth.mean(0)
    lips = human.body & (np.abs(off[:, 0]) < 0.006) & (np.abs(off[:, 2]) < 0.03)
    lips &= at[:, 1] < teeth[:, 1].min() - 0.0045
    return at[lips & (falls < 0.5 * falls[lips].min()), 2].max()


def bite(human):
    """The lower teeth and the tongue carried by the jaw: MPFB's own fit leaves them where they lie."""
    at = human.rest["tongue"]
    foot = np.array([at[:, 0].mean(), at[:, 1].mean(), at[:, 2].min()])
    human.rest["tongue"] = (
        foot + (at - foot) * (TONGUE_WIDE, 1.0, TONGUE_HIGH) + (0.0, TONGUE_BACK, TONGUE_UP)
    )
    teeth = human.rest["teeth"]
    # Narrower toward the back than MPFB fits them: they came out at the corners of a smile.
    behind = np.clip((teeth[:, 1] - teeth[:, 1].min() - 0.003) / 0.020, 0.0, 1.0)
    centre = teeth[:, 0].mean()
    teeth[:, 0] = centre + (teeth[:, 0] - centre) * (1.0 - TEETH_IN * behind)
    singly = single(teeth, human.meshes["teeth"])
    squared(teeth, singly)
    low = lower(teeth, singly)
    seam, front = lips_meet(human), teeth[:, 1].min() + 0.008
    fronts = [one for one in singly if teeth[one, 1].mean() < front]
    uppers = min(teeth[one, 2].min() for one in fronts if low[one].mean() < 0.5)
    lowers = max(teeth[one, 2].max() for one in fronts if low[one].mean() >= 0.5)
    shifts = seam - BITES[0] - uppers, seam - BITES[1] - lowers
    teeth[:, 2] += shifts[0] * (1.0 - low) + shifts[1] * low
    print("faces: teeth let down by %.1f and %.1f mm" % tuple(-1000 * by for by in shifts))
    for way, moved in human.moved.items():
        found = jaw(human, way) if way != SCULPTED else None
        for part, places, goes in (
            ("teeth", teeth, low[:, None]),
            ("tongue", human.rest["tongue"], True),
        ):
            if part in moved:
                moved[part] = np.zeros_like(places)
                if found is not None:
                    turn, shift = found
                    moved[part] = (places @ turn.T + shift - places) * goes
    print("faces: %d of %d of the teeth go with the jaw" % ((low > 0.5).sum(), len(low)))


def seal(human):
    """The lips' corners kept shut in every way of the mouth, and less and less from there in.

    MakeHuman parts them right up to the corner, and a mouth ajar showed a red slit at its far end.
    """
    at = human.rest["skin"]
    corner = np.abs(at[list(CORNER), 0]).mean() - 0.0008
    seam, front = at[list(CORNER), 2].mean(), human.rest["teeth"][:, 1].min() + 0.008
    aside, up = np.abs(at[:, 0]), np.abs(at[:, 2] - seam)
    inward = np.clip((corner - aside) / PARTS_OVER, 0.0, 1.0)
    outward = np.clip((aside - corner) / HELD_OUT, 0.0, 1.0)
    share = (1.0 - inward * inward * (3.0 - 2.0 * inward)) * (1.0 - outward)
    share *= 1.0 - np.clip((up - HELD_UP[0]) / (HELD_UP[1] - HELD_UP[0]), 0.0, 1.0)
    share *= human.body & (at[:, 1] < front)
    held = np.nonzero(share)[0]
    lips = human.body & (up < 0.0035) & (at[:, 1] < front) & (aside < corner + HELD_OUT)
    for moved in human.moved.values():
        by = moved.get("skin")
        if by is None or np.abs(by[held]).max(initial=0.0) < STILL:
            continue
        goes = by.copy()
        for index in held:
            near = lips & (np.abs(at[:, 0] - at[index, 0]) < 0.0015)
            if near.any():
                goes[index] += (by[near].mean(0) - by[index]) * share[index]
        moved["skin"] = goes
    print("faces: lips held shut %.1f mm from the middle out" % (1000.0 * (corner - PARTS_OVER)))


def line(human):
    """The mouth's lining kept out of sight in every way of the face: a jaw dropped sends it through a cheek."""
    at = human.rest["skin"]
    middle = human.rest["teeth"].mean(0)
    faces = [face for face in human.meshes["skin"] if human.body[list(face)].all()]
    centres = np.array([at[list(face)].mean(0) for face in faces]) - middle
    near = np.nonzero((np.abs(centres) < MOUTHS).all(1))[0]

    def seen(places, which, ways, by_its_back=False):
        """Those of the faces that an eye sees from one of the ways: to the side, ahead and up."""
        tree = bvhtree.BVHTree.FromPolygons(places.tolist(), faces)
        found = []
        for face in which:
            corners = places[list(faces[face])]
            centre = corners.mean(0)
            side = 1.0 if centre[0] > middle[0] else -1.0
            spots = [Vector(spot) for spot in (centre, *(centre + (corners - centre) * 0.9))]
            looks = [Vector((side, -ahead, up)).normalized() for ahead, up in ways]
            if by_its_back:
                out = np.cross(corners[2] - corners[0], corners[-1] - corners[1])
                looks = [look for look in looks if out @ look < -0.2 * np.linalg.norm(out)]
            if any(
                tree.ray_cast(spot + look * 0.3, -look, 0.31)[2] == face
                for look in looks
                for spot in spots
            ):
                found.append(face)
        return found

    lips = np.zeros(len(at), bool)
    lips[[index for face in seen(at, near, ALL_ROUND) for index in faces[face]]] = True
    for _ in range(LIPS):
        rows = [index for face in near if lips[list(faces[face])].any() for index in faces[face]]
        lips[rows] = True
    hidden = [face for face in near if not lips[list(faces[face])].any()]
    # An eyelid's edge and a nostril's show their backs at rest.
    turned = set(seen(at, near, ASIDE, by_its_back=True))
    whole = [face for face in near if face not in turned]

    def draw_in(ways):
        """What shows of it in some ways at once, drawn in as part of the first of them."""
        by = sum(human.moved[way]["skin"] * share for way, share in ways.items())
        goes = at + by
        out = first = seen(goes, hidden, ASIDE)
        for _ in range(DRAWN_IN):
            if not out:
                break
            drawn = np.unique([index for face in out for index in faces[face]])
            goes[drawn, 0] -= np.sign(goes[drawn, 0] - middle[0]) * 0.0015
            out = seen(goes, hidden, ASIDE)
        # What is seen still is seen between the lips, where it may be.
        between = np.unique([index for face in out for index in faces[face]]).astype(int)
        goes[between] = (at + by)[between]
        # What shows its back is out through a cheek, a lip's own rows too: in by a little, or not at all.
        lay, backs = goes.copy(), seen(goes, whole, ASIDE, by_its_back=True)
        for _ in range(BACKS_IN):
            if not backs:
                break
            drawn = np.unique([index for face in backs for index in faces[face]])
            goes[drawn, 0] -= np.sign(goes[drawn, 0] - middle[0]) * 0.001
            backs = seen(goes, whole, ASIDE, by_its_back=True)
        left = np.unique([index for face in backs for index in faces[face]]).astype(int)
        goes[left] = lay[left]
        human.moved[next(iter(ways))]["skin"] += goes - at - by
        if first:
            drawn = len(set(first) - set(out))
            print("faces: %s, %d of the lining drawn in" % (" and ".join(ways), drawn))

    for way, moved in human.moved.items():
        if "skin" in moved:
            draw_in({way: 1.0})
    for other in ("MouthWide", "MouthRound", "Grimace"):
        draw_in({"MouthOpen": 1.0, other: 0.5})


def lit_in_rows(mesh):
    """Its teeth's normals led toward their row's: what looks into the mouth keeps its own."""
    at = points(mesh)
    out = at - (at[:, 0].mean(), at[:, 1].min() + ROWS_BEHIND, 0.0)
    out[:, 2] = 0.0
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    own = np.array([normal.vector for normal in mesh.vertex_normals])
    share = ROWS * np.clip(((own * out).sum(1, keepdims=True) + 0.35) * 2.2, 0.0, 1.0)
    led = own * (1.0 - share) + out * share
    mesh.normals_split_custom_set_from_vertices(led / np.linalg.norm(led, axis=1, keepdims=True))


def mouth(name, part, human, rig):
    """Teeth or a tongue, hung on the head."""
    old = bpy.data.objects.get(name)
    if old is not None:
        bpy.data.objects.remove(old, do_unlink=True)
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(at) for at in human.rest[part]], [], human.meshes[part])
    layer = mesh.uv_layers.new(name="UVMap")
    for loop, uv in zip(layer.data, human.uvs[part]):
        loop.uv = uv
    mesh.shade_smooth()
    if name == "Teeth":
        lit_in_rows(mesh)
    mesh.materials.append(material(name))
    obj = bpy.data.objects.new(name, mesh)
    mesh.name = name
    bpy.context.scene.collection.objects.link(obj)
    obj.parent = rig
    obj.modifiers.new("Armature", "ARMATURE").object = rig
    obj.vertex_groups.new(name="head").add(range(len(mesh.vertices)), 1.0, "REPLACE")
    for way, parts in human.moved.items():
        if part in parts:
            key(obj, way, parts[part])
    return obj


def move_faces(figure, rig):
    human = Human(figure)
    bite(human)
    seal(human)
    line(human)
    parts = ["skin", "eyes", "brows", "lashes"]
    places = np.concatenate([human.rest[part] for part in parts])
    # A helper's place is no skin's.
    kept = np.concatenate(
        [human.body] + [np.ones(len(human.rest[part]), bool) for part in parts[1:]]
    )
    index = np.nonzero(kept)[0]
    tree = tree_over(places[index])
    skin = np.nonzero(human.body)[0]
    skins = tree_over(human.rest["skin"][skin])
    for name in ("Body", "Moustache", "BrowLocks", "MoustacheLocks", *SCULPTED_HAIR):
        obj = bpy.data.objects.get(name)
        if obj is None:
            continue
        turn = np.array(obj.matrix_world)
        at = points(obj.data) @ turn[:3, :3].T + turn[:3, 3]
        if name == "Body":
            found = [tree.find(Vector(place)) for place in at]
            near = np.array([index[one[1]] for one in found])
            off = np.array([one[2] for one in found])
            lost = (off > SAME) & (at[:, 2] > 1.5)
            print(
                "faces: %s, %d of %d not found again (%d on the head), the rest to %.3f mm"
                % (name, (off > SAME).sum(), len(at), lost.sum(), off[off <= SAME].max() * 1000.0)
            )
            shares = [(near, np.where(off <= SAME, 1.0, 0.0))]
        else:
            # What stands on the skin goes with the skin under it.
            nears = [skins.find_n(Vector(place), 4) for place in at]
            weights = np.array([[1.0 / max(one[2], 1e-4) for one in near] for near in nears])
            weights /= weights.sum(1, keepdims=True)
            shares = [
                (np.array([skin[near[rank][1]] for near in nears]), weights[:, rank])
                for rank in range(4)
            ]
        for way, moved in human.moved.items():
            if name in SCULPTED_HAIR and way != SCULPTED:
                continue
            by = np.concatenate(
                [moved.get(part, np.zeros_like(human.rest[part])) for part in parts]
            )
            key(obj, way, sum(by[near] * share[:, None] for near, share in shares))
    for name, part in MOUTH.items():
        mouth(name, part, human, rig)
    print("faces: %s moves %s" % (figure, " ".join(human.moved)))
