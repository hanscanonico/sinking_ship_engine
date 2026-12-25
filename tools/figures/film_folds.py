"""How what the film's people wear folds: cloth draped on a bending limb, laid out on one picture.

    blender -b --factory-startup -P tools/figures/film_folds.py -- FOLDER NAME   # one piece, 2 min
    python tools/figures/film_folds.py FOLDER                                    # the picture, of all

The picture (assets/textures/garment_folds/folds.png, linear) holds a garment's slopes in R and G and
how open it lies to the light in B, on the map figure_shading.rs lays every garment out on: metres
round a limb and along it. `PIECES` is what coat.wgsl reads it by.
"""

import math
import sys
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parents[2] / "assets/textures/garment_folds/folds.png"
TAU = 2 * math.pi

# Metres to a texel, the picture's texels, how many round an island go on past its edges.
TEXEL = 0.0024
SIZE = (1024, 512)
GUTTER = 8
# Of each: metres round it, from where to where along it, how much deeper than draped, its corner.
PIECES = {
    "trunk": (1.037, (0.705, 1.475), 1.5, (0, 0)),
    "leg_l": (0.40, (0.055, 0.965), 1.5, (448, 0)),
    "leg_r": (0.40, (0.055, 0.965), 1.5, (632, 0)),
    "sleeve_l": (0.36, (0.195, 0.655), 1.15, (816, 0)),
    "sleeve_r": (0.36, (0.195, 0.655), 1.15, (816, 208)),
}
# The slope a full channel stands for.
STEEPEST = 1.6
# Metres over which a draped cloth's own form is told from its folds.
FORM = 0.024


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Limb:
    """A tube round a line up +Z, laid out by its turn from +Y and by how far along it is."""

    def __init__(self, round_m, along, cell, half):
        self.nu = round(round_m / cell)
        self.nv = round((along[1] - along[0]) / cell) + 1
        self.turn = np.arange(self.nu) / self.nu * TAU
        self.along = np.linspace(along[0], along[1], self.nv)
        self.half = half

    def at(self):
        t, a = np.meshgrid(self.turn, self.along)
        rx, ry = self.half(a, t)
        return np.stack([np.sin(t) * rx, np.cos(t) * ry, a], -1)

    def cut(self, longer, free):
        """As it was cut: `longer` times its worn length where it is `free`, 0 to 1 by how far along."""
        a = self.along
        steps = np.diff(a) * (1 + (longer - 1) * free(0.5 * (a[1:] + a[:-1])))
        p = self.at()
        p[..., 2] = (a[-1] - np.concatenate([np.cumsum(steps[::-1])[::-1], [0.0]]))[:, None]
        return p

    def mesh(self, name, points):
        import bpy

        nu, nv = self.nu, self.nv
        me = bpy.data.meshes.new(name)
        # Faced outward: a body turned inside out draws the cloth into it.
        faces = [
            (j * nu + i, (j + 1) * nu + i, (j + 1) * nu + (i + 1) % nu, j * nu + (i + 1) % nu)
            for j in range(nv - 1)
            for i in range(nu)
        ]
        me.from_pydata(points.reshape(-1, 3).tolist(), [], faces)
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def group(ob, name, weights):
    g = ob.vertex_groups.new(name=name)
    for i, w in enumerate(np.asarray(weights, float).reshape(-1)):
        if w > 1e-4:
            g.add([i], float(min(w, 1.0)), "REPLACE")


def rig(bones):
    import bpy

    arm = bpy.data.armatures.new("rig")
    ob = bpy.data.objects.new("rig", arm)
    bpy.context.scene.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    last = None
    for name, a, b in bones:
        e = arm.edit_bones.new(name)
        e.head, e.tail, e.roll = (0, 0, a), (0, 0, b), 0.0
        e.parent = last
        last = e
    bpy.ops.object.mode_set(mode="POSE")
    return ob


def skinned(ob, to, weights):
    for name, w in weights.items():
        group(ob, name, w)
    ob.modifiers.new("rig", "ARMATURE").object = to


