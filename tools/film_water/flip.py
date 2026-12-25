"""The film's great waters, simulated on the GPU (ADR 0398): particles on a grid (APIC and FLIP).

    uv run --python 3.12 --with warp-lang --with numpy tools/film_water/flip.py NAME OUT [CELL]

NAME is one of tools/film_water/waters.py's, told in her own space (x to her bow, y over her main
deck, z to starboard), or if it is a `sea` in the sea's, y over its face. CELL is a cell's side in metres, over the water's own. Each thirtieth of a
second leaves OUT/NNNN.npz: the water's skin (corners, faces, speeds, foam) and the drops torn off it
since the last; tools/film_water/pack.py makes what the game reads of them.
"""

import json
import os
import sys
import time

import numpy as np
import warp as wp
from warp.geometry import IsoSurfaceMarchingCubes

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from bodies import Going, wading  # noqa: E402
from waters import WATERS  # noqa: E402

FPS = 30
GRAVITY = 9.81
AIR, WATER, WALL, MOUTH, BODY = 0, 1, 2, 3, 4
# Particles a full cell holds.
FULL = 8
# Cells a particle may cross in a step, and the most steps in a frame.
CROSSES = 3.0
# How much of a particle's own speed it keeps over the grid's: all of it is lively and grainy.
LIVELY = 0.55
# How a water of a room's size behaves; a larger one tells its own.
WAYS = dict(
    # m/s the fastest of it goes.
    fastest=15.0,
    # Turns a second from which it beats air in, and by which it does all it can; so for its m/s.
    torn=(6.0, 26.0),
    quick=(1.2, 3.8),
    # Its share a second, seconds foam lasts by half, and cells under the face it is made in.
    beats=9.0,
    halves=1.3,
    deep=3,
    # m/s2 at which water all air rises.
    rises=0.0,
    # m/s the whole of it goes at, still but for what stands in its way.
    streams=(0.0, 0.0, 0.0),
)
# What of a full cell's particles about one leave it a drop by itself.
ALONE = 0.10
# Metres about a corner whose water shades it.
HOLLOWS = 0.13
# A sea's sides are still: metres in from them it is calmed over, and its share a second there.
CALMED, CALMS = 6.0, 5.0
SIDES = ("x-", "x+", "y-", "y+", "z-", "z+")
# Cells deep the side a sea streams in by is filled.
RIM = 5

wp.config.quiet = True
wp.init()
wp.set_module_options({"enable_backward": False, "fast_math": True})


@wp.struct
class Grid:
    cell: float
    size: wp.vec3i


@wp.struct
class Body:
    """A wader as the water meets it: an upright post, its feet's place, its way and its girth."""

    at: wp.vec3
    goes: wp.vec3
    round: float
    high: float


@wp.struct
class Moving:
    """A solid that goes its own way: metres off its face on a grid of its own space, and its pose."""

    off: wp.array3d(dtype=float)
    low: wp.vec3
    step: float
    at: wp.vec3
    turn: wp.quat
    goes: wp.vec3
    spin: wp.vec3


@wp.struct
class Ways:
    fastest: float
    torn: wp.vec2
    quick: wp.vec2
    beats: float
    halves: float
    deep: int
    rises: float
    streams: wp.vec3
    # Where a still sea stands (m), and what a metre of it pushes in a step; nought is no sea.
    level: float
    holds: float


@wp.struct
class Afloat:
    """A thing borne along: half its sides (m), and its weight to the water's."""

    at: wp.vec3
    goes: wp.vec3
    turn: wp.quat
    spin: wp.vec3
    half: wp.vec3
    weighs: float


@wp.func
def held(c: wp.vec3i, size: wp.vec3i):
    return (
        c[0] >= 0
        and c[1] >= 0
        and c[2] >= 0
        and c[0] < size[0]
        and c[1] < size[1]
        and c[2] < size[2]
    )


@wp.func
def cell_of(p: wp.vec3, g: Grid):
    q = p / g.cell
    return wp.vec3i(
        wp.clamp(int(wp.floor(q[0])), 0, g.size[0] - 1),
        wp.clamp(int(wp.floor(q[1])), 0, g.size[1] - 1),
        wp.clamp(int(wp.floor(q[2])), 0, g.size[2] - 1),
    )


@wp.func
def shifted(axis: int):
    """Where in its cell a face's speed across `axis` stands."""
    if axis == 0:
        return wp.vec3(0.0, 0.5, 0.5)
    if axis == 1:
        return wp.vec3(0.5, 0.0, 0.5)
    return wp.vec3(0.5, 0.5, 0.0)


@wp.func
def read(field: wp.array3d(dtype=float), q: wp.vec3):
    """`field` at `q` cells from its first corner, held at its edges."""
    i = int(wp.floor(q[0]))
    j = int(wp.floor(q[1]))
    k = int(wp.floor(q[2]))
    f = wp.vec3(q[0] - float(i), q[1] - float(j), q[2] - float(k))
    total = float(0.0)
    for a in range(2):
        for b in range(2):
            for c in range(2):
                x = wp.clamp(i + a, 0, field.shape[0] - 1)
                y = wp.clamp(j + b, 0, field.shape[1] - 1)
                z = wp.clamp(k + c, 0, field.shape[2] - 1)
                w = wp.lerp(1.0 - f[0], f[0], float(a)) * wp.lerp(1.0 - f[1], f[1], float(b))
                total += w * wp.lerp(1.0 - f[2], f[2], float(c)) * field[x, y, z]
    return total


@wp.func
def flows(
    p: wp.vec3,
    u: wp.array3d(dtype=float),
    v: wp.array3d(dtype=float),
    w: wp.array3d(dtype=float),
    g: Grid,
):
    q = p / g.cell
    return wp.vec3(read(u, q - shifted(0)), read(v, q - shifted(1)), read(w, q - shifted(2)))


@wp.func
def off_moving(m: Moving, p: wp.vec3):
    return read(m.off, (wp.quat_rotate_inv(m.turn, p - m.at) - m.low) / m.step)


@wp.func
def moving_goes(m: Moving, p: wp.vec3):
    return m.goes + wp.cross(m.spin, p - m.at)


@wp.kernel
def covered(
    m: Moving,
    still: wp.array3d(dtype=int),
    g: Grid,
    kind: wp.array3d(dtype=int),
    whose: wp.array3d(dtype=int),
    drives: wp.array3d(dtype=wp.vec3),
):
    """The cells it stands in, each going as it does there."""
    i, j, k = wp.tid()
    if still[i, j, k] != AIR:
        return
    p = wp.vec3(float(i) + 0.5, float(j) + 0.5, float(k) + 0.5) * g.cell
    if off_moving(m, p) < 0.0:
        kind[i, j, k] = BODY
        whose[i, j, k] = -1
        drives[i, j, k] = moving_goes(m, p)


@wp.kernel
def kept_out(x: wp.array(dtype=wp.vec3), v: wp.array(dtype=wp.vec3), m: Moving, g: Grid):
    t = wp.tid()
    p = x[t]
    off = off_moving(m, p)
    if off >= 0.0:
        return
    d = m.step
    out = wp.normalize(
        wp.vec3(
            off_moving(m, p + wp.vec3(d, 0.0, 0.0)) - off_moving(m, p - wp.vec3(d, 0.0, 0.0)),
            off_moving(m, p + wp.vec3(0.0, d, 0.0)) - off_moving(m, p - wp.vec3(0.0, d, 0.0)),
            off_moving(m, p + wp.vec3(0.0, 0.0, d)) - off_moving(m, p - wp.vec3(0.0, 0.0, d)),
        )
    )
    goes = moving_goes(m, p)
    v[t] = v[t] - out * wp.min(wp.dot(v[t] - goes, out), 0.0)
    p = p + out * (0.01 * g.cell - off)
    for axis in range(3):
        p[axis] = wp.clamp(p[axis], 0.01 * g.cell, (float(g.size[axis]) - 0.01) * g.cell)
    x[t] = p


@wp.struct
class Sheds:
    """The air a hull going down leaves in the water about it: how near, and between what depths."""

    near: float
    low: float
    high: float
    # Its share a second, m/s2 it lifts the water with where it bursts, and its share between those.
    rate: float
    lifts: float
    steady: float
    # The water's own second it begins at, over the half of one.
    since: float


@wp.kernel
def aired(
    m: Moving,
    x: wp.array(dtype=wp.vec3),
    s: Sheds,
    level: float,
    clock: float,
    dt: float,
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
):
    t = wp.tid()
    p = x[t]
    y = p[1] - level
    if y < s.low or y > s.high:
        return
    off = off_moving(m, p)
    if off < 0.0 or off > s.near:
        return
    state = wp.rand_init(11)
    # It comes from here and from there, a burst at a time.
    q = wp.vec4(p[0] * 0.3, p[1] * 0.12 - clock * 0.5, p[2] * 0.3, clock * 0.7)
    fine = wp.vec4(p[0] * 1.5 + 5.0, p[1] * 0.5 - clock * 2.0, p[2] * 1.5, clock * 4.5)
    jets = wp.noise(state, fine)
    much = wp.smoothstep(-0.2, 0.7, wp.noise(state, q) + 0.35 * jets)
    much = much * wp.smoothstep(s.since, s.since + 0.5, clock)
    foam[t] = foam[t] + (1.0 - foam[t]) * (1.0 - wp.exp(-dt * s.rate * much))
    # Under the face a pocket bursts out of it, thrown aside by the hull it runs up.
    bursts = wp.smoothstep(0.16, 0.5, jets) * wp.smoothstep(-3.0, -0.5, y)
    aside = wp.noise(state, fine + wp.vec4(17.0, 3.0, 9.0, 0.0))
    along = wp.noise(state, fine + wp.vec4(5.0, 13.0, 29.0, 0.0))
    lifts = s.lifts * much * (s.steady + (1.0 - s.steady) * bursts)
    v[t] = v[t] + wp.vec3(0.7 * aside, 1.0, 0.7 * along) * (lifts * dt)


@wp.struct
class Slams:
    """What a hull flings up that comes down on the water, too thin a jet for its cells to find."""

    # Metres off her, and between what heights over the still sea.
    near: float
    low: float
    high: float
    # Where she stops it at her foot: what is deeper under her is pushed, not flung.
    least: float
    most: float
    # Times her own speed there it goes up, and of that how much away from her.
    times: float
    aside: float


