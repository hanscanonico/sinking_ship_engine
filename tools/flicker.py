#!/usr/bin/env python3
"""Blinks found in a replay: the game films it (`--record`), each frame is held to the frames
around it, and every place that jumps away for one to three frames and comes back is listed,
with when, where on screen, how big, a close-up and the line that opens the replay there.

    python tools/flicker.py                          # the newest replay, seat 0, the whole match
    python tools/flicker.py FILE.replay --seat 2 --from 0:30 --to 1:30 --time night
    python tools/flicker.py --buffers                # and each blink filmed again under `view grid`
    python tools/flicker.py --against flicker-out/before.json   # blinking before and now, gone, new
    python tools/flicker.py --frames DIR --start 0:14            # frames already recorded (CPU)

A blink is a block of the frame that leaves where the frames on either side agree (`--calm`)
by more than `--jump` (grey levels, on the frame shrunk to about `--width` px wide) for at most
`--run` frames: a lamp flashing on for a frame, a wall strip popping on alternate frames, the
whole picture pulsing. Motion is not one: where the eye moves, the frames on either side do
not agree. A frame counts once over `--min` percent of the picture blinks; frames closer than
`--gap` s make one episode.

The light's blinks are kept apart from the eye's. While filming, the game logs the watched
seat's state every tick. A blink across which its facing turned one way and back is the eye's:
a replay's eye turns with the seat's facing, and a bot's steering zigzags tick by tick. With
no log (--frames), a blink is the eye's when a shift of its frame fits the frame before far
better than none. The light's are a patch when a third of what blinks is in solid blocks (a
lamp, a room, a wall), else edges shimmering (thin bright edges as the eye moves).

For each episode the report (flicker-out/report.md, .json) gives its time, its frames, the
largest share of the picture blinking, its box, whether it went brighter or darker, the seat's
state then (from the game's log: body, piece, feet, exposure), the repro line, and a close-up,
flicker-out/close/NN_MMSS.png: before | blink | after | difference amplified, red where it
blinks, at most 1200 px wide. The run ends on "flicker: NONE" or "flicker: N episodes (P
patches, worst X%; S edges shimmering; E of the eye)", and exits 1 when there is any.

--buffers films each light episode again (patches first, the worst `--buffers-max`) under
`view grid` and reads each buffer's tile (ADR 0136) at the episode's own blink frames, timed by
that run's log. A buffer is listed when it blinks there over `--min` and over three times its
usual in that window: those are where to look, the earliest in the frame's making the likeliest
cause: bounce and the scene together, the bounce; the scene with only what is made from it
(stops, local exposure, bloom), its own lighting (the sun's shadows, the lamps), which no tile
shows. Depth or normals blinking means what she shows moved, not the light. If the scene tile shows nothing, the blink
did not come back there.

--against OLD.json holds this run to an earlier report: for each kind, the seconds of match
blinking (counted in half-second stretches, as long episodes split and join from run to run)
before and now, and the stretches gone and new. Copy report.json aside before a fix, run
again after it.

The match is filmed in chunks of `--chunk` s (one game run each, opened `--at` the chunk's
start, the frames deleted once read unless --keep), so memory and disk stay small and a run
killed loses one chunk. Uses the GPU, shared: a replay takes no GPU lock (ADR 0244), so a
chunk runs beside a game. Builds the game first and films with a copy of it (ADR 0360), or
with `--exe`; needs Pillow. A replay older than the game's data may no longer open: the game's
error is printed.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from dataclasses import asdict, dataclass, field

import built_game
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GPU_HELD, GPU_WAIT, GPU_AGAIN = 3, 1800, 5
LEAD = 0.5  # s a chunk is filmed ahead of its start: the first frames have no frame before

# The grid's tiles in shoal_render's DebugView::in_grid order, TILES a side.
BUFFERS = [
    "scene",
    "stops",
    "depth",
    "normals",
    "roughness",
    "occlusion",
    "bent",
    "reflections",
    "bounce",
    "contact",
    "motion",
    "reactive",
    "sea_mask",
    "local",
    "bloom",
]
TILES = 4
GRID_SIZE = (1920, 1080)
CLOSE_WIDTH, GAP, LABEL, GAIN = 1200, 6, 16, 8
EYE_WIDTH, EYE_GAIN = 80, 0.75  # px the coarsest look is at; how much better a shift must fit
EYE_WHOLE = 0.6  # the whole frame's shift must fit better still: a lamp may blink as she walks
PATCH = 0.3  # of a blink's pixels in solid blocks: a patch blinking, else edges shimmering
EYE_TURN = 2.0  # degrees a tick the facing must turn each way to zigzag
EYE_PASSES = [(4, (40, 8), 2), (1, (6, 4), 1)]  # shrunk by, px each way, step


@dataclass
class Settings:
    width: int = 320  # px the frame is shrunk to before it is read
    calm: int = 6  # grey levels the frames either side may differ by
    jump: int = 14  # grey levels a blinking pixel leaves them by
    run: int = 3  # frames a blink may last
    min_share: float = 0.3  # percent of the picture
    gap: float = 0.3  # s between frames of one episode
    fps: float = 30.0


@dataclass
class Hit:
    index: int  # the blink's first frame in its run of frames
    run: int  # frames it lasts
    share: float  # percent of the picture
    box: tuple  # in full-size pixels, x1 and y1 past the end
    brighter: bool
    light: bool = True  # False: the picture moved, the eye jumped
    solid: float = 1.0  # of its pixels in blocks 3 px across (shrunk): a patch, else thin edges


@dataclass
class Episode:
    start: float  # s of match
    end: float
    frames: int  # frames blinking
    peak: float  # the largest share, percent
    peak_at: float
    box: tuple
    brighter: int  # frames that went brighter
    darker: int
    longest: int  # the longest blink, frames
    eye: bool = False  # the eye jumped and came back, not the light
    patch: bool = True  # a patch of the picture blinked, not only thin edges shimmering
    blinks: list = field(default_factory=list)  # [s of match, frames] of each
    state: dict = field(default_factory=dict)
    close: str = ""
    buffers: list = field(default_factory=list)
    regrid: str = ""  # what --buffers saw: "" not tried

    def kind(self):
        if self.eye:
            light = "the eye jumping and back"
        elif not self.patch:
            light = "edges shimmering"
        else:
            light = (
                "brighter"
                if self.brighter > 2 * self.darker
                else "darker"
                if self.darker > 2 * self.brighter
                else "brighter and darker"
            )
        if self.frames == 1:
            how = "one frame" if self.longest == 1 else f"one flash of {self.longest} frames"
        else:
            how = f"{self.frames} frames over {self.end - self.start + 1 / 30:.1f} s"
        return f"{how}, {light}"


def clock(text):
    """MM:SS[.s] or seconds."""
    if ":" in text:
        m, s = text.split(":", 1)
        return int(m) * 60 + float(s)
    return float(text)


def shown(t):
    t = round(max(0.0, t), 1)  # rounded first: 59.96 is 01:00.0
    return f"{int(t // 60):02d}:{t % 60:04.1f}"


def where(path):
    path = os.path.abspath(path)
    try:
        rel = os.path.relpath(path, ROOT)
    except ValueError:
        rel = ".."
    return (path if rel.startswith("..") else rel).replace(os.sep, "/")


def replays_folder():
    base = (
        os.environ.get("APPDATA")
        or os.environ.get("XDG_CONFIG_HOME")
        or os.path.join(os.path.expanduser("~"), ".config")
    )
    return os.path.join(base, "LastOneDry", "replays")


def newest_replay():
    folder = replays_folder()
    names = (
        sorted(n for n in os.listdir(folder) if n.endswith(".replay"))
        if os.path.isdir(folder)
        else []
    )
    return os.path.join(folder, names[-1]) if names else None


# The reading: pure functions of frames, no game.


def table(test):
    return [255 if test(v) else 0 for v in range(256)]


CALM_TABLES, JUMP_TABLES = {}, {}


def shrink(im, width):
    grey = im.convert("L")
    factor = max(1, grey.size[0] // width)
    return grey.reduce(factor) if factor > 1 else grey


def blink_mask(frames, t, run, s):
    """L mask, 255 where frames[t..t+run] leave what frames[t-1] and frames[t+run] agree on."""
    calm = CALM_TABLES.setdefault(s.calm, table(lambda v: v <= s.calm))
    jump = JUMP_TABLES.setdefault(s.jump, table(lambda v: v > s.jump))
    a, c = frames[t - 1], frames[t + run]
    mask = ImageChops.difference(a, c).point(calm)
    mean = ImageChops.add(a, c, scale=2.0)
    for j in range(run):
        mask = ImageChops.multiply(mask, ImageChops.difference(frames[t + j], mean).point(jump))
    return mask, mean


def mean_off(a, b, mask, dx, dy):
    """Mean grey difference of a and b moved by dx, dy where they overlap, over the mask where
    it is or where it lands, whichever is worse; inf when most of what blinks leaves the view."""
    w, h = a.size
    box_a = (max(0, dx), max(0, dy), min(w, w + dx), min(h, h + dy))
    box_b = (max(0, -dx), max(0, -dy), min(w, w - dx), min(h, h - dy))
    whole = mask.histogram()[255]
    in_a, in_b = mask.crop(box_a), mask.crop(box_b)
    if min(in_a.histogram()[255], in_b.histogram()[255]) < 0.7 * whole:
        return float("inf")
    off = ImageChops.difference(a.crop(box_a), b.crop(box_b))
    return max(ImageStat.Stat(off, in_a).mean[0], ImageStat.Stat(off, in_b).mean[0])


def shift_fits(before, blink, mask, gain):
    """Whether some shift of blink fits before, over mask, better than none by gain. Large moves
    are looked for on the frames shrunk, small ones on them whole."""
    for factor, (sx, sy), step in EYE_PASSES:
        factor = max(1, min(factor, before.size[0] // EYE_WIDTH))
        a, b = (f.reduce(factor) if factor > 1 else f for f in (before, blink))
        m = mask.reduce(factor).point(lambda v: 255 if v else 0) if factor > 1 else mask
        still = mean_off(a, b, m, 0, 0)
        best = min(
            mean_off(a, b, m, dx, dy)
            for dx in range(-sx, sx + 1, step)
            for dy in range(-sy, sy + 1, step)
            if dx or dy
        )
        if best < gain * still:
            return True
    return False


def eye_moved(before, blink, mask):
    """Whether the blink is the frame before moved (the eye turned or stepped), not lit
    otherwise: a shift fits what blinks, or the whole frame, far better than none."""
    whole = Image.new("L", mask.size, 255)
    return shift_fits(before, blink, mask, EYE_GAIN) or shift_fits(before, blink, whole, EYE_WHOLE)


def find_hits(frames, s, scale=1):
    """Every frame starting a blink, its shortest run that blinks over s.min_share. `frames` are
    shrunk (L, one size); `scale` takes their pixels to full size."""
    hits, t = [], 1
    n = len(frames)
    while t < n - 1:
        found = None
        for run in range(1, s.run + 1):
            if t + run >= n:
                break
            mask, mean = blink_mask(frames, t, run, s)
            on = mask.histogram()[255]
            share = 100.0 * on / (mask.size[0] * mask.size[1])
            if share > s.min_share:
                gone_up = ImageChops.subtract(frames[t], mean).point(lambda v: 255 if v else 0)
                up = ImageChops.multiply(mask, gone_up).histogram()[255]
                box = tuple(v * scale for v in mask.getbbox())
                moved = eye_moved(frames[t - 1], frames[t], mask)
                core = mask.filter(ImageFilter.MinFilter(3)).histogram()[255]
                found = Hit(t, run, share, box, 2 * up >= on, not moved, core / on)
                break
        if found:
            hits.append(found)
            t += found.run
        else:
            t += 1
    return hits


def episodes_of(hits, s, start=0.0):
    """Hits grouped: closer than s.gap seconds is one episode, the light's and the eye's apart.
    Frame i is at start + i / fps. Returns the episodes by time and each one's hits."""
    out, gap = [], max(1, round(s.gap * s.fps))
    for light in (True, False):
        group = []
        for h in sorted((h for h in hits if h.light == light), key=lambda h: h.index):
            if group and h.index - (group[-1].index + group[-1].run) > gap:
                out.append(group)
                group = []
            group.append(h)
        if group:
            out.append(group)
    out.sort(key=lambda g: g[0].index)
    eps = []
    for g in out:
        peak = max(g, key=lambda h: h.share)
        box = (
            min(h.box[0] for h in g),
            min(h.box[1] for h in g),
            max(h.box[2] for h in g),
            max(h.box[3] for h in g),
        )
        eps.append(
            Episode(
                start=start + g[0].index / s.fps,
                end=start + (g[-1].index + g[-1].run - 1) / s.fps,
                frames=sum(h.run for h in g),
                peak=round(peak.share, 2),
                peak_at=start + peak.index / s.fps,
                box=box,
                brighter=sum(h.brighter for h in g),
                darker=sum(not h.brighter for h in g),
                longest=max(h.run for h in g),
                eye=not g[0].light,
                patch=max(h.solid for h in g) >= PATCH,
                blinks=[[round(start + h.index / s.fps, 3), h.run] for h in g],
            )
        )
    return eps, out