def key(rigged, bone, frame, turn=(0, 0, 0), move=(0, 0, 0)):
    """Turned about the world's axes through its head, degrees, and moved along them."""
    from mathutils import Euler, Vector

    pb = rigged.pose.bones[bone]
    rest = pb.bone.matrix_local.to_3x3()
    pb.rotation_mode = "QUATERNION"
    turned = rest.inverted() @ Euler([math.radians(v) for v in turn]).to_matrix() @ rest
    pb.rotation_quaternion = turned.to_quaternion()
    pb.location = rest.inverted() @ Vector(move)
    pb.keyframe_insert("rotation_quaternion", frame=frame)
    pb.keyframe_insert("location", frame=frame)


def drape(limb, cloth, cut, pins, frames, stiff, gravity=(0, 0, -9.81), goes=None):
    """`stiff` as wool against bending; pinned where `pins` is 1, and there drawn to `goes`."""
    import bpy

    cloth.shape_key_add(name="Basis")
    if goes is not None:
        drawn = cloth.shape_key_add(name="drawn")
        drawn.data.foreach_set("co", goes.reshape(-1))
        for f, v in ((1, 0.0), (6, 0.0), (45, 1.0)):
            drawn.value = v
            drawn.keyframe_insert("value", frame=f)
    k = cloth.shape_key_add(name="cut")
    k.data.foreach_set("co", cut.reshape(-1))
    k.value = 0.0
    group(cloth, "pins", pins)
    m = cloth.modifiers.new("cloth", "CLOTH")
    s = m.settings
    s.quality, s.mass = 10, 0.25
    s.tension_stiffness = s.compression_stiffness = 18.0
    s.shear_stiffness = 7.0
    s.bending_model, s.bending_stiffness = "ANGULAR", stiff
    s.tension_damping = s.compression_damping = 8.0
    s.shear_damping, s.bending_damping, s.air_damping = 5.0, 1.0, 2.0
    s.vertex_group_mass, s.pin_stiffness = "pins", 6.0
    s.rest_shape_key = k
    c = m.collision_settings
    c.collision_quality, c.distance_min, c.friction = 4, 0.0025, 6.0
    c.use_self_collision, c.self_distance_min, c.self_friction = True, 0.0025, 4.0
    m.point_cache.frame_start, m.point_cache.frame_end = 1, frames
    scene = bpy.context.scene
    scene.gravity = gravity
    scene.frame_start, scene.frame_end, scene.render.fps = 1, frames, 30
    for f in range(1, frames + 1):
        scene.frame_set(f)
    me = cloth.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    out = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", out)
    return out.reshape(limb.nv, limb.nu, 3)


def solid(ob):
    ob.modifiers.new("stops", "COLLISION")
    ob.collision.thickness_outer = 0.004
    ob.collision.thickness_inner = 0.02
    ob.collision.cloth_friction = 10.0


def begun(limb, seed):
    import bpy

    bpy.ops.wm.read_factory_settings(use_empty=True)
    points = limb.at()
    # Where it buckles is a matter of chance, the same each time.
    off = np.random.default_rng(seed).normal(0, 0.0004, points.shape)
    return points, limb.mesh("cloth", points + off)


def sleeve(bend, twist, push, thin, seed):
    """From the shoulder on; its crook a quarter round from its top."""
    elbow = 0.43
    (round_m, along, *_) = PIECES["sleeve_l"]
    tube = Limb(round_m, along, 0.0055, lambda a, t: (np.full_like(a, 0.0573),) * 2)
    thick = ([0.1, 0.40, 0.45, 0.76], [0.047, 0.043, 0.041, 0.031])
    arm = Limb(round_m, (0.10, 0.76), 0.012, lambda a, t: (thin * np.interp(a, *thick),) * 2)
    points, cloth = begun(tube, seed)
    bones = rig([("upper", 0.1, elbow), ("lower", elbow, 0.7), ("cuff", 0.7, 0.75)])
    low = smooth(elbow - 0.05, elbow + 0.05, points[..., 2])
    held = smooth(0.640, 0.650, points[..., 2])
    skinned(cloth, bones, {"upper": 1 - low, "lower": low * (1 - held), "cuff": low * held})
    ap = arm.at()
    body = arm.mesh("arm", ap)
    al = smooth(elbow - 0.035, elbow + 0.035, ap[..., 2])
    skinned(body, bones, {"upper": 1 - al, "lower": al})
    solid(body)
    for f, k in ((1, 0.0), (6, 0.0), (45, 1.0)):
        key(bones, "upper", f)
        key(bones, "lower", f, turn=(0, bend * k, 0))
        key(bones, "cuff", f, turn=(0, 0, twist * k), move=(0, 0, -push * k))
    cut = tube.cut(1.06, lambda a: smooth(0.205, 0.235, a) * smooth(0.645, 0.625, a))
    pins = np.maximum(smooth(0.212, 0.200, points[..., 2]), held)
    return drape(tube, cloth, cut, pins, 75, 500.0, gravity=(6.0, 3.0, 2.0))