@wp.kernel
def slammed(
    m: Moving,
    x: wp.array(dtype=wp.vec3),
    s: Slams,
    level: float,
    clock: float,
    dt: float,
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
):
    t = wp.tid()
    p = x[t]
    y = p[1] - level
    if y < s.low or y > s.high:
        return
    off = off_moving(m, p)
    if off < 0.0 or off > s.near:
        return
    falls = -moving_goes(m, p)[1]
    hard = wp.smoothstep(s.least, s.most, falls)
    if hard <= 0.0:
        return
    d = m.step
    skin = wp.normalize(
        wp.vec3(
            off_moving(m, p + wp.vec3(d, 0.0, 0.0)) - off_moving(m, p - wp.vec3(d, 0.0, 0.0)),
            off_moving(m, p + wp.vec3(0.0, d, 0.0)) - off_moving(m, p - wp.vec3(0.0, d, 0.0)),
            off_moving(m, p + wp.vec3(0.0, 0.0, d)) - off_moving(m, p - wp.vec3(0.0, 0.0, d)),
        )
    )
    out = wp.normalize(wp.vec3(skin[0], 0.0, skin[2]))
    # Under her counter it is shut in, and comes out from beneath her first.
    flat = wp.smoothstep(0.35, 0.9, -skin[1])
    state = wp.rand_init(23)
    # In tongues, great ones and small ones on them: alike all along her it is a fence.
    great = wp.noise(state, wp.vec4(p[0] * 0.17, p[2] * 0.17, clock * 0.6, 3.0))
    small = wp.noise(state, wp.vec4(p[0] * 0.75, p[2] * 0.75, clock * 2.0, 11.0))
    tongue = wp.max(0.72 + 1.1 * great + 0.8 * small, 0.0)
    goes = s.times * falls * hard * tongue
    if v[t][1] >= goes:
        return
    share = 1.0 - wp.exp(-dt * 16.0)
    aside = goes * wp.lerp(s.aside, 0.9, flat)
    flung = wp.vec3(out[0] * aside, goes * (1.0 - 0.35 * flat), out[2] * aside)
    v[t] = v[t] + (flung - v[t]) * share
    foam[t] = foam[t] + (1.0 - foam[t]) * share


@wp.kernel
def welled(
    x: wp.array(dtype=wp.vec3),
    at: wp.vec3,
    round_: float,
    goes: float,
    hard: float,
    ragged: wp.vec3,
    clock: float,
    dt: float,
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
):
    """What she held comes up after her: water white with it, under so high, at about `goes` m/s.

    `hard` is the share a second of that speed it is given: a boil heaves, a burst is shot up. `ragged`
    is how much of it holds still between its jets, how close those are, and what they throw aside."""
    t = wp.tid()
    p = x[t]
    off = wp.length(wp.vec3(p[0] - at[0], 0.0, p[2] - at[2])) / round_
    if off > 1.0 or p[1] > at[1]:
        return
    state = wp.rand_init(23)
    q = wp.vec4(p[0] * 0.3, p[1] * 0.1 - clock * 0.8, p[2] * 0.3, clock * 0.9)
    close = ragged[1]
    fine = wp.vec4(p[0] * close, p[1] * 0.35 - clock * 2.0, p[2] * close + 7.0, clock * 3.4)
    uneven = wp.noise(state, q) + 0.7 * wp.noise(state, fine)
    much = (1.0 - off * off) * wp.smoothstep(ragged[0] - 0.6, 0.8 - 0.3 * ragged[0], uneven)
    share = 1.0 - wp.exp(-dt * hard * much)
    foam[t] = foam[t] + (1.0 - foam[t]) * share
    x_way = wp.noise(state, fine + wp.vec4(17.0, 3.0, 9.0, 0.0))
    z_way = wp.noise(state, fine + wp.vec4(5.0, 13.0, 29.0, 0.0))
    aside = ragged[2] * goes * share
    lifts = wp.max(goes * much - v[t][1], 0.0) * share
    v[t] = v[t] + wp.vec3(x_way * aside, lifts, z_way * aside)


@wp.kernel
def calmed(
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    calms: wp.array(dtype=int),
    streams: wp.vec3,
    g: Grid,
    dt: float,
):
    """Toward a sea's sides it goes as the still of it, or its waves would come back off them."""
    t = wp.tid()
    off = float(CALMED)
    for axis in range(3):
        if calms[2 * axis] != 0:
            off = wp.min(off, x[t][axis])
        if calms[2 * axis + 1] != 0:
            off = wp.min(off, float(g.size[axis]) * g.cell - x[t][axis])
    near = 1.0 - wp.clamp(off / CALMED, 0.0, 1.0)
    v[t] = streams + (v[t] - streams) * wp.exp(-dt * CALMS * near * near)


@wp.kernel
def let_in(
    cells: wp.array(dtype=wp.vec3i),
    kind: wp.array3d(dtype=int),
    count: wp.array3d(dtype=int),
    seed: int,
    streams: wp.vec3,
    g: Grid,
    many: wp.array(dtype=int),
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
    ca: wp.array(dtype=wp.vec3),
    cb: wp.array(dtype=wp.vec3),
    cc: wp.array(dtype=wp.vec3),
):
    """The still sea beyond a box fills its rim as that empties."""
    t = wp.tid()
    c = cells[t]
    short = FULL - count[c[0], c[1], c[2]]
    if short < 3 or kind[c[0], c[1], c[2]] >= WALL:
        return
    state = wp.rand_init(seed, t)
    at = wp.atomic_add(many, 0, short)
    for n in range(short):
        if at + n >= x.shape[0]:
            return
        own = wp.vec3(wp.randf(state), wp.randf(state), wp.randf(state))
        x[at + n] = (wp.vec3(float(c[0]), float(c[1]), float(c[2])) + own) * g.cell
        v[at + n] = streams
        foam[at + n] = 0.0
        ca[at + n] = wp.vec3(0.0, 0.0, 0.0)
        cb[at + n] = wp.vec3(0.0, 0.0, 0.0)
        cc[at + n] = wp.vec3(0.0, 0.0, 0.0)


@wp.kernel
def counts(x: wp.array(dtype=wp.vec3), g: Grid, count: wp.array3d(dtype=int)):
    c = cell_of(x[wp.tid()], g)
    wp.atomic_add(count, c[0], c[1], c[2], 1)


@wp.kernel
def keys(x: wp.array(dtype=wp.vec3), g: Grid, key: wp.array(dtype=int), order: wp.array(dtype=int)):
    t = wp.tid()
    c = cell_of(x[t], g)
    key[t] = (c[0] * g.size[1] + c[1]) * g.size[2] + c[2]
    order[t] = t


@wp.kernel
def in_order(
    order: wp.array(dtype=int), old: wp.array(dtype=wp.vec3), new: wp.array(dtype=wp.vec3)
):
    new[wp.tid()] = old[order[wp.tid()]]


@wp.kernel
def in_order_float(
    order: wp.array(dtype=int), old: wp.array(dtype=float), new: wp.array(dtype=float)
):
    new[wp.tid()] = old[order[wp.tid()]]


@wp.kernel
def kinds(
    still: wp.array3d(dtype=int),
    count: wp.array3d(dtype=int),
    bodies: wp.array(dtype=Body),
    g: Grid,
    kind: wp.array3d(dtype=int),
    whose: wp.array3d(dtype=int),
):
    i, j, k = wp.tid()
    whose[i, j, k] = -1
    if still[i, j, k] != AIR:
        kind[i, j, k] = still[i, j, k]
        return
    at = wp.vec3(float(i) + 0.5, float(j) + 0.5, float(k) + 0.5) * g.cell
    for n in range(bodies.shape[0]):
        b = bodies[n]
        off = wp.vec2(at[0] - b.at[0], at[2] - b.at[2])
        if at[1] < b.at[1] + b.high and wp.length(off) < b.round:
            kind[i, j, k] = BODY
            whose[i, j, k] = n
            return
    kind[i, j, k] = wp.where(count[i, j, k] > 0, WATER, AIR)


@wp.kernel
def reached(
    kind: wp.array3d(dtype=int),
    opens: wp.array(dtype=int),
    g: Grid,
    first: int,
    reach: wp.array3d(dtype=int),
    more: wp.array(dtype=int),
):
    """Water beside the air, then all beside that: what is left is shut in with nowhere to go."""
    i, j, k = wp.tid()
    if first != 0:
        reach[i, j, k] = 0
    if kind[i, j, k] != WATER or (first == 0 and reach[i, j, k] != 0):
        return
    for side in range(6):
        axis = side // 2
        way = 2 * (side % 2) - 1
        n = wp.vec3i(
            i + wp.where(axis == 0, way, 0),
            j + wp.where(axis == 1, way, 0),
            k + wp.where(axis == 2, way, 0),
        )
        out = not held(n, g.size)
        if first != 0:
            if (out and opens[side] != 0) or (not out and kind[n[0], n[1], n[2]] == AIR):
                reach[i, j, k] = 1
        elif not out and kind[n[0], n[1], n[2]] == WATER and reach[n[0], n[1], n[2]] != 0:
            reach[i, j, k] = 1
            wp.atomic_add(more, 0, 1)
            return


@wp.kernel
def shut_in(reach: wp.array3d(dtype=int), kind: wp.array3d(dtype=int)):
    """Pressed on by solids alone it could not be solved: it is held as one of them for the step."""
    i, j, k = wp.tid()
    if kind[i, j, k] == WATER and reach[i, j, k] == 0:
        kind[i, j, k] = WALL


@wp.kernel
def to_grid(
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    turn: wp.array(dtype=wp.vec3),
    axis: int,
    g: Grid,
    speed: wp.array3d(dtype=float),
    weight: wp.array3d(dtype=float),
):
    t = wp.tid()
    q = x[t] / g.cell - shifted(axis)
    i = int(wp.floor(q[0]))
    j = int(wp.floor(q[1]))
    k = int(wp.floor(q[2]))
    f = wp.vec3(q[0] - float(i), q[1] - float(j), q[2] - float(k))
    for a in range(2):
        for b in range(2):
            for c in range(2):
                n = wp.vec3i(i + a, j + b, k + c)
                if not held(n, wp.vec3i(speed.shape[0], speed.shape[1], speed.shape[2])):
                    continue
                w = wp.lerp(1.0 - f[0], f[0], float(a)) * wp.lerp(1.0 - f[1], f[1], float(b))
                w *= wp.lerp(1.0 - f[2], f[2], float(c))
                off = (wp.vec3(float(a), float(b), float(c)) - f) * g.cell
                wp.atomic_add(speed, n[0], n[1], n[2], w * (v[t][axis] + wp.dot(turn[t], off)))
                wp.atomic_add(weight, n[0], n[1], n[2], w)