def close_up(paths, hit, out):
    """The frame before, the blink, the frame after, and their difference (x GAIN, red where
    it blinks), cropped to the hit's box padded, side by side, CLOSE_WIDTH wide at most."""
    before, now, after = (load(p) for p in (paths[0], paths[1], paths[2]))
    w, h = now.size
    x0, y0, x1, y1 = hit.box
    pad = max(16, (x1 - x0 + y1 - y0) // 8)
    crop = (max(0, x0 - pad), max(0, y0 - pad), min(w, x1 + pad), min(h, y1 + pad))
    cw, ch = crop[2] - crop[0], crop[3] - crop[1]
    panel = (CLOSE_WIDTH - 3 * GAP) // 4
    scale = min(panel / cw, 600 / ch)
    if scale >= 1:
        scale = min(6, int(scale))
    sw, sh = max(1, int(cw * scale)), max(1, int(ch * scale))
    mean = ImageChops.add(before, after, scale=2.0)
    delta = ImageChops.difference(now, mean).convert("L")
    amp = delta.point(lambda v: min(255, v * GAIN)).convert("RGB")
    calm = ImageChops.difference(before, after).convert("L").point(lambda v: 255 if v <= 6 else 0)
    red = ImageChops.multiply(delta.point(lambda v: 255 if v > 14 else 0), calm)
    amp.paste((255, 40, 40), (0, 0), red)
    canvas = Image.new("RGB", (4 * sw + 3 * GAP, LABEL + sh), (20, 20, 20))
    draw = ImageDraw.Draw(canvas)
    labels = [
        "before",
        f"blink ({hit.run} frame{'s' if hit.run > 1 else ''})",
        "after",
        f"diff x{GAIN}",
    ]
    for i, im in enumerate([before, now, after, amp]):
        part = im.crop(crop).resize((sw, sh), Image.Resampling.LANCZOS)
        canvas.paste(part, (i * (sw + GAP), LABEL))
        draw.text((i * (sw + GAP) + 2, 2), labels[i], fill=(255, 255, 255))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    canvas.save(out)


def load(path):
    with Image.open(path) as im:
        return im.convert("RGB")


def frame_paths(folder):
    return (
        [
            os.path.join(folder, n)
            for n in sorted(os.listdir(folder))
            if n.endswith((".jpg", ".png"))
        ]
        if os.path.isdir(folder)
        else []
    )


def read_frames(paths, s, crop=None):
    """Shrunk greys, and the scale back to full size."""
    frames, scale = [], 1
    for p in paths:
        with Image.open(p) as im:
            im = im.crop(crop) if crop else im
            small = shrink(im, s.width)
            scale = im.size[0] // small.size[0]
        frames.append(small)
    return frames, scale


def facing_zigzags(records, t0, t1):
    """Whether the seat's facing turned one way and back between t0 and t1 (s, a tick's slack
    each side): the eye a replay is seen through turns with it (view.rs), so the picture did."""
    ticks = {}
    for r in records:
        if "facing" in r and t0 - 1.5 / 30 <= r["t"] <= t1 + 1.5 / 30:
            ticks[r.get("tick", r["t"])] = r["facing"]
    faces = [ticks[k] for k in sorted(ticks)]
    turns = [(b - a + 180) % 360 - 180 for a, b in zip(faces, faces[1:])]
    return any(
        abs(a) > EYE_TURN and abs(b) > EYE_TURN and (a > 0) != (b > 0)
        for a, b in zip(turns, turns[1:])
    )


def read_chunk(paths, s, start, keep, out, number, records=()):
    """Episodes in one chunk's frames, the first at `start` s, close-ups made while the frames
    are there. Hits outside `keep` (from, until) are another chunk's. With the game's state
    records, a blink while the seat's facing zigzagged is the eye's whatever the pixels say."""
    frames, scale = read_frames(paths, s)
    hits = [h for h in find_hits(frames, s, scale) if keep[0] <= start + h.index / s.fps < keep[1]]
    for h in hits:
        at = start + h.index / s.fps
        if h.light and facing_zigzags(records, at - 1 / s.fps, at + h.run / s.fps):
            h.light = False
    eps, groups = episodes_of(hits, s, start)
    for i, (ep, g) in enumerate(zip(eps, groups)):
        peak = max(g, key=lambda h: h.share)
        name = f"{number + i:02d}_{shown(ep.start).replace(':', '')}.png"
        path = os.path.join(out, "close", name)
        close_up(
            [paths[peak.index - 1], paths[peak.index], paths[peak.index + peak.run]], peak, path
        )
        ep.close = where(path)
    return eps


# The game.


def checkout_of(exe):
    """The checkout an exe was built in (its data read from there), else this one."""
    d = os.path.dirname(os.path.abspath(exe))
    while d != os.path.dirname(d):
        if os.path.exists(os.path.join(d, "Cargo.toml")) and os.path.isdir(
            os.path.join(d, "assets")
        ):
            return d
        d = os.path.dirname(d)
    return ROOT


def film(exe, replay, seat, start, length, folder, log, view=None, size=None, when=None):
    """One game run: the replay from `start` for `length` s, its frames into folder/c. Returns
    (frame paths, None) or ([], why)."""
    script = ["every 0.02"]
    if start > 0:  # opened standing still; the HUD's keys are heard only while it is on
        script += ["wait 1", "key space", "wait 0.1"]
    script += ["hud off"] + ([f"view {view}"] if view else [])
    script += ["rec c", f"wait {length:.2f}", "rec off", "quit"]
    cmd = [exe, "--replay", replay, "--seat", str(seat), "--record", folder, "--log", log]
    cmd += ["--drive", "; ".join(script)]
    if start > 0:
        start = round(start, 2)
        cmd += ["--at", f"{int(start // 60):02d}:{start % 60:05.2f}"]
    if when:
        cmd += [f"--time={when}"]
    if size:
        cmd += ["--size", f"{size[0]}x{size[1]}"]
    began = time.time()
    while True:
        run = subprocess.run(
            cmd,
            cwd=checkout_of(exe),
            check=False,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=1800,
        )
        if run.returncode != GPU_HELD or time.time() - began > GPU_WAIT:
            break
        time.sleep(GPU_AGAIN)
    paths = frame_paths(os.path.join(folder, "c"))
    if run.returncode != 0 or not paths:
        tail = "\n".join((run.stdout + run.stderr).strip().splitlines()[-8:])
        return [], f"the game failed ({run.returncode}): {tail}"
    return paths, None


def states(log):
    """The log's state records, and the match's time when recording began (its first frame's),
    None if it never did."""
    out, began = [], None
    if not os.path.exists(log):
        return out, began
    with open(log, encoding="utf-8", errors="replace") as f:
        for line in f:
            try:
                r = json.loads(line)
            except ValueError:
                continue
            if "event" not in r and "t" in r:
                out.append(r)
            elif r.get("event") == "record" and str(r.get("what", "")).startswith("on"):
                began = r["t"]
    return out, began


def state_at(records, t):
    near = min(records, key=lambda r: abs(r["t"] - t), default=None)
    if not near:
        return {}
    return {k: near[k] for k in ("tick", "body", "piece", "feet", "ev", "out") if k in near}


def scan(args, s, replay, out):
    """The replay filmed chunk by chunk; its episodes, each with its state and close-up."""
    frames_dir = os.path.join(out, "frames")
    end = args.to if args.to is not None else float("inf")
    at, eps = args.start, []
    while at < end:
        length = min(args.chunk, end - at)
        log = os.path.join(out, "chunk.jsonl")
        shutil.rmtree(frames_dir, ignore_errors=True)
        began = time.time()
        lead = LEAD if at > 0 else 0.0
        paths, why = film(
            args.exe,
            replay,
            args.seat,
            at - lead,
            length + lead + 0.3,
            frames_dir,
            log,
            when=args.time,
        )
        if why:
            print(why)
            if "no longer be made" in why:
                print(
                    "the replay was made on older data: play a new match, or give --exe a game "
                    "built in a worktree at its commit (its data is read from there)"
                )
            return None
        records, began_at = states(log)
        last = max((r["t"] for r in records), default=at + length)
        first = began_at if began_at is not None else at - lead
        found = read_chunk(paths, s, first, (at, at + length), out, len(eps) + 1, records)
        for ep in found:
            ep.state = state_at(records, ep.peak_at)
        eps += found
        print(
            f"{shown(at)}-{shown(min(at + length, last))}: {len(paths)} frames, "
            f"{len(found)} episode{'s' if len(found) != 1 else ''} ({time.time() - began:.0f} s)"
        )
        if not args.keep:
            shutil.rmtree(frames_dir, ignore_errors=True)
        if last < at + length - 0.5:
            break
        at += length
    return eps


def buffers_of(args, s, replay, ep, out):
    """The episode filmed again under `view grid`: the buffers whose tiles blink at its blinks'
    own frames (timed by the run's log) over the least share and three times their usual."""
    folder, log = os.path.join(out, "grid"), os.path.join(out, "grid.jsonl")
    shutil.rmtree(folder, ignore_errors=True)
    start = max(0.0, ep.start - 1.0)
    paths, why = film(
        args.exe,
        replay,
        args.seat,
        start,
        ep.end - start + 0.6,
        folder,
        log,
        "grid",
        GRID_SIZE,
        args.time,
    )
    if why:
        ep.regrid = why.splitlines()[0]
        return
    _, began = states(log)
    began = start if began is None else began
    tw, th = GRID_SIZE[0] // TILES, GRID_SIZE[1] // TILES
    tile_s = Settings(**{**asdict(s), "width": max(40, s.width // 2)})
    seen = []
    for k, name in enumerate(BUFFERS[: TILES * TILES]):
        x, y = (k % TILES) * tw, (k // TILES) * th
        frames, _ = read_frames(paths, tile_s, (x, y + LABEL + 6, x + tw, y + th))
        n = len(frames)
        if n < 3:
            continue
        area = frames[0].size[0] * frames[0].size[1]

        def share(t, run, frames=frames, area=area):
            return 100.0 * blink_mask(frames, t, run, tile_s)[0].histogram()[255] / area

        usual = sorted(share(t, 1) for t in range(1, n - 1))[(n - 2) // 2]
        at = [(round((t - began) * s.fps), run) for t, run in ep.blinks]
        peak = max((share(i, run) for i, run in at if 1 <= i and i + run < n), default=0.0)
        if peak > s.min_share and peak > 3 * max(usual, 0.01):
            seen.append((name, round(peak, 2), round(usual, 2)))
    ep.buffers = seen
    names = [b[0] for b in seen]
    others = ", ".join(f"{n} {p}%" for n, p, _ in seen if n != "scene") or "only the scene"
    if "scene" not in names:
        ep.regrid = "did not blink again under the grid"
    elif "depth" in names or "normals" in names:
        ep.regrid = f"what she shows moved (depth or normals blink): {others}"
    else:
        ep.regrid = others
    if not args.keep:
        shutil.rmtree(folder, ignore_errors=True)


KINDS = ("patch", "edges", "eye")
BIN = 0.5  # s: blinking time is counted in bins this long


def kind_of(ep):
    """An episode, or a report's record of one: "patch", "edges" or "eye"."""
    get = ep.get if isinstance(ep, dict) else lambda k, d=None: getattr(ep, k, d)
    return "eye" if get("eye", False) else "patch" if get("patch", True) else "edges"


def bins_of(eps, kind):
    """The BIN-long stretches of match holding a blink of that kind."""
    out = set()
    for ep in eps:
        if kind_of(ep) != kind:
            continue
        blinks = ep["blinks"] if isinstance(ep, dict) else ep.blinks
        for t, _run in blinks or [[ep["start"] if isinstance(ep, dict) else ep.start, 1]]:
            out.add(int(t // BIN))
    return out


def stretches(bins):
    """Bins as "MM:SS.s-MM:SS.s" stretches, neighbours joined."""
    out, run = [], []
    for b in sorted(bins):
        if run and b != run[-1] + 1:
            out.append(run)
            run = []
        run.append(b)
    if run:
        out.append(run)
    return [f"{shown(r[0] * BIN)}-{shown((r[-1] + 1) * BIN)}" for r in out]


def compare(eps, old):
    """Each kind's blinking against an earlier report's, by BIN-long stretches of match (whole
    episodes split and join from run to run): {kind: (seconds before, seconds now, gone, new)}."""
    out = {}
    for kind in KINDS:
        was, now = bins_of(old, kind), bins_of(eps, kind)
        out[kind] = (len(was) * BIN, len(now) * BIN, stretches(was - now), stretches(now - was))
    return out


def compared(against):
    """One line a kind."""
    words = {"patch": "patches", "edges": "edges shimmering", "eye": "the eye"}
    return [
        f"{words[k]}: {was:.1f} s blinking -> {now:.1f} s"
        + (f"; gone at {', '.join(gone)}" if gone else "")
        + (f"; new at {', '.join(new)}" if new else "")
        for k, (was, now, gone, new) in against.items()
    ]


def repro(replay, seat, t, grid=False):
    view = "view grid; " if grid else ""
    return (
        f'last_one_dry --replay "{replay}" --at {shown(max(0.0, t - 1))} --seat {seat} '
        f'--drive "{view}wait 1; key space; wait 3; quit"'
    )


def report(eps, args, replay, out, against):
    lines = [
        "# Flicker",
        "",
        f"{time.strftime('%Y-%m-%d %H:%M')}, {where(replay) if replay else where(args.frames)}"
        + (f", seat {args.seat}" if replay else ""),
        "",
    ]
    if not eps:
        lines.append("No blink.")
    else:
        lines += [
            "| # | when | what | peak | box | seat | buffers |",
            "|---|---|---|---:|---|---|---|",
        ]
        for i, ep in enumerate(eps, 1):
            st = ", ".join(f"{k} {v}" for k, v in ep.state.items() if k != "tick")
            box = f"{ep.box[0]},{ep.box[1]}-{ep.box[2] - 1},{ep.box[3] - 1}"
            lines.append(
                f"| {i} | {shown(ep.start)}-{shown(ep.end)} | {ep.kind()} | {ep.peak}% | {box} "
                f"| {st} | {ep.regrid} |"
            )
        lines += ["", "## Each", ""]
        for i, ep in enumerate(eps, 1):
            lines.append(f"{i}. {shown(ep.start)}: {ep.kind()}, peak {ep.peak}% -> {ep.close}")
            if replay:
                lines.append(f"   `{repro(replay, args.seat, ep.start, grid=True)}`")
    if against is not None:
        lines += ["", "## Against the earlier report", ""]
        lines += [f"- {line}" for line in compared(against)]
    with open(os.path.join(out, "report.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    with open(os.path.join(out, "report.json"), "w", encoding="utf-8") as f:
        json.dump(
            {
                "replay": replay,
                "seat": args.seat,
                "settings": asdict(settings_of(args)),
                "episodes": [asdict(e) for e in eps],
            },
            f,
            indent=1,
        )


def settings_of(args):
    return Settings(args.width, args.calm, args.jump, args.run, args.min, args.gap, args.fps)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("replay", nargs="?", help="a .replay file (default: the newest)")
    parser.add_argument("--seat", type=int, default=0)
    parser.add_argument("--from", dest="start", type=clock, default=0.0, metavar="MM:SS")
    parser.add_argument("--to", type=clock, metavar="MM:SS", help="default: the replay's end")
    parser.add_argument(
        "--time",
        choices=["afternoon", "dusk", "night"],
        help="the time of day she is seen at (default: a fresh playtest's)",
    )
    parser.add_argument("--chunk", type=float, default=30.0, help="s filmed per game run")
    parser.add_argument("--frames", help="read the frames in this folder instead (no game)")
    parser.add_argument(
        "--start",
        dest="frames_start",
        type=clock,
        default=0.0,
        metavar="MM:SS",
        help="--frames' first frame's time",
    )
    parser.add_argument(
        "--buffers", action="store_true", help="each episode filmed again under `view grid`"
    )
    parser.add_argument("--buffers-max", type=int, default=8)
    parser.add_argument("--against", help="an earlier report.json: each kind's blinking, gone, new")
    parser.add_argument("--keep", action="store_true", help="keep the frames filmed")
    parser.add_argument("--out", default=os.path.join(ROOT, "flicker-out"))
    parser.add_argument(
        "--exe", type=os.path.abspath, help="the game to film with (default: built now, from here)"
    )
    d = Settings()
    parser.add_argument("--width", type=int, default=d.width)
    parser.add_argument("--calm", type=int, default=d.calm)
    parser.add_argument("--jump", type=int, default=d.jump)
    parser.add_argument("--run", type=int, default=d.run)
    parser.add_argument("--min", type=float, default=d.min_share, help="percent of the picture")
    parser.add_argument("--gap", type=float, default=d.gap)
    parser.add_argument(
        "--fps", type=float, default=d.fps, help="the frames' rate (the game films 30)"
    )
    args = parser.parse_args()
    s = settings_of(args)
    out = os.path.abspath(args.out)
    shutil.rmtree(os.path.join(out, "close"), ignore_errors=True)
    os.makedirs(out, exist_ok=True)

    against = None
    if args.against:
        with open(args.against, encoding="utf-8") as f:
            old = json.load(f)["episodes"]

    replay = None
    if args.frames:
        paths = frame_paths(args.frames)
        if len(paths) < 3:
            print(f"no frames in {args.frames}")
            return 2
        eps = read_chunk(paths, s, args.frames_start, (float("-inf"), float("inf")), out, 1)
        print(f"{len(paths)} frames read")
    else:
        replay = args.replay or newest_replay()
        if not replay or not os.path.exists(replay):
            print(f"no replay: give one, or play a match (they are kept in {replays_folder()})")
            return 2
        args.exe = args.exe or built_game.fresh("flicker")
        if not (args.exe and os.path.exists(args.exe)):
            print(f"no game at {args.exe}" if args.exe else "flicker: the game does not build")
            return 2
        print(f"filming {replay}, seat {args.seat}")
        eps = scan(args, s, os.path.abspath(replay), out)
        if eps is None:
            return 2
        if args.buffers:
            light = sorted((e for e in eps if not e.eye), key=lambda e: (not e.patch, -e.peak))
            for ep in light[: args.buffers_max]:
                buffers_of(args, s, os.path.abspath(replay), ep, out)
                print(f"  {shown(ep.start)}: {ep.regrid}")
    if args.against:
        against = compare(eps, old)
    report(eps, args, replay, out, against)

    for i, ep in enumerate(eps, 1):
        print(f"{i:3d} {shown(ep.start)}  {ep.kind():38} peak {ep.peak:5.2f}%  {ep.close}")
    if against is not None:
        print(f"against {args.against}:")
        for line in compared(against):
            print(f"  {line}")
    print(f"report: {where(os.path.join(out, 'report.md'))}")
    if not eps:
        print("flicker: NONE")
        return 0
    patches = [e for e in eps if not e.eye and e.patch]
    edges = sum(not e.eye and not e.patch for e in eps)
    eye = sum(e.eye for e in eps)
    worst = f", worst {max(patches, key=lambda e: e.peak).peak}%" if patches else ""
    print(
        f"flicker: {len(eps)} episodes ({len(patches)} patches{worst}; "
        f"{edges} edges shimmering; {eye} of the eye)"
    )
    return 1


if __name__ == "__main__":
    built_game.ends_its_games()
    sys.exit(main())