def leg(bend, hips, twist, seed):
    """From the boot up to the hip, its front +Y and its fork -X."""
    knee, hip = 0.494, 0.88
    (round_m, along, *_) = PIECES["leg_l"]
    wide = ([0.05, 0.3, 0.5, 0.7, 0.92], [0.062, 0.062, 0.064, 0.073, 0.084])
    tube = Limb(round_m, along, 0.0068, lambda a, t: (np.interp(a, *wide),) * 2)
    thick = ([0, 0.1, 0.3, 0.45, 0.5, 0.7, 0.93], [0.050, 0.043, 0.047, 0.050, 0.052, 0.062, 0.074])

    def flesh(a, t):
        r = np.interp(a, *thick)
        # The boot's toe before it.
        return r, r + 0.05 * np.maximum(np.cos(t), 0) * smooth(0.11, 0.05, a)

    inner = Limb(round_m, (0.0, 0.98), 0.013, flesh)
    points, cloth = begun(tube, seed)
    bones = rig([("hips", 1.0, hip), ("thigh", hip, knee), ("calf", knee, 0.03)])

    def share(z, soft):
        low = smooth(knee + 0.06 * soft, knee - 0.06 * soft, z)
        top = smooth(hip - 0.05 * soft, hip + 0.05 * soft, z)
        return {"hips": top, "thigh": (1 - low) * (1 - top), "calf": low}

    skinned(cloth, bones, share(points[..., 2], 1.0))
    ip = inner.at()
    body = inner.mesh("flesh", ip)
    skinned(body, bones, share(ip[..., 2], 0.77))
    solid(body)
    for f, k in ((1, 0.0), (8, 0.0), (45, 1.0)):
        key(bones, "hips", f)
        key(bones, "thigh", f, turn=(hips * k, -4 * k, twist * k))
        key(bones, "calf", f, turn=(-bend * k, 0, 0))
    cut = tube.cut(1.055, lambda a: smooth(0.055, 0.09, a) * smooth(0.95, 0.91, a))
    inward = np.cos(np.arctan2(points[..., 0], points[..., 1]) + TAU / 4)
    fork = smooth(0.86, 0.90, points[..., 2]) * smooth(0.80, 0.97, inward)
    pins = np.maximum(smooth(0.935, 0.955, points[..., 2]), fork)
    return drape(tube, cloth, cut, pins, 80, 80.0)


def pits_of(turn, up):
    """Where arms let down press what is worn in at the pits, 0 to 1."""
    return smooth(1.0, 0.45, np.hypot((np.abs(turn) - TAU / 4) / 0.42, (up - 1.30) / 0.055))