@wp.kernel
def settled(
    speed: wp.array3d(dtype=float),
    weight: wp.array3d(dtype=float),
    old: wp.array3d(dtype=float),
    falls: float,
):
    i, j, k = wp.tid()
    s = float(0.0)
    if weight[i, j, k] > 1e-6:
        s = speed[i, j, k] / weight[i, j, k]
    old[i, j, k] = s
    speed[i, j, k] = s - wp.where(weight[i, j, k] > 1e-6, falls, 0.0)


@wp.func
def wall_goes(
    kind: int,
    whose: int,
    at: wp.vec3i,
    axis: int,
    mouth: wp.array3d(dtype=wp.vec3),
    b: wp.array(dtype=Body),
):
    if kind == MOUTH:
        return mouth[at[0], at[1], at[2]][axis]
    if kind == BODY and whose < 0:
        return mouth[at[0], at[1], at[2]][axis]
    if kind == BODY:
        return b[whose].goes[axis]
    return 0.0


@wp.kernel
def at_walls(
    kind: wp.array3d(dtype=int),
    whose: wp.array3d(dtype=int),
    mouth: wp.array3d(dtype=wp.vec3),
    bodies: wp.array(dtype=Body),
    opens: wp.array(dtype=int),
    axis: int,
    g: Grid,
    level: float,
    speed: wp.array3d(dtype=float),
):
    """A face at a wall goes as the wall does; over `level` air gets in behind a hull that leaves."""
    i, j, k = wp.tid()
    here = wp.vec3i(i, j, k)
    step = wp.vec3i(wp.where(axis == 0, 1, 0), wp.where(axis == 1, 1, 0), wp.where(axis == 2, 1, 0))
    back = here - step
    if here[axis] == 0 or here[axis] == g.size[axis]:
        side = wp.where(here[axis] == 0, 0, 1)
        if opens[2 * axis + side] == 0:
            speed[i, j, k] = 0.0
        return
    a = kind[back[0], back[1], back[2]]
    b = kind[i, j, k]
    own = speed[i, j, k]
    dry = (float(j) + wp.where(axis == 1, 0.0, 0.5)) * g.cell > level
    if a >= WALL:
        goes = wall_goes(a, whose[back[0], back[1], back[2]], back, axis, mouth, bodies)
        leaves = dry and a == BODY and b < WALL and goes < own
        speed[i, j, k] = wp.where(leaves, own, goes)
    if b >= WALL and (a < WALL or b != WALL):
        goes = wall_goes(b, whose[i, j, k], here, axis, mouth, bodies)
        leaves = dry and b == BODY and a < WALL and goes > own
        speed[i, j, k] = wp.where(leaves, own, goes)


@wp.kernel
def near(x: wp.array(dtype=wp.vec3), g: Grid, sum: wp.array3d(dtype=wp.vec4)):
    """Each cell's own middle of the particles about it, for how far off the water's face it is."""
    t = wp.tid()
    q = x[t] / g.cell - wp.vec3(0.5, 0.5, 0.5)
    i = int(wp.floor(q[0] + 0.5))
    j = int(wp.floor(q[1] + 0.5))
    k = int(wp.floor(q[2] + 0.5))
    for a in range(-1, 2):
        for b in range(-1, 2):
            for c in range(-1, 2):
                n = wp.vec3i(i + a, j + b, k + c)
                if not held(n, g.size):
                    continue
                off = q - wp.vec3(float(n[0]), float(n[1]), float(n[2]))
                w = wp.max(0.0, 1.0 - wp.dot(off, off) / 2.25)
                w = w * w * w
                wp.atomic_add(sum, n[0], n[1], n[2], wp.vec4(off[0] * w, off[1] * w, off[2] * w, w))


@wp.func
def face_off(s: wp.vec4):
    if s[3] < 1e-5:
        return 1.0
    return wp.length(wp.vec3(s[0], s[1], s[2]) / s[3]) - 0.62


@wp.kernel
def listed(kind: wp.array3d(dtype=int), g: Grid, flag: wp.array(dtype=int)):
    i, j, k = wp.tid()
    flag[(i * g.size[1] + j) * g.size[2] + k] = wp.where(kind[i, j, k] == WATER, 1, 0)


@wp.func
def still_push(j: int, g: Grid, ways: Ways):
    """What the still sea beyond an open side pushes with, at so many cells up."""
    return ways.holds * wp.max(ways.level - (float(j) + 0.5) * g.cell, 0.0)


@wp.kernel
def equations(
    kind: wp.array3d(dtype=int),
    index: wp.array(dtype=int),
    sum: wp.array3d(dtype=wp.vec4),
    full: wp.array3d(dtype=float),
    u: wp.array3d(dtype=float),
    v: wp.array3d(dtype=float),
    w: wp.array3d(dtype=float),
    opens: wp.array(dtype=int),
    g: Grid,
    ways: Ways,
    spreads: float,
    old: wp.array3d(dtype=float),
    whole: wp.array(dtype=float),
    beside: wp.array2d(dtype=int),
    wrong: wp.array(dtype=float),
    push: wp.array(dtype=float),
):
    i, j, k = wp.tid()
    if kind[i, j, k] != WATER:
        return
    here = index[(i * g.size[1] + j) * g.size[2] + k]
    mine = wp.min(face_off(sum[i, j, k]), -0.05)
    d = float(0.0)
    beyond_push = float(0.0)
    for side in range(6):
        axis = side // 2
        way = 2 * (side % 2) - 1
        n = wp.vec3i(
            i + wp.where(axis == 0, way, 0),
            j + wp.where(axis == 1, way, 0),
            k + wp.where(axis == 2, way, 0),
        )
        beside[here, side] = -1
        if not held(n, g.size):
            if opens[side] != 0:
                d += 1.0
                beyond_push += still_push(n[1], g, ways)
            continue
        other = kind[n[0], n[1], n[2]]
        if other == WATER:
            beside[here, side] = index[(n[0] * g.size[1] + n[1]) * g.size[2] + n[2]]
            d += 1.0
        elif other == AIR:
            theirs = wp.max(face_off(sum[n[0], n[1], n[2]]), 0.05)
            d += 1.0 / wp.clamp(mine / (mine - theirs), 0.1, 1.0)
    out = u[i + 1, j, k] - u[i, j, k] + v[i, j + 1, k] - v[i, j, k] + w[i, j, k + 1] - w[i, j, k]
    # By all about it: one cell crowded by chance is not, or the whole would swell.
    crowded = wp.clamp(full[i, j, k] - 1.06, 0.0, 0.5)
    whole[here] = wp.max(d, 1e-3)
    wrong[here] = wp.where(d > 0.0, spreads * crowded - out + beyond_push, 0.0)
    push[here] = wp.where(d > 0.0, old[i, j, k], 0.0)


@wp.kernel
def times(
    whole: wp.array(dtype=float),
    beside: wp.array2d(dtype=int),
    a: wp.array(dtype=float),
    out: wp.array(dtype=float),
):
    t = wp.tid()
    s = whole[t] * a[t]
    for side in range(6):
        n = beside[t, side]
        if n >= 0:
            s -= a[n]
    out[t] = s


@wp.kernel
def begun(
    b: wp.array(dtype=float),
    ax: wp.array(dtype=float),
    whole: wp.array(dtype=float),
    r: wp.array(dtype=float),
    z: wp.array(dtype=float),
    way: wp.array(dtype=float),
):
    t = wp.tid()
    r[t] = b[t] - ax[t]
    z[t] = r[t] / whole[t]
    way[t] = z[t]


@wp.kernel
def moved(
    rz: wp.array(dtype=float),
    bent: wp.array(dtype=float),
    whole: wp.array(dtype=float),
    way: wp.array(dtype=float),
    along: wp.array(dtype=float),
    x: wp.array(dtype=float),
    r: wp.array(dtype=float),
    z: wp.array(dtype=float),
):
    t = wp.tid()
    share = rz[0] / wp.max(bent[0], 1e-20)
    x[t] += share * way[t]
    r[t] -= share * along[t]
    z[t] = r[t] / whole[t]


@wp.kernel
def turned(
    now: wp.array(dtype=float),
    was: wp.array(dtype=float),
    z: wp.array(dtype=float),
    way: wp.array(dtype=float),
):
    t = wp.tid()
    way[t] = z[t] + way[t] * (now[0] / wp.max(was[0], 1e-20))


@wp.kernel
def spread_push(
    kind: wp.array3d(dtype=int),
    index: wp.array(dtype=int),
    push: wp.array(dtype=float),
    g: Grid,
    out: wp.array3d(dtype=float),
):
    i, j, k = wp.tid()
    s = float(0.0)
    if kind[i, j, k] == WATER:
        s = push[index[(i * g.size[1] + j) * g.size[2] + k]]
    out[i, j, k] = s


@wp.kernel
def pushed(
    kind: wp.array3d(dtype=int),
    sum: wp.array3d(dtype=wp.vec4),
    push: wp.array3d(dtype=float),
    opens: wp.array(dtype=int),
    axis: int,
    g: Grid,
    ways: Ways,
    speed: wp.array3d(dtype=float),
    known: wp.array3d(dtype=int),
):
    i, j, k = wp.tid()
    here = wp.vec3i(i, j, k)
    back = here - wp.vec3i(
        wp.where(axis == 0, 1, 0), wp.where(axis == 1, 1, 0), wp.where(axis == 2, 1, 0)
    )
    a = AIR
    b = AIR
    pa = 0.0
    pb = 0.0
    fa = 1.0
    fb = 1.0
    if here[axis] > 0:
        a = kind[back[0], back[1], back[2]]
        pa = push[back[0], back[1], back[2]]
        fa = face_off(sum[back[0], back[1], back[2]])
    elif opens[2 * axis] == 0:
        a = WALL
    if here[axis] < g.size[axis]:
        b = kind[i, j, k]
        pb = push[i, j, k]
        fb = face_off(sum[i, j, k])
    elif opens[2 * axis + 1] == 0:
        b = WALL
    known[i, j, k] = 1
    if a >= WALL or b >= WALL:
        return
    if here[axis] == 0 and b == WATER:
        speed[i, j, k] -= pb - still_push(wp.where(axis == 1, -1, j), g, ways)
    elif here[axis] == g.size[axis] and a == WATER:
        speed[i, j, k] -= still_push(j, g, ways) - pa
    elif a == WATER and b == WATER:
        speed[i, j, k] -= pb - pa
    elif a == WATER:
        mine = wp.min(fa, -0.05)
        speed[i, j, k] += pa / wp.clamp(mine / (mine - wp.max(fb, 0.05)), 0.1, 1.0)
    elif b == WATER:
        mine = wp.min(fb, -0.05)
        speed[i, j, k] -= pb / wp.clamp(mine / (mine - wp.max(fa, 0.05)), 0.1, 1.0)
    else:
        known[i, j, k] = 0