def trunk(lean, side, twist, seed):
    """Its front +Y; buttoned once, from the shoulders down past the hips."""
    (round_m, along, *_) = PIECES["trunk"]
    form = ([0.70, 0.90, 1.03, 1.25, 1.36, 1.42, 1.48], [1.04, 1.02, 0.95, 1.0, 0.98, 0.86, 0.62])
    within = ([0.68, 0.9, 1.03, 1.25, 1.36, 1.48], [0.88, 0.90, 0.88, 0.93, 0.96, 0.97])

    def half(a, t):
        k = np.interp(a, *form)
        return 0.192 * k, 0.137 * k

    tube = Limb(round_m, along, 0.0078, half)
    inner = Limb(
        round_m, (0.68, 1.48), 0.017, lambda a, t: [h * np.interp(a, *within) for h in half(a, t)]
    )
    points, cloth = begun(tube, seed)
    bones = rig([("hips", 0.70, 1.0), ("waist", 1.0, 1.14), ("chest", 1.14, 1.48)])

    def share(z):
        up, top = smooth(0.95, 1.07, z), smooth(1.08, 1.20, z)
        return {"hips": 1 - up, "waist": up * (1 - top), "chest": up * top}

    skinned(cloth, bones, share(points[..., 2]))
    ip = inner.at()
    body = inner.mesh("flesh", ip)
    skinned(body, bones, share(ip[..., 2]))
    solid(body)
    turn = np.arctan2(points[..., 0], points[..., 1])
    pits = pits_of(turn, points[..., 2])
    button = smooth(1.0, 0.4, np.hypot(turn / 0.10, (points[..., 2] - 1.03) / 0.016))
    out = np.stack([np.sin(turn), np.cos(turn), np.zeros_like(turn)], -1)
    drawn = points - out * (0.013 * pits + 0.010 * button)[..., None]
    drawn[..., 2] -= 0.030 * pits
    for f, k in ((1, 0.0), (6, 0.0), (45, 1.0)):
        half_way = (-lean * 0.5 * k, side * 0.5 * k, twist * 0.5 * k)
        key(bones, "hips", f)
        key(bones, "waist", f, turn=half_way)
        key(bones, "chest", f, turn=half_way)
    cut = tube.cut(1.05, lambda a: smooth(1.40, 1.36, a))
    pins = np.maximum(smooth(1.40, 1.43, points[..., 2]), np.maximum(pits, button))
    return drape(tube, cloth, cut, pins, 85, 60.0, goes=drawn)


DRAPED = {
    "trunk": lambda: trunk(14, 9, 14, 5),
    "leg_l": lambda: leg(30, 24, 8, 3),
    "leg_r": lambda: leg(44, 38, -9, 4),
    "sleeve_l": lambda: sleeve(55, 8, 0.024, 0.86, 1),
    "sleeve_r": lambda: sleeve(74, -12, 0.014, 0.80, 2),
}


def blurred(p, round_cells, along_cells):
    """Gaussian: wrapped round the limb, carried straight on past its ends."""
    f = np.fft.fftfreq(p.shape[1])
    k = np.exp(-2 * (np.pi * f * round_cells) ** 2).reshape(1, -1, *[1] * (p.ndim - 2))
    p = np.fft.ifft(np.fft.fft(p, axis=1) * k, axis=1).real
    r = int(3 * along_cells) + 1
    w = np.exp(-0.5 * (np.arange(-r, r + 1) / along_cells) ** 2)
    q = np.concatenate([2 * p[:1] - p[r:0:-1], p, 2 * p[-1:] - p[-2 : -r - 2 : -1]])
    return sum(wi * q[i : i + p.shape[0]] for i, wi in enumerate(w / w.sum()))


def folds_of(name, draped):
    """Metres it stands off its own smooth form, a row a texel, its top first."""
    round_m, along, deeper, _ = PIECES[name]
    nv, nu = draped.shape[:2]
    cell_u, cell_v = round_m / nu, (along[1] - along[0]) / (nv - 1)
    form = blurred(draped, FORM / cell_u, FORM / cell_v)
    round_it = np.roll(form, -1, 1) - np.roll(form, 1, 1)
    out = np.cross(round_it, np.gradient(form, axis=0))
    out /= np.linalg.norm(out, axis=-1, keepdims=True)
    # A cell's own shiver is the solver's, not the cloth's.
    high = blurred(((draped - form) * out).sum(-1), 0.8, 0.8)
    # What is round stands off its own blur all round.
    high = high - blurred(np.repeat(high.mean(1, keepdims=True), nu, 1), 1.0, 4.0)
    up = np.linspace(along[0], along[1], nv)[:, None]
    if name == "trunk":
        turn = np.arange(nu) / nu * TAU
        high = high * (1 - pits_of((turn + TAU / 2) % TAU - TAU / 2, up))
    # Nothing at its ends, where the picture stops.
    high = high * smooth(along[0], along[0] + 0.02, up) * smooth(along[1], along[1] - 0.03, up)
    wide, tall = round(round_m / TEXEL), round((along[1] - along[0]) / TEXEL)
    u = (np.arange(wide) + 0.5) / wide * nu
    v = (1 - (np.arange(tall) + 0.5) / tall) * (nv - 1)
    return deeper * bicubic(high, v, u)


def bicubic(z, v, u):
    """Catmull-Rom, wrapped round (columns) and held at the ends (rows)."""

    def weights(f):
        return np.stack(
            [
                ((-0.5 * f + 1.0) * f - 0.5) * f,
                (1.5 * f - 2.5) * f * f + 1.0,
                ((-1.5 * f + 2.0) * f + 0.5) * f,
                (0.5 * f - 0.5) * f * f,
            ]
        )

    iv, iu = np.floor(v).astype(int), np.floor(u).astype(int)
    wv, wu = weights(v - iv), weights(u - iu)
    rows = sum(wv[k][:, None] * z[np.clip(iv + k - 1, 0, z.shape[0] - 1)] for k in range(4))
    return sum(wu[k][None, :] * rows[:, (iu + k - 1) % z.shape[1]] for k in range(4))


def open_to_light(high):
    """1 on a fold's back, less the more of the sky the folds round a texel hide from it."""
    hidden = np.zeros_like(high)
    ways = 12
    for way in range(ways):
        dx, dy = math.cos(TAU * way / ways), math.sin(TAU * way / ways)
        horizon = np.zeros_like(high)
        for far in (1, 2, 3, 5, 7, 10, 14):
            x, y = round(dx * far), round(dy * far)
            there = np.roll(high, x, 1)
            rows = np.clip(np.arange(high.shape[0]) - y, 0, high.shape[0] - 1)
            rise = (there[rows] - high) / (TEXEL * math.hypot(x, y))
            horizon = np.maximum(horizon, rise)
        hidden += horizon / np.hypot(1, horizon)
    return 1 - hidden / ways


def picture(folder):
    wide, tall = SIZE
    # Flat, and open to all the light.
    laid = np.zeros((tall, wide, 3))
    laid[..., 2] = 1.0
    for name, (_, _, _, (x, y)) in PIECES.items():
        high = folds_of(name, np.load(Path(folder) / f"{name}.npy"))
        slope_u = (np.roll(high, -1, 1) - np.roll(high, 1, 1)) / (2 * TEXEL)
        slope_v = -np.gradient(high, axis=0) / TEXEL
        shown = np.stack([slope_u, slope_v, open_to_light(high)], -1)
        shown = np.pad(shown, ((GUTTER, GUTTER), (0, 0), (0, 0)), mode="edge")
        shown = np.pad(shown, ((0, 0), (GUTTER, GUTTER), (0, 0)), mode="wrap")
        h, w = shown.shape[:2]
        laid[y : y + h, x : x + w] = shown
        steep = np.percentile(np.hypot(slope_u, slope_v), [50, 95])
        print(
            f"{name}: {w}x{h} at {x},{y}, {high.max() * 1000:.0f} mm high,"
            f" slopes {steep[0]:.2f} and {steep[1]:.2f}, open {np.percentile(shown[..., 2], 5):.2f}"
        )
    laid[..., :2] = 0.5 + 0.5 * laid[..., :2] / STEEPEST
    from PIL import Image

    OUT.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((np.clip(laid, 0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT, optimize=True)
    print(OUT)


if __name__ == "__main__":
    if "--" in sys.argv:
        folder, name = sys.argv[sys.argv.index("--") + 1 :]
        np.save(Path(folder) / f"{name}.npy", DRAPED[name]())
        print(f"draped {name}")
    else:
        picture(sys.argv[1])