@wp.kernel
def beyond(
    speed: wp.array3d(dtype=float),
    known: wp.array3d(dtype=int),
    speed_out: wp.array3d(dtype=float),
    known_out: wp.array3d(dtype=int),
):
    """What is not known goes as what is known beside it."""
    i, j, k = wp.tid()
    speed_out[i, j, k] = speed[i, j, k]
    known_out[i, j, k] = known[i, j, k]
    if known[i, j, k] != 0:
        return
    s = float(0.0)
    n = int(0)
    size = wp.vec3i(speed.shape[0], speed.shape[1], speed.shape[2])
    for side in range(6):
        axis = side // 2
        way = 2 * (side % 2) - 1
        c = wp.vec3i(
            i + wp.where(axis == 0, way, 0),
            j + wp.where(axis == 1, way, 0),
            k + wp.where(axis == 2, way, 0),
        )
        if held(c, size) and known[c[0], c[1], c[2]] != 0:
            s += speed[c[0], c[1], c[2]]
            n += 1
    if n > 0:
        speed_out[i, j, k] = s / float(n)
        known_out[i, j, k] = 1


@wp.kernel
def to_particles(
    x: wp.array(dtype=wp.vec3),
    u: wp.array3d(dtype=float),
    v: wp.array3d(dtype=float),
    w: wp.array3d(dtype=float),
    u0: wp.array3d(dtype=float),
    v0: wp.array3d(dtype=float),
    w0: wp.array3d(dtype=float),
    lively: float,
    fastest: float,
    g: Grid,
    speed: wp.array(dtype=wp.vec3),
    ca: wp.array(dtype=wp.vec3),
    cb: wp.array(dtype=wp.vec3),
    cc: wp.array(dtype=wp.vec3),
):
    t = wp.tid()
    new = wp.vec3(0.0, 0.0, 0.0)
    gains = wp.vec3(0.0, 0.0, 0.0)
    for axis in range(3):
        q = x[t] / g.cell - shifted(axis)
        i = int(wp.floor(q[0]))
        j = int(wp.floor(q[1]))
        k = int(wp.floor(q[2]))
        f = wp.vec3(q[0] - float(i), q[1] - float(j), q[2] - float(k))
        s = float(0.0)
        s0 = float(0.0)
        slope = wp.vec3(0.0, 0.0, 0.0)
        for a in range(2):
            for b in range(2):
                for c in range(2):
                    fx = wp.lerp(1.0 - f[0], f[0], float(a))
                    fy = wp.lerp(1.0 - f[1], f[1], float(b))
                    fz = wp.lerp(1.0 - f[2], f[2], float(c))
                    now = float(0.0)
                    was = float(0.0)
                    if axis == 0:
                        ni = wp.vec3i(
                            wp.clamp(i + a, 0, u.shape[0] - 1),
                            wp.clamp(j + b, 0, u.shape[1] - 1),
                            wp.clamp(k + c, 0, u.shape[2] - 1),
                        )
                        now = u[ni[0], ni[1], ni[2]]
                        was = u0[ni[0], ni[1], ni[2]]
                    elif axis == 1:
                        ni = wp.vec3i(
                            wp.clamp(i + a, 0, v.shape[0] - 1),
                            wp.clamp(j + b, 0, v.shape[1] - 1),
                            wp.clamp(k + c, 0, v.shape[2] - 1),
                        )
                        now = v[ni[0], ni[1], ni[2]]
                        was = v0[ni[0], ni[1], ni[2]]
                    else:
                        ni = wp.vec3i(
                            wp.clamp(i + a, 0, w.shape[0] - 1),
                            wp.clamp(j + b, 0, w.shape[1] - 1),
                            wp.clamp(k + c, 0, w.shape[2] - 1),
                        )
                        now = w[ni[0], ni[1], ni[2]]
                        was = w0[ni[0], ni[1], ni[2]]
                    s += fx * fy * fz * now
                    s0 += fx * fy * fz * was
                    da = float(2 * a - 1)
                    db = float(2 * b - 1)
                    dc = float(2 * c - 1)
                    slope += wp.vec3(da * fy * fz, fx * db * fz, fx * fy * dc) * (now / g.cell)
        new[axis] = s
        gains[axis] = s - s0
        if axis == 0:
            ca[t] = slope
        elif axis == 1:
            cb[t] = slope
        else:
            cc[t] = slope
    own = speed[t] + gains
    goes = wp.lerp(new, own, lively)
    fast = wp.length(goes)
    if fast > fastest:
        goes *= fastest / fast
    speed[t] = goes


@wp.kernel
def about(
    count: wp.array3d(dtype=int),
    kind: wp.array3d(dtype=int),
    deep: int,
    out: wp.array3d(dtype=float),
    airy: wp.array3d(dtype=int),
):
    """How full the cells about each are, 0 to 1, and which stand near the air."""
    i, j, k = wp.tid()
    size = wp.vec3i(count.shape[0], count.shape[1], count.shape[2])
    total = int(0)
    cells = int(0)
    for a in range(-1, 2):
        for b in range(-1, 2):
            for c in range(-1, 2):
                n = wp.vec3i(i + a, j + b, k + c)
                if held(n, size) and kind[n[0], n[1], n[2]] < WALL:
                    total += count[n[0], n[1], n[2]]
                    cells += 1
    out[i, j, k] = float(total) / float(wp.max(cells, 1) * FULL)
    open_ = int(0)
    for d in range(1, deep + 1):
        for side in range(6):
            axis = side // 2
            way = (2 * (side % 2) - 1) * d
            n = wp.vec3i(
                i + wp.where(axis == 0, way, 0),
                j + wp.where(axis == 1, way, 0),
                k + wp.where(axis == 2, way, 0),
            )
            if held(n, size) and kind[n[0], n[1], n[2]] == AIR:
                open_ = 1
    airy[i, j, k] = open_


@wp.kernel
def beaten(
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    ca: wp.array(dtype=wp.vec3),
    cb: wp.array(dtype=wp.vec3),
    cc: wp.array(dtype=wp.vec3),
    full: wp.array3d(dtype=float),
    airy: wp.array3d(dtype=int),
    g: Grid,
    ways: Ways,
    dt: float,
    foam: wp.array(dtype=float),
):
    t = wp.tid()
    c = cell_of(x[t], g)
    turns = wp.length(wp.vec3(cc[t][1] - cb[t][2], ca[t][2] - cc[t][0], cb[t][0] - ca[t][1]))
    quick = wp.smoothstep(ways.quick[0], ways.quick[1], wp.length(v[t] - ways.streams))
    torn = wp.smoothstep(ways.torn[0], ways.torn[1], turns) * quick * float(airy[c[0], c[1], c[2]])
    rags = quick * (1.0 - wp.smoothstep(0.12, 0.5, full[c[0], c[1], c[2]]))
    # Flung up off a sea it is as white as spray, whatever turns in it.
    flung = wp.where(ways.holds > 0.0, wp.smoothstep(0.1, 1.1, x[t][1] - ways.level), 0.0) * quick
    a = foam[t] * wp.pow(0.5, dt / ways.halves)
    a += (1.0 - a) * (1.0 - wp.exp(-dt * ways.beats * (torn + rags + flung)))
    foam[t] = a
    if airy[c[0], c[1], c[2]] == 0:
        v[t] = v[t] + wp.vec3(0.0, ways.rises * a * dt, 0.0)


@wp.func
def off_box(p: wp.vec3, low: wp.vec3, high: wp.vec3, cell: float):
    """Out of a wall by its nearest side."""
    best = float(1e9)
    out = p
    for axis in range(3):
        if p[axis] - low[axis] < best:
            best = p[axis] - low[axis]
            q = p
            q[axis] = low[axis] - 0.01 * cell
            out = q
        if high[axis] - p[axis] < best:
            best = high[axis] - p[axis]
            q = p
            q[axis] = high[axis] + 0.01 * cell
            out = q
    return out


@wp.kernel
def carried(
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
    u: wp.array3d(dtype=float),
    uv: wp.array3d(dtype=float),
    uw: wp.array3d(dtype=float),
    still: wp.array3d(dtype=int),
    full: wp.array3d(dtype=float),
    mouth: wp.array3d(dtype=wp.vec3),
    boxes: wp.array(dtype=wp.vec3),
    bodies: wp.array(dtype=Body),
    opens: wp.array(dtype=int),
    g: Grid,
    dt: float,
):
    t = wp.tid()
    p = x[t]
    c = cell_of(p, g)
    if foam[t] < 0.0:
        return
    if still[c[0], c[1], c[2]] == MOUTH:
        goes = mouth[c[0], c[1], c[2]]
        v[t] = goes
        p = p + goes * dt
    elif full[c[0], c[1], c[2]] < ALONE:
        # A drop by itself falls free: the grid knows nothing of it.
        p = p + v[t] * dt
    else:
        k1 = flows(p, u, uv, uw, g)
        k2 = flows(p + k1 * (0.5 * dt), u, uv, uw, g)
        k3 = flows(p + k2 * (0.75 * dt), u, uv, uw, g)
        p = p + (k1 * (2.0 / 9.0) + k2 * (3.0 / 9.0) + k3 * (4.0 / 9.0)) * dt
    size = wp.vec3(float(g.size[0]), float(g.size[1]), float(g.size[2])) * g.cell
    for axis in range(3):
        if p[axis] < 0.01 * g.cell:
            if opens[2 * axis] != 0 and p[axis] < 0.0:
                foam[t] = -1.0
            p[axis] = 0.01 * g.cell
            v[t][axis] = wp.max(v[t][axis], 0.0)
        if p[axis] > size[axis] - 0.01 * g.cell:
            if opens[2 * axis + 1] != 0 and p[axis] > size[axis]:
                foam[t] = -1.0
            p[axis] = size[axis] - 0.01 * g.cell
            v[t][axis] = wp.min(v[t][axis], 0.0)
    c = cell_of(p, g)
    if still[c[0], c[1], c[2]] == WALL:
        for n in range(boxes.shape[0] // 2):
            low = boxes[2 * n]
            high = boxes[2 * n + 1]
            if (
                p[0] > low[0]
                and p[1] > low[1]
                and p[2] > low[2]
                and p[0] < high[0]
                and p[1] < high[1]
                and p[2] < high[2]
            ):
                q = off_box(p, low, high, g.cell)
                along = wp.normalize(q - p)
                v[t] = v[t] - along * wp.min(wp.dot(v[t], along), 0.0)
                p = q
    for n in range(bodies.shape[0]):
        b = bodies[n]
        off = wp.vec3(p[0] - b.at[0], 0.0, p[2] - b.at[2])
        far = wp.length(off)
        if p[1] < b.at[1] + b.high and far < b.round and far > 1e-5:
            p = wp.vec3(b.at[0] + off[0] / far * b.round, p[1], b.at[2] + off[2] / far * b.round)
    x[t] = p


@wp.kernel
def wanted(
    cells: wp.array(dtype=wp.vec3i),
    white: wp.array(dtype=float),
    count: wp.array3d(dtype=int),
    mouth: wp.array3d(dtype=wp.vec3),
    seed: int,
    g: Grid,
    many: wp.array(dtype=int),
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
    ca: wp.array(dtype=wp.vec3),
    cb: wp.array(dtype=wp.vec3),
    cc: wp.array(dtype=wp.vec3),
):
    """A mouth's cells filled as they empty; one a little thin by chance is not, or it would pump."""
    t = wp.tid()
    c = cells[t]
    short = FULL - count[c[0], c[1], c[2]]
    if short < 6:
        return
    state = wp.rand_init(seed, t)
    at = wp.atomic_add(many, 0, short)
    for n in range(short):
        if at + n >= x.shape[0]:
            return
        corner = wp.vec3(float((n // 4) % 2), float((n // 2) % 2), float(n % 2)) * 0.5
        own = wp.vec3(wp.randf(state), wp.randf(state), wp.randf(state)) * 0.5
        x[at + n] = (wp.vec3(float(c[0]), float(c[1]), float(c[2])) + corner + own) * g.cell
        v[at + n] = mouth[c[0], c[1], c[2]]
        foam[at + n] = white[t] * (0.5 + 0.5 * wp.randf(state))
        ca[at + n] = wp.vec3(0.0, 0.0, 0.0)
        cb[at + n] = wp.vec3(0.0, 0.0, 0.0)
        cc[at + n] = wp.vec3(0.0, 0.0, 0.0)


@wp.kernel
def mouths_go(
    cells: wp.array(dtype=wp.vec3i),
    told: wp.array(dtype=wp.vec3),
    rough: wp.array(dtype=float),
    clock: float,
    g: Grid,
    mouth: wp.array3d(dtype=wp.vec3),
):
    """As told, and unevenly over its face: no torrent comes as one block. Even along its way."""
    t = wp.tid()
    c = cells[t]
    p = wp.vec3(float(c[0]), float(c[1]), float(c[2])) * g.cell
    way = wp.normalize(told[t])
    over = (p - way * wp.dot(p, way)) * 1.6
    state = wp.rand_init(7)
    uneven = wp.noise(state, wp.vec4(over[0], over[1], over[2], clock * 2.3))
    fine = wp.noise(state, wp.vec4(over[0] * 2.7 + 9.0, over[1] * 2.7, over[2] * 2.7, clock * 5.1))
    goes = told[t] * (1.0 + 0.7 * uneven + 0.35 * fine)
    if rough[t] > 0.0:
        # Torn metal throws it aside in strands, another way each moment.
        at = p * 9.0
        turn = wp.vec3(
            wp.noise(state, wp.vec4(at[0], at[1], at[2], clock * 14.0)),
            wp.noise(state, wp.vec4(at[0] + 31.0, at[1], at[2], clock * 14.0)),
            wp.noise(state, wp.vec4(at[0], at[1] + 47.0, at[2], clock * 14.0)),
        )
        goes += turn * (rough[t] * wp.length(told[t]))
    mouth[c[0], c[1], c[2]] = goes


@wp.kernel
def skin_near(
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
    full: wp.array3d(dtype=float),
    g: Grid,
    fine: float,
    reach: int,
    edge: float,
    sum: wp.array3d(dtype=wp.vec4),
    white: wp.array3d(dtype=wp.vec4),
):
    """As `near`, on the skin's own grid; mirrored in the box's walls, so that it runs into them."""
    t = wp.tid()
    c = cell_of(x[t], g)
    if foam[t] < 0.0 or full[c[0], c[1], c[2]] < ALONE:
        return
    size = wp.vec3(float(g.size[0]), float(g.size[1]), float(g.size[2])) * g.cell
    wide = float(reach) * fine
    for mx in range(3):
        for my in range(2):
            for mz in range(3):
                p = x[t]
                if mx == 1:
                    p = wp.vec3(-p[0], p[1], p[2])
                if mx == 2:
                    p = wp.vec3(2.0 * size[0] - p[0], p[1], p[2])
                if my == 1:
                    p = wp.vec3(p[0], -p[1], p[2])
                if mz == 1:
                    p = wp.vec3(p[0], p[1], -p[2])
                if mz == 2:
                    p = wp.vec3(p[0], p[1], 2.0 * size[2] - p[2])
                if p[0] < -wide - edge or p[1] < -wide - edge or p[2] < -wide - edge:
                    continue
                if p[0] > size[0] + wide + edge or p[2] > size[2] + wide + edge:
                    continue
                q = (p + wp.vec3(edge, edge, edge)) / fine
                i = int(wp.floor(q[0] + 0.5))
                j = int(wp.floor(q[1] + 0.5))
                k = int(wp.floor(q[2] + 0.5))
                for a in range(-reach, reach + 1):
                    for b in range(-reach, reach + 1):
                        for d in range(-reach, reach + 1):
                            n = wp.vec3i(i + a, j + b, k + d)
                            if not held(n, wp.vec3i(sum.shape[0], sum.shape[1], sum.shape[2])):
                                continue
                            off = q - wp.vec3(float(n[0]), float(n[1]), float(n[2]))
                            w = 1.0 - wp.dot(off, off) / (float(reach) * float(reach))
                            if w <= 0.0:
                                continue
                            w = w * w * w
                            wp.atomic_add(
                                sum,
                                n[0],
                                n[1],
                                n[2],
                                wp.vec4(off[0] * w, off[1] * w, off[2] * w, w),
                            )
                            wp.atomic_add(
                                white,
                                n[0],
                                n[1],
                                n[2],
                                wp.vec4(v[t][0] * w, v[t][1] * w, v[t][2] * w, foam[t] * w),
                            )


@wp.kernel
def skin_off(sum: wp.array3d(dtype=wp.vec4), round: float, out: wp.array3d(dtype=float)):
    i, j, k = wp.tid()
    s = sum[i, j, k]
    f = 3.0
    if s[3] > 1e-5:
        f = wp.min(wp.length(wp.vec3(s[0], s[1], s[2]) / s[3]) - round, 3.0)
    if (
        i == 0
        or j == 0
        or k == 0
        or i == sum.shape[0] - 1
        or j == sum.shape[1] - 1
        or k == sum.shape[2] - 1
    ):
        f = 3.0
    out[i, j, k] = f


@wp.kernel
def smoothed(old: wp.array3d(dtype=float), much: float, out: wp.array3d(dtype=float)):
    i, j, k = wp.tid()
    size = wp.vec3i(old.shape[0], old.shape[1], old.shape[2])
    if i == 0 or j == 0 or k == 0 or i == size[0] - 1 or j == size[1] - 1 or k == size[2] - 1:
        out[i, j, k] = old[i, j, k]
        return
    s = float(0.0)
    all = float(0.0)
    for a in range(-1, 2):
        for b in range(-1, 2):
            for c in range(-1, 2):
                w = 1.0 / float(1 + a * a + b * b + c * c)
                s += w * old[i + a, j + b, k + c]
                all += w
    out[i, j, k] = wp.lerp(old[i, j, k], s / all, much)


@wp.func
def at4(field: wp.array3d(dtype=wp.vec4), q: wp.vec3):
    i = int(wp.floor(q[0]))
    j = int(wp.floor(q[1]))
    k = int(wp.floor(q[2]))
    f = wp.vec3(q[0] - float(i), q[1] - float(j), q[2] - float(k))
    total = wp.vec4(0.0, 0.0, 0.0, 0.0)
    for a in range(2):
        for b in range(2):
            for c in range(2):
                x = wp.clamp(i + a, 0, field.shape[0] - 1)
                y = wp.clamp(j + b, 0, field.shape[1] - 1)
                z = wp.clamp(k + c, 0, field.shape[2] - 1)
                w = wp.lerp(1.0 - f[0], f[0], float(a)) * wp.lerp(1.0 - f[1], f[1], float(b))
                total += field[x, y, z] * (w * wp.lerp(1.0 - f[2], f[2], float(c)))
    return total


@wp.kernel
def dressed(
    corner: wp.array(dtype=wp.vec3),
    off: wp.array3d(dtype=float),
    sum: wp.array3d(dtype=wp.vec4),
    white: wp.array3d(dtype=wp.vec4),
    normal: wp.array(dtype=wp.vec3),
    goes: wp.array(dtype=wp.vec4),
    wide: wp.array3d(dtype=float),
    open_: wp.array3d(dtype=float),
    fine: float,
    edge: float,
    cell: float,
    hollow: wp.array(dtype=float),
):
    """Each corner's way out, how it goes and foams, and how much of what is about it is water."""
    t = wp.tid()
    q = corner[t]
    d = float(0.75)
    normal[t] = wp.normalize(
        wp.vec3(
            read(off, q + wp.vec3(d, 0.0, 0.0)) - read(off, q - wp.vec3(d, 0.0, 0.0)),
            read(off, q + wp.vec3(0.0, d, 0.0)) - read(off, q - wp.vec3(0.0, d, 0.0)),
            read(off, q + wp.vec3(0.0, 0.0, d)) - read(off, q - wp.vec3(0.0, 0.0, d)),
        )
    )
    inner = q - normal[t] * 0.5
    goes[t] = at4(white, inner) / wp.max(at4(sum, inner)[3], 1e-6)
    p = (q * fine - wp.vec3(edge, edge, edge)) / cell - wp.vec3(0.5, 0.5, 0.5)
    hollow[t] = read(wide, p) / wp.max(read(open_, p), 1e-3)


@wp.kernel
def boxed(old: wp.array3d(dtype=float), axis: int, reach: int, out: wp.array3d(dtype=float)):
    i, j, k = wp.tid()
    size = wp.vec3i(old.shape[0], old.shape[1], old.shape[2])
    s = float(0.0)
    for d in range(-reach, reach + 1):
        n = wp.vec3i(
            i + wp.where(axis == 0, d, 0),
            j + wp.where(axis == 1, d, 0),
            k + wp.where(axis == 2, d, 0),
        )
        if held(n, size):
            s += old[n[0], n[1], n[2]]
    out[i, j, k] = s / float(2 * reach + 1)


@wp.kernel
def filled(
    kind: wp.array3d(dtype=int), wet: wp.array3d(dtype=float), open_: wp.array3d(dtype=float)
):
    i, j, k = wp.tid()
    wet[i, j, k] = wp.where(kind[i, j, k] == WATER, 1.0, 0.0)
    open_[i, j, k] = wp.where(kind[i, j, k] < WALL, 1.0, 0.0)


@wp.kernel
def torn_off(
    x: wp.array(dtype=wp.vec3),
    v: wp.array(dtype=wp.vec3),
    foam: wp.array(dtype=float),
    full: wp.array3d(dtype=float),
    still: wp.array3d(dtype=int),
    g: Grid,
    alone: wp.array(dtype=float),
    many: wp.array(dtype=int),
    drops: wp.array2d(dtype=float),
):
    """Those that came to be by themselves since the last frame."""
    t = wp.tid()
    c = cell_of(x[t], g)
    if still[c[0], c[1], c[2]] == MOUTH:
        return
    now = wp.where(foam[t] >= 0.0 and full[c[0], c[1], c[2]] < ALONE, 1.0, 0.0)
    if now > 0.5 and alone[t] < 0.5:
        n = wp.atomic_add(many, 0, 1)
        if n < drops.shape[0]:
            for axis in range(3):
                drops[n, axis] = x[t][axis]
                drops[n, 3 + axis] = v[t][axis]
    alone[t] = now


class Water:
    """One of `WATERS` at a cell of `cell` metres."""

    def __init__(self, name, cell):
        self.told, self.cell = WATERS[name], cell
        self.sea = self.told.get("sea", False)
        open_ = self.told.get("open", ("x-", "x+", "z-", "z+") if self.sea else ())
        opens = [side in open_ for side in SIDES]
        self.low, self.high = (np.array(v, float) for v in self.told["within"])
        size = np.ceil((self.high - self.low) / cell - 1e-6).astype(int)
        self.size, self.high = size, self.low + size * cell
        self.g = Grid()
        self.g.cell, self.g.size = cell, wp.vec3i(*map(int, size))
        self.opens = wp.array(np.array(opens, np.int32))
        faces = [tuple(int(v) for v in size + np.eye(3, dtype=int)[axis]) for axis in range(3)]
        self.speed, self.speed_b, self.old, self.weight = (
            [wp.zeros(f, dtype=float) for f in faces] for _ in range(4)
        )
        self.known, self.known_b = ([wp.zeros(f, dtype=int) for f in faces] for _ in range(2))
        whole = tuple(int(v) for v in size)
        self.count, self.kind, self.whose, self.airy, self.reach = (
            wp.zeros(whole, dtype=int) for _ in range(5)
        )
        self.full, self.push = wp.zeros(whole, dtype=float), wp.zeros(whole, dtype=float)
        self.sum = wp.zeros(whole, dtype=wp.vec4)
        self.mouth = wp.zeros(whole, dtype=wp.vec3)
        self.flag, self.index = (wp.zeros(int(np.prod(size)), dtype=int) for _ in range(2))
        ways = WAYS | {key: self.told[key] for key in WAYS if key in self.told}
        self.ways = Ways()
        for key, value in ways.items():
            told = {2: wp.vec2, 3: wp.vec3}[len(value)](*value) if type(value) is tuple else value
            setattr(self.ways, key, told)
        calms = [side in self.told.get("calms", open_) for side in SIDES]
        self.calms = wp.array(np.array(calms, np.int32))
        self.ways.level, self.ways.holds = -float(self.low[1]), 0.0
        self.going = [Going(self.told, name) for name in self.told.get("moves", ())]
        for going in self.going:
            going.off = wp.array(going.volume.off, dtype=float)
        self.solids()
        self.fill()
        self.things()
        self.rim()
        self.seed = 0

    def rim(self):
        """The cells beside a still sea, that it fills: none of a room's."""
        size = self.size
        at = np.stack(np.meshgrid(*(np.arange(s) for s in size), indexing="ij"), -1).reshape(-1, 3)
        beside = (at[:, [0, 2]] == 0) | (at[:, [0, 2]] == size[[0, 2]] - 1)
        # What streams in goes some cells in a step.
        streams = np.array(self.told.get("streams", (0.0, 0.0, 0.0)))
        if streams[0] < 0.0:
            beside[:, 0] |= at[:, 0] >= size[0] - RIM
        under = (at[:, 1] + 0.5) * self.cell + self.low[1] < 0.0
        floor = (at[:, 1] == 0) & ("y-" in self.told.get("open", ()))
        cells = at[(beside.any(1) | floor) & under & self.sea]
        self.rim_cells = wp.array(cells.astype(np.int32).reshape(-1, 3), dtype=wp.vec3i)

    def moving(self, second, dt):
        """The solids that move, as they lie at `second` and go through `dt`."""
        # A blow's thin sheets are lost between cells: it is struck so much harder to throw as high.
        made, hits = [], self.told.get("hits", 1.0)
        for going in self.going:
            (place, turn), (soon, turned) = going.at(second), going.at(second + dt)
            m = Moving()
            m.off, m.step = going.off, going.volume.step
            m.low, m.at = wp.vec3(*going.volume.low), wp.vec3(*(place - self.low))
            m.turn = wp.quat(*(float(v) for v in turn))
            m.goes = wp.vec3(*((soon - place) * hits / dt))
            turned = -turned if np.dot(turn, turned) < 0.0 else turned
            # Twice the vector part of the turn from the one to the other.
            x, y, z, w = turn
            back = np.array([-x, -y, -z, w])
            spun = turned[3] * back[:3] + back[3] * turned[:3] + np.cross(turned[:3], back[:3])
            m.spin = wp.vec3(*(2.0 * spun * hits / dt))
            made.append(m)
        return made

    def things(self):
        """What the water bears along, each lying as told till it comes."""
        made = []
        for told in self.told.get("floats", ()):
            thing = Afloat()
            thing.at = wp.vec3(*(np.array(told["at"]) - self.low))
            faces, leans = (float(np.radians(told.get(key, 0.0))) for key in ("faces", "leans"))
            thing.turn = wp.quat_from_axis_angle(
                wp.vec3(0.0, 1.0, 0.0), -faces
            ) * wp.quat_from_axis_angle(wp.vec3(1.0, 0.0, 0.0), leans)
            thing.half = wp.vec3(*(0.5 * np.array(told["size"])))
            thing.weighs = told.get("weighs", 0.4)
            made.append(thing)
        self.floats = wp.array(made, dtype=Afloat)

    def lies(self):
        """Where each of them is: its middle in her space, and its turn (x y z w)."""
        told = self.floats.numpy()
        if len(told) == 0:
            return np.zeros((0, 7), np.float32)
        return np.concatenate([told["at"] + self.low, told["turn"]], 1).astype(np.float32)

    def cells_in(self, low, high):
        a = np.clip(
            np.floor((np.array(low) - self.low) / self.cell + 0.5).astype(int), 0, self.size
        )
        b = np.clip(
            np.floor((np.array(high) - self.low) / self.cell + 0.5).astype(int), 0, self.size
        )
        return tuple(slice(p, q) for p, q in zip(a, b))

    def solids(self):
        still = np.zeros(self.size, np.int32)
        boxes = []
        for low, high in self.told.get("solids", ()):
            where = self.cells_in(low, high)
            still[where] = WALL
            corners = np.array([[s.start, s.stop] for s in where], float).T * self.cell
            # A side on the box's own runs on past it: nothing is pushed out that way.
            corners[0][corners[0] <= 0.0] -= 9.0
            past = self.size * self.cell
            corners[1][corners[1] >= past - 1e-6] += 9.0
            boxes += list(corners)
        self.walls = still
        self.boxes = wp.array(np.array(boxes, np.float32).reshape(-1, 3), dtype=wp.vec3)
        self.mouths = None

    def open_mouths(self, second):
        now = []
        for mouth in self.told.get("mouths", ()):
            is_open = [on for at, on in mouth.get("open", [(0, True)]) if at <= second + 1e-6][-1]
            now.append(is_open)
        if now == self.mouths:
            return
        self.mouths = now
        still, cells, told, white, rough = self.walls.copy(), [], [], [], []
        for mouth, is_open in zip(self.told.get("mouths", ()), now):
            where = self.cells_in(*mouth["box"])
            still[where] = MOUTH if is_open else WALL
            if is_open:
                grid = np.stack(
                    np.meshgrid(*(np.arange(s.start, s.stop) for s in where), indexing="ij"), -1
                )
                cells.append(grid.reshape(-1, 3))
                told.append(np.tile(np.array(mouth["goes"], float), (len(cells[-1]), 1)))
                white.append(np.full(len(cells[-1]), mouth.get("white", 0.67)))
                rough.append(np.full(len(cells[-1]), mouth.get("rough", 0.0)))
        self.still = wp.array(still, dtype=int)
        cells = np.concatenate(cells) if cells else np.zeros((0, 3))
        told = np.concatenate(told) if told else np.zeros((0, 3))
        self.mouth_cells = wp.array(cells.astype(np.int32), dtype=wp.vec3i)
        self.mouth_told = wp.array(told.astype(np.float32), dtype=wp.vec3)
        self.mouth_white = wp.array(np.concatenate([*white, []]).astype(np.float32), dtype=float)
        self.mouth_rough = wp.array(np.concatenate([*rough, []]).astype(np.float32), dtype=float)

    def fill(self):
        rng = np.random.default_rng(1912)
        places = []
        for pool in self.told.get("pools", ()):
            low = np.maximum((np.array(pool["box"][0]) - self.low) / self.cell, 0.0)
            high = np.minimum((np.array(pool["box"][1]) - self.low) / self.cell, self.size)
            # Two a side to a cell, each a little out of line, up to the pool's very face.
            half = [
                np.arange(np.floor(a * 2), np.ceil(b * 2)) * 0.5 + 0.25 for a, b in zip(low, high)
            ]
            at = np.stack(np.meshgrid(*half, indexing="ij"), -1).reshape(-1, 3)
            at += rng.uniform(-0.2, 0.2, at.shape)
            at = at[((at > low) & (at < high)).all(1)]
            cells = np.minimum(at.astype(int), self.size - 1)
            places.append(at[self.walls[tuple(cells.T)] == AIR] * self.cell)
        places = np.concatenate(places) if places else np.zeros((0, 3))
        self.most = int(self.told.get("most", 14e6))
        # None within a solid that moves, as it first lies.
        for going in self.going:
            (at, (x, y, z, w)), solid = going.at(0.0), going.volume
            turn = np.array(
                [
                    [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                    [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                    [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
                ]
            )
            own = ((places + self.low - at) @ turn - solid.low) / solid.step
            cells = np.round(own).astype(int)
            held_ = ((cells >= 0) & (cells < solid.off.shape)).all(1)
            within = np.zeros(len(places), bool)
            within[held_] = solid.off[tuple(cells[held_].T)] < 0.0
            places = places[~within]
        self.many = len(places)
        self.x = wp.zeros(self.most, dtype=wp.vec3)
        wp.copy(self.x, wp.array(places.astype(np.float32), dtype=wp.vec3), count=self.many)
        self.v, self.x_b = wp.zeros(self.most, dtype=wp.vec3), wp.zeros(self.most, dtype=wp.vec3)
        self.v.fill_(self.ways.streams)
        self.turn = [wp.zeros(self.most, dtype=wp.vec3) for _ in range(3)]
        self.foam, self.alone, self.f_b = (wp.zeros(self.most, dtype=float) for _ in range(3))
        self.key, self.order = (
            wp.zeros(2 * self.most, dtype=int),
            wp.zeros(2 * self.most, dtype=int),
        )

    def sort(self):
        """By their cells, the dead last and let go."""
        n = self.many
        wp.launch(keys, n, [self.x, self.g, self.key, self.order])
        wp.launch(dead_last, n, [self.foam, self.key])
        wp.utils.radix_sort_pairs(self.key, self.order, n)
        for name in ("x", "v"):
            wp.launch(in_order, n, [self.order, getattr(self, name), self.x_b])
            old = getattr(self, name)
            setattr(self, name, self.x_b)
            self.x_b = old
        for k in range(3):
            wp.launch(in_order, n, [self.order, self.turn[k], self.x_b])
            self.turn[k], self.x_b = self.x_b, self.turn[k]
        for name in ("foam", "alone"):
            wp.launch(in_order_float, n, [self.order, getattr(self, name), self.f_b])
            old = getattr(self, name)
            setattr(self, name, self.f_b)
            self.f_b = old
        gone = wp.zeros(1, dtype=int)
        wp.launch(dead_count, n, [self.foam, gone])
        self.many -= int(gone.numpy()[0])

    def solve(self, dt, most=600, enough=1e-3):
        """What pushes the water so that none is made or lost (conjugate gradients)."""
        g = self.g
        wp.launch(listed, self.kind.shape, [self.kind, g, self.flag])
        wp.utils.array_scan(self.flag, self.index, inclusive=False)
        n = int(self.index[-1:].numpy()[0] + self.flag[-1:].numpy()[0])
        self.cells = n
        if n == 0:
            self.push.zero_()
            return 0, 0.0
        b, x, r, z, way, along, whole = (wp.zeros(n, dtype=float) for _ in range(7))
        beside = wp.zeros((n, 6), dtype=int)
        spreads = min(0.25 * self.cell / dt, 1.5)
        inputs = [
            self.kind,
            self.index,
            self.sum,
            self.full,
            *self.speed,
            self.opens,
            g,
            self.ways,
            spreads,
            self.push,
        ]
        wp.launch(equations, self.kind.shape, inputs, [whole, beside, b, x])
        wp.launch(times, n, [whole, beside, x], [along])
        wp.launch(begun, n, [b, along, whole], [r, z, way])
        now, was, bent, left = (wp.zeros(1, dtype=float) for _ in range(4))
        wp.utils.array_inner(b, b, out=left)
        first = max(float(left.numpy()[0]), 1e-12)
        wp.utils.array_inner(r, z, out=now)
        done = 0
        rest = 1.0
        while done < most:
            wp.launch(times, n, [whole, beside, way], [along])
            wp.utils.array_inner(way, along, out=bent)
            wp.launch(moved, n, [now, bent, whole, way, along], [x, r, z])
            now, was = was, now
            wp.utils.array_inner(r, z, out=now)
            wp.launch(turned, n, [now, was, z], [way])
            done += 1
            if done % 25 == 0:
                wp.utils.array_inner(r, r, out=left)
                rest = (float(left.numpy()[0]) / first) ** 0.5
                if rest < enough:
                    break
        wp.launch(spread_push, self.kind.shape, [self.kind, self.index, x, g], [self.push])
        return done, rest

    def step(self, dt, second, bodies):
        g, n = self.g, self.many
        self.ways.holds = GRAVITY * dt / self.cell if self.sea else 0.0
        # A cell under the still sea's face, or never in a room, whose things only float.
        lets_go = float(-self.low[1]) - self.cell if self.sea else 1e9
        moving = self.moving(second, dt)
        self.open_mouths(second)
        lets_in = [self.mouth_cells, self.mouth_told, self.mouth_rough, second, g]
        wp.launch(mouths_go, len(self.mouth_cells), lets_in, [self.mouth])
        self.count.zero_()
        wp.launch(counts, n, [self.x, g], [self.count])
        many = wp.array([n], dtype=int)
        self.seed += 1
        born = [many, self.x, self.v, self.foam, *self.turn]
        fills = [self.mouth_cells, self.mouth_white, self.count, self.mouth, self.seed, g]
        wp.launch(wanted, len(self.mouth_cells), fills, born)
        rim = [self.rim_cells, self.kind, self.count, self.seed, self.ways.streams, g]
        wp.launch(let_in, len(self.rim_cells), rim, born)
        self.many = n = min(int(many.numpy()[0]), self.most)
        self.count.zero_()
        wp.launch(counts, n, [self.x, g], [self.count])
        wp.launch(
            kinds, self.kind.shape, [self.still, self.count, bodies, g], [self.kind, self.whose]
        )
        for m in moving:
            stands = [m, self.still, g]
            wp.launch(covered, self.kind.shape, stands, [self.kind, self.whose, self.mouth])
        if moving:
            self.shut_pockets()
        fills = [self.count, self.kind, self.ways.deep]
        wp.launch(about, self.count.shape, fills, [self.full, self.airy])
        self.sum.zero_()
        wp.launch(near, n, [self.x, g], [self.sum])
        for axis in range(3):
            self.speed[axis].zero_()
            self.weight[axis].zero_()
            wp.launch(
                to_grid,
                n,
                [self.x, self.v, self.turn[axis], axis, g],
                [self.speed[axis], self.weight[axis]],
            )
            falls = GRAVITY * dt if axis == 1 else 0.0
            wp.launch(
                settled,
                self.speed[axis].shape,
                [self.speed[axis], self.weight[axis], self.old[axis], falls],
            )
            walls = [self.kind, self.whose, self.mouth, bodies, self.opens, axis, g, lets_go]
            wp.launch(at_walls, self.speed[axis].shape, walls, [self.speed[axis]])
        solved = self.solve(dt)
        for axis in range(3):
            pushes = [self.kind, self.sum, self.push, self.opens, axis, g, self.ways]
            wp.launch(pushed, self.speed[axis].shape, pushes, [self.speed[axis], self.known[axis]])
            for _ in range(4):
                args = [self.speed[axis], self.known[axis]]
                wp.launch(
                    beyond, self.speed[axis].shape, args, [self.speed_b[axis], self.known_b[axis]]
                )
                self.speed[axis], self.speed_b[axis] = self.speed_b[axis], self.speed[axis]
                self.known[axis], self.known_b[axis] = self.known_b[axis], self.known[axis]
            walls = walls[:5] + [axis, g, lets_go]
            wp.launch(at_walls, self.speed[axis].shape, walls, [self.speed[axis]])
        wp.launch(
            to_particles,
            n,
            [
                self.x,
                *self.speed,
                *self.old,
                self.told.get("lively", LIVELY),
                self.ways.fastest,
                g,
            ],
            [self.v, *self.turn],
        )
        beats = [self.x, self.v, *self.turn, self.full, self.airy, g, self.ways, dt]
        wp.launch(beaten, n, beats, [self.foam])
        moves = [
            self.x,
            self.v,
            self.foam,
            *self.speed,
            self.still,
            self.full,
            self.mouth,
            self.boxes,
            bodies,
        ]
        wp.launch(carried, n, [*moves, self.opens, g, dt])
        for m in self.moving(second + dt, dt):
            wp.launch(kept_out, n, [self.x, self.v, m, g])
        if self.sea:
            self.air(second, dt)
            wp.launch(calmed, n, [self.x, self.v, self.calms, self.ways.streams, g, dt])
        bears = [self.floats, *self.speed, self.full, self.still, g, dt]
        wp.launch(borne, len(self.floats), bears)
        return solved

    def air(self, second, dt):
        """What a hull sheds going down (`sheds`), flings up (`slams`), and leaves behind (`wells`)."""
        level, told = float(-self.low[1]), self.told.get("sheds")
        if told:
            s = Sheds()
            s.since = -1.0e6
            for key, value in told.items():
                setattr(s, key, value)
            for m in self.moving(second, dt):
                sheds = [m, self.x, s, level, second, dt]
                wp.launch(aired, self.many, sheds, [self.v, self.foam])
        struck = self.told.get("slams")
        if struck:
            s = Slams()
            for key, value in struck.items():
                setattr(s, key, value)
            for m in self.moving(second, dt):
                slams = [m, self.x, s, level, second, dt]
                wp.launch(slammed, self.many, slams, [self.v, self.foam])
        for well in self.told.get("wells", ()):
            low, full, wanes, high = well["open"]
            rises = np.interp(second, (low, full, wanes, high), (0.0, 1.0, 1.0, 0.0))
            if rises > 0.0:
                at = wp.vec3(*(np.array(well["at"], float) - self.low))
                goes, hard = well["goes"] * float(rises), well.get("hard", 3.0)
                ragged = wp.vec3(*well.get("ragged", (0.0, 1.0, 0.0)))
                wells = [self.x, at, well["round"], goes, hard, ragged, second, dt]
                wp.launch(welled, self.many, wells, [self.v, self.foam])

    def shut_pockets(self):
        """What two solids shut in between them is found, by all that is not."""
        for tried in range(80):
            more = wp.zeros(1, dtype=int)
            for once in range(6):
                first = int(tried == 0 and once == 0)
                told = [self.kind, self.opens, self.g, first]
                wp.launch(reached, self.kind.shape, told, [self.reach, more])
            if int(more.numpy()[0]) == 0:
                break
        wp.launch(shut_in, self.kind.shape, [self.reach], [self.kind])

    def still_now(self):
        """Its cells told before the first step, for its first skin."""
        self.open_mouths(0.0)
        self.count.zero_()
        wp.launch(counts, self.many, [self.x, self.g], [self.count])
        none = wp.array([], dtype=Body)
        wp.launch(
            kinds, self.kind.shape, [self.still, self.count, none, self.g], [self.kind, self.whose]
        )
        fills = [self.count, self.kind, self.ways.deep]
        wp.launch(about, self.count.shape, fills, [self.full, self.airy])

    def skin(self):
        """The water's face: corners in metres from the box's low corner, faces, ways out, speeds, foam."""
        fine, reach = self.cell * self.told.get("fine", 1.0), 2
        edge = 2.0 * fine
        size = tuple(int(np.ceil(s * self.cell / fine)) + 5 for s in self.size)
        if not hasattr(self, "skins"):
            self.skins = [wp.zeros(size, dtype=wp.vec4), wp.zeros(size, dtype=wp.vec4)]
            self.offs = [wp.zeros(size, dtype=float), wp.zeros(size, dtype=float)]
            self.cubes = IsoSurfaceMarchingCubes(*size)
        for field in self.skins:
            field.zero_()
        wp.launch(
            skin_near,
            self.many,
            [self.x, self.v, self.foam, self.full, self.g, fine, reach, edge],
            self.skins,
        )
        wp.launch(skin_off, size, [self.skins[0], self.told.get("round", 0.72)], [self.offs[0]])
        for much in self.told.get("smooth", (0.8, 0.5)):
            wp.launch(smoothed, size, [self.offs[0], much], [self.offs[1]])
            self.offs.reverse()
        self.cubes.surface(self.offs[0], 0.0)
        corners, faces = self.cubes.verts, self.cubes.indices
        normals, goes = wp.zeros(len(corners), dtype=wp.vec3), wp.zeros(len(corners), dtype=wp.vec4)
        hollow = wp.zeros(len(corners), dtype=float)
        shape = self.kind.shape
        wide = [wp.zeros(shape, dtype=float) for _ in range(3)]
        wp.launch(filled, shape, [self.kind], wide[:2])
        reach = max(round(self.told.get("hollows", HOLLOWS) / self.cell), 1)
        for _ in range(2):
            for axis in range(3):
                for k in range(2):
                    wp.launch(boxed, shape, [wide[k], axis, reach], [wide[2]])
                    wide[k], wide[2] = wide[2], wide[k]
        told = [normals, goes, *wide[:2], fine, edge, self.cell, hollow]
        wp.launch(dressed, len(corners), [corners, self.offs[0], *self.skins, *told])
        goes, places = goes.numpy(), corners.numpy() * fine - edge
        faces = faces.numpy().reshape(-1, 3)
        return places, faces, normals.numpy(), goes[:, :3], goes[:, 3], hollow.numpy()

    def drops(self, most=200_000):
        many, drops = wp.zeros(1, dtype=int), wp.zeros((most, 6), dtype=float)
        wp.launch(
            torn_off,
            self.many,
            [self.x, self.v, self.foam, self.full, self.still, self.g, self.alone],
            [many, drops],
        )
        return drops.numpy()[: min(int(many.numpy()[0]), most)]


@wp.kernel
def borne(
    things: wp.array(dtype=Afloat),
    u: wp.array3d(dtype=float),
    v: wp.array3d(dtype=float),
    w: wp.array3d(dtype=float),
    full: wp.array3d(dtype=float),
    still: wp.array3d(dtype=int),
    g: Grid,
    dt: float,
):
    """Lifted and dragged at its eight corners by the water at each."""
    t = wp.tid()
    a = things[t]
    lifts = wp.vec3(0.0, 0.0, 0.0)
    turns = wp.vec3(0.0, 0.0, 0.0)
    wet = float(0.0)
    for n in range(8):
        side = wp.vec3(float((n // 4) % 2), float((n // 2) % 2), float(n % 2)) * 2.0 - wp.vec3(
            1.0, 1.0, 1.0
        )
        off = wp.quat_rotate(a.turn, wp.cw_mul(side, a.half) * 0.75)
        p = a.at + off
        c = cell_of(p, g)
        if still[c[0], c[1], c[2]] == WALL:
            continue
        under = wp.clamp(full[c[0], c[1], c[2]] * 1.6, 0.0, 1.0)
        slip = flows(p, u, v, w, g) - (a.goes + wp.cross(a.spin, off))
        push = (wp.vec3(0.0, GRAVITY / a.weighs, 0.0) + slip * 9.0) * (under / 8.0)
        lifts += push
        turns += wp.cross(off, push)
        wet += under / 8.0
    a.goes += (lifts - wp.vec3(0.0, GRAVITY, 0.0)) * dt
    round = wp.dot(a.half, a.half) * 0.45
    a.spin = (a.spin + turns * (dt / round)) * wp.exp(-dt * (0.4 + 2.5 * wet))
    fast = wp.length(a.spin)
    if fast > 14.0:
        a.spin *= 14.0 / fast
    a.at += a.goes * dt
    a.turn = wp.normalize(a.turn + wp.quat(a.spin * (0.5 * dt), 0.0) * a.turn)
    reach = (a.half[0] + a.half[1] + a.half[2]) / 3.0
    size = wp.vec3(float(g.size[0]), float(g.size[1]), float(g.size[2])) * g.cell
    for axis in range(3):
        if a.at[axis] < reach:
            a.at[axis] = reach
            a.goes[axis] = wp.abs(a.goes[axis]) * 0.3
        if a.at[axis] > size[axis] - reach:
            a.at[axis] = size[axis] - reach
            a.goes[axis] = -wp.abs(a.goes[axis]) * 0.3
    things[t] = a


@wp.kernel
def dead_last(foam: wp.array(dtype=float), key: wp.array(dtype=int)):
    if foam[wp.tid()] < 0.0:
        key[wp.tid()] = 2147483000


@wp.kernel
def dead_count(foam: wp.array(dtype=float), gone: wp.array(dtype=int)):
    if foam[wp.tid()] < 0.0:
        wp.atomic_add(gone, 0, 1)


@wp.kernel
def fastest(v: wp.array(dtype=wp.vec3), most: wp.array(dtype=float)):
    wp.atomic_max(most, 0, wp.length(v[wp.tid()]))


def main():
    name, out = sys.argv[1:3]
    cell = float(sys.argv[3]) if len(sys.argv) > 3 else WATERS[name]["cell"]
    os.makedirs(out, exist_ok=True)
    for old in os.listdir(out):
        if old.endswith(".npz"):
            os.remove(os.path.join(out, old))
    water = Water(name, cell)
    told = water.told
    # Frames it runs before the first that is kept.
    warms = round(told.get("warms", 0.0) * FPS)
    frames = warms + round(told["seconds"] * FPS) + 1
    walks = wading(told)
    print(
        f"{name}: {water.size.tolist()} cells of {cell} m, {water.many} particles, {frames} frames",
        flush=True,
    )
    began = time.time()
    second, torn, every = -warms / FPS, [], told.get("every", 1)
    for frame in range(-warms, frames - warms):
        if frame > -warms:
            left, steps, tries, rest = 1.0 / FPS, 0, 0, 0.0
            while left > 1e-6:
                most = wp.zeros(1, dtype=float)
                wp.launch(fastest, water.many, [water.v, most])
                quick = max(float(most.numpy()[0]), 2.0) + GRAVITY * 0.01
                for m in water.moving(second, 1.0 / FPS):
                    # Its far end, some way off its own middle, is the fastest of it.
                    far = np.array(water.told.get("ends", ((0.0, 0.0, 0.0),))) - water.low
                    ends = [m.goes + wp.cross(m.spin, wp.vec3(*at) - m.at) for at in far]
                    quick = max([quick, *(wp.length(end) for end in ends)])
                dt = min(left, CROSSES * cell / quick)
                if left - dt < 0.3 * dt:
                    dt = left
                bodies = [body_at(walk, second, dt, water) for walk in walks]
                tried, rest = water.step(dt, second, wp.array([b for b in bodies if b], dtype=Body))
                second, left, steps, tries = second + dt, left - dt, steps + 1, tries + tried
            water.sort()
        else:
            water.still_now()
            steps = tries = rest = 0
        if frame < 0:
            if frame % 15 == 0:
                print(
                    f"{frame:4d} {time.time() - began:6.1f} s: {water.many} particles", flush=True
                )
            continue
        torn.append(water.drops())
        if frame % every:
            continue
        corners, faces, normals, goes, foam, hollow = water.skin()
        drops, torn = np.concatenate(torn), []
        np.savez(
            os.path.join(out, f"{frame // every:04d}.npz"),
            corners=(corners + water.low).astype(np.float32),
            faces=faces.astype(np.int32),
            normals=np.round(normals * 127).astype(np.int8),
            goes=goes.astype(np.float16),
            foam=np.round(np.clip(foam, 0, 1) * 255).astype(np.uint8),
            hollow=np.round(np.clip(hollow, 0, 1) * 255).astype(np.uint8),
            drops=np.concatenate([drops[:, :3] + water.low, drops[:, 3:]], 1).astype(np.float32),
            floats=water.lies(),
        )
        if frame // every % 10 == 0 or frame == frames - warms - 1:
            line = f"{frame:4d} {time.time() - began:6.1f} s: {water.many} particles, {steps} steps, {tries} tries to {rest:.1e}"
            print(f"{line}, {len(corners)} corners, {len(drops)} drops", flush=True)
    box = dict(low=list(map(float, water.low)), high=list(map(float, water.high)))
    with open(os.path.join(out, "water.json"), "w") as file:
        kept = dict(frames=(frames - warms - 1) // every + 1, fps=FPS / every)
        json.dump(dict(name=name, cell=cell, **kept, **box), file)


def body_at(walk, second, dt, water):
    """A wader where it is, in the box's own metres; none while it or its shot is out of it."""
    if not walk.begins <= second < walk.ends:
        return None
    at, soon = walk.at(second), walk.at(second + dt)
    if (at < water.low - 0.5).any() or (at > water.high + 0.5).any():
        return None
    body = Body()
    body.at, body.goes = wp.vec3(*(at - water.low)), wp.vec3(*((soon - at) / dt))
    body.round, body.high = walk.round, walk.high
    return body


if __name__ == "__main__":
    main()
