"""The brawl's and her sounds, cut and layered from public-domain recordings (ADR 0352).

    uv run --with numpy --with soundfile tools/make_foley.py RECORDINGS ORCHESTRA [NAME...]

RECORDINGS is a folder of FSD50K's clips by their Freesound number (`405112.wav`); one that is
missing is fetched. ORCHESTRA is VSCO 2 Community Edition, as for tools/make_score.py. Both are
CC0. NAME is a sound or a family (`steps`, `ship/groan`). Every take's source is in assets/audio/SOURCES.md.
"""

import sys
import urllib.request
from functools import lru_cache
from pathlib import Path

import numpy as np
import soundfile

RATE = 48_000
OUT = Path(__file__).parent.parent / "assets" / "audio"
CLIPS = "https://huggingface.co/datasets/Fhrozen/FSD50k/resolve/main/clips/{}/{}.wav"
HELD_OUT = {
    83740,
    169931,
    235586,
    352374,
    377738,
    392303,
}  # FSD50K keeps these in its eval split

recordings = Path()
orchestra = Path()


def decibels(db):
    return 10 ** (db / 20)


# ---- What a sound is cut from ----


def at_rate(x, ratio):
    """`x` played `ratio` times as fast."""
    if ratio == 1:
        return x
    n = max(2, round(len(x) / ratio))
    size = 2 ** int(np.ceil(np.log2(len(x) + 4096)))
    spectrum = np.fft.rfft(x, size)
    if ratio > 1:  # what would fold back over the top
        keep = int(len(spectrum) / ratio)
        spectrum[int(keep * 0.98) :] = 0
    fine = np.fft.irfft(np.pad(spectrum, (0, len(spectrum) - 1)), 2 * size) * 2
    at = np.arange(n) * ratio * 2
    low = np.minimum(at.astype(int), 2 * size - 2)
    part = at - low
    return fine[low] * (1 - part) + fine[low + 1] * part


@lru_cache(maxsize=64)
def recording(name):
    if isinstance(name, int):
        path = recordings / f"{name}.wav"
        if not path.exists():
            split = "eval" if name in HELD_OUT else "dev"
            urllib.request.urlretrieve(CLIPS.format(split, name), path)
    else:
        path = next(orchestra.rglob(f"{name}.wav"))
    x, rate = soundfile.read(path, always_2d=True)
    return at_rate(x.mean(1), rate / RATE)


def band(x, low=0.0, high=0.0, steep=3):
    """Only what lies between `low` and `high` Hz (0: open)."""
    size = 2 ** int(np.ceil(np.log2(len(x) + RATE // 4)))
    f = np.fft.rfftfreq(size, 1 / RATE) + 1e-3
    gain = np.ones_like(f)
    if low:
        gain /= np.sqrt(1 + (low / f) ** (2 * steep))
    if high:
        gain /= np.sqrt(1 + (f / high) ** (2 * steep))
    return np.fft.irfft(np.fft.rfft(x, size) * gain, size)[: len(x)]


def cleaned(x, deep=20.0):
    """The recording's own steady noise, taken down `deep` dB wherever nothing stands over it."""
    size, hop = 2048, 512
    if len(x) < size * 4:
        return x
    window = np.hanning(size + 1)[:-1]
    padded = np.pad(x, (size, size))
    count = (len(padded) - size) // hop + 1
    frames = np.lib.stride_tricks.sliding_window_view(padded, size)[::hop][:count] * window
    spectrum = np.fft.rfft(frames)
    level = np.abs(spectrum)
    noise = np.percentile(level, 12, axis=0) * 2.2
    open_ = np.clip((level / (noise + 1e-9)) ** 2 - 1, 0, 1)
    for axis, width in ((0, 3), (1, 5)):
        kernel = np.ones(width) / width
        open_ = np.apply_along_axis(np.convolve, axis, open_, kernel, "same")
    spectrum *= decibels(-deep) + (1 - decibels(-deep)) * open_
    out = np.zeros(len(padded))
    for i, frame in enumerate(np.fft.irfft(spectrum, size) * window):
        out[i * hop : i * hop + size] += frame
    return out[size : size + len(x)] / 1.5


@lru_cache(maxsize=64)
def hits(name, apart=0.18, under=14.0):
    """Where, in seconds, each blow of a recording begins."""
    x, n = recording(name), RATE // 100
    count = len(x) // n
    level = 10 * np.log10((x[: count * n].reshape(count, n) ** 2).mean(1) + 1e-12)
    out = []
    for i in range(count):
        rise = level[i] - (level[max(0, i - 6) : i].min() if i else -99)
        if level[i] > level.max() - under and rise > 9 and (not out or i / 100 - out[-1] > apart):
            out.append(i / 100)
    return tuple(max(0.0, at - 0.012) for at in out or [level.argmax() / 100])


def take(
    name, at=0.0, long=None, pitch=1.0, low=0.0, high=0.0, db=0.0, rise=0.002, fall=0.06, clean=0.0
):
    """A stretch of a recording at its own peak, then `db`: from `at` s, `long` s of what is heard."""
    x = recording(name)
    if clean:
        x = cleaned(x, clean)
    first = int(at * RATE)
    x = x[first : first + int(long * pitch * RATE)] if long else x[first:]
    x = band(at_rate(x, pitch), low, high)
    return shaped(x / (np.abs(x).max() + 1e-9), rise, fall) * decibels(db)


def shaped(x, rise, fall):
    x = x.copy()
    up, down = min(len(x), int(rise * RATE)), min(len(x), int(fall * RATE))
    if up:
        x[:up] *= np.sin(np.linspace(0, np.pi / 2, up)) ** 2
    if down:
        x[-down:] *= np.cos(np.linspace(0, np.pi / 2, down)) ** 2
    return x


def struck(name, i, long, before=0.0, **kept):
    """The `i`th blow of a recording."""
    at = hits(name)
    return take(name, max(0.0, at[i % len(at)] - before), long, **kept)


# ---- How it is put together ----


def layered(*parts):
    """Each part at its second: `(when, sound)`, or a sound at 0."""
    parts = [part if isinstance(part, tuple) else (0.0, part) for part in parts]
    out = np.zeros(max(int(when * RATE) + len(x) for when, x in parts))
    for when, x in parts:
        first = int(when * RATE)
        out[first : first + len(x)] += x
    return out


def thump(hertz, long, falls=1.6, db=0.0):
    """The weight under a blow: a low note that falls."""
    t = np.arange(int(long * RATE)) / RATE
    pitch = hertz * (1 + (falls - 1) * np.exp(-t * 28))
    return np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * np.exp(-t * 4.6 / long) * decibels(db)


def in_a_hall(x, seconds, db, dark=2500.0, seed=1):
    """The steel round it answering, `db` under it."""
    rng = np.random.default_rng(seed)
    t = np.arange(int(seconds * RATE)) / RATE
    answer = band(rng.standard_normal(len(t)) * np.exp(-t * 6.9 / seconds), 60, dark, steep=1)
    answer[: int(0.012 * RATE)] = 0
    size = 2 ** int(np.ceil(np.log2(len(x) + len(answer))))
    wet = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(answer, size), size)[
        : len(x) + len(answer)
    ]
    wet *= decibels(db) * np.sqrt((x**2).sum() / ((wet**2).sum() + 1e-12))
    wet[: len(x)] += x
    return wet


def pressed(x, drive):
    """Rounded over as tape does, so a blow is dense rather than spiky."""
    x = x / (np.abs(x).max() + 1e-9)
    return np.tanh(x * drive) / np.tanh(drive)


def blow(*parts, drive=1.15, fall=0.08):
    """A one-shot, ended where it is spent."""
    x = pressed(band(layered(*parts), low=28), drive)
    loud = np.nonzero(np.abs(x) > decibels(-54))[0]
    x = x[: min(len(x), loud[-1] + int(0.03 * RATE))]
    return shaped(x, 0.0005, fall)


def even(x, over=0.8, most=9.0):
    """A stretch of noise held at one level, so that its loop does not breathe."""
    n = int(over * RATE)
    size = 2 ** int(np.ceil(np.log2(len(x) + n)))
    kernel = np.hanning(n) / np.hanning(n).sum()
    power = np.fft.irfft(
        np.fft.rfft(np.pad(x**2, (n // 2, 0), "edge"), size) * np.fft.rfft(kernel, size), size
    )
    level = np.sqrt(np.maximum(power[n - 1 : n - 1 + len(x)], 1e-12))
    return x * np.clip(np.median(level) / level, decibels(-most), decibels(most))


def looped(x, seconds, cross=1.0):
    """`seconds` of it, its end crossed into its beginning at one power."""
    n, c = int(seconds * RATE), int(cross * RATE)
    while len(x) < n + c:
        x = joined(x, x, cross)
    out = x[:n].copy()
    ramp = np.linspace(0, np.pi / 2, c)
    out[:c] = out[:c] * np.sin(ramp) + x[n : n + c] * np.cos(ramp)
    return out


def joined(a, b, cross):
    c = min(int(cross * RATE), len(a) // 2, len(b) // 2)
    ramp = np.linspace(0, np.pi / 2, c)
    return np.concatenate([a[:-c], a[-c:] * np.cos(ramp) + b[:c] * np.sin(ramp), b[c:]])


def steady(name, seconds, **kept):
    """A loop's layer: a recording made even, `seconds` long, at one RMS whatever its peaks."""
    db = kept.pop("db", 0.0)
    x = looped(even(take(name, rise=0, fall=0, **kept)), seconds)
    return x / np.sqrt((x**2).mean()) * decibels(db - 18)


# ---- Feet ----


def step_wood(i):
    heel = struck(273405, 1 + 2 * i, 0.3, low=60, clean=18)
    boot = struck(405112, i, 0.3, db=-5)
    return blow(heel, boot)


def step_metal(i):
    sole = struck((421134, 421147)[i % 2], 0, 0.28, pitch=0.94 + 0.03 * i, db=-3)
    plate = struck(50724, i, 0.34, high=3200, db=-3, clean=20)
    click = struck(422687, i, 0.22, low=500, pitch=1 + 0.04 * (i % 3), db=-5)
    grating = struck(258140, i, 0.30, low=300, db=-8, clean=22, pitch=0.9 + 0.05 * (i % 4))
    return blow(plate, sole, (0.003, click), (0.006, grating))


def step_wet(i):
    heel = struck(273405, 1 + 2 * i, 0.26, clean=18, high=2500, db=-5)
    water = struck(431627, 2 + 3 * i, 0.4, low=200, clean=12, fall=0.15)
    drops = take(
        (398038, 406761, 398039, 406778, 406771)[i],
        0.0,
        0.4,
        low=300,
        pitch=1.15 + 0.04 * i,
        fall=0.15,
        db=-3,
    )
    return blow(heel, (0.006, water), (0.008, drops))


def land_wood(i):
    feet = [struck(405112, i + n, 0.34, pitch=0.8, db=-2 * n) for n in range(2)]
    boards = struck(215473, i, 0.45, pitch=1.15, high=1800, db=-6)
    floor = struck(400997, i, 0.4, high=300, db=-7)
    rattle = struck(349268 if i % 2 else 349267, 0, 0.5, pitch=0.9 + 0.08 * i, low=250, db=-10)
    return blow(feet[0], (0.028 + 0.008 * i, feet[1]), boards, floor, (0.02, rattle), drive=1.4)


def land_metal(i):
    jump = struck(421141, i % 3, 0.6, db=-1, pitch=0.9 + 0.05 * i)
    plate = struck(400866, i, 0.7, db=-3, high=5000)
    sheet = struck(340494, i, 0.5, low=200, db=-12, clean=14)
    return blow(jump, plate, (0.01, sheet), drive=1.4)


def land_wet(i):
    splash = take((398038, 398039, 404829, 406778)[i], 0.0, 0.9, pitch=0.8 + 0.05 * i)
    return blow(splash, struck(405112, i, 0.3, pitch=0.85, db=-6))


# ---- Bodies ----

SMACKS = (0, 3, 5, 7, 8, 10, 12, 13)


def impact(i):
    """A shove that lands: skin on top, a body in the middle, weight underneath."""
    slap = struck(326954, SMACKS[i], 0.2, low=300, db=-4, clean=16)
    fist = struck(413292, i, 0.2, low=120, db=-2, clean=16)
    body = struck((346692, 389665, 133282, 71274)[i % 4], 0, 0.42, db=-3)
    punch = take(348243, 0.0, 0.42, pitch=1.0 + 0.07 * (i % 5), db=-6)
    return blow(slap, (0.002, fist), (0.004, body), punch, drive=1.25)


def weight(_):
    """Under the hardest: felt more than heard."""
    deep = take(149966, 0.0, 0.9, pitch=2.2, high=140)
    return blow(
        struck(400997, 4, 0.7, high=260), deep, thump(46, 0.42, falls=2.2, db=-3), drive=1.6
    )


def body_falls(i):
    first = struck((346692, 389665, 133282, 346692)[i], 0, 0.5, pitch=0.9 + 0.06 * i)
    cloth = struck(60381, 1 + i, 0.5, low=200, db=-8, clean=16)
    heel = struck(405114, i, 0.3, pitch=0.8, db=-8)
    return blow(first, (0.05, cloth), (0.12, heel), drive=1.2)


def whoosh(i):
    """A limb through the air."""
    low = take((395336, 395339, 395341, 60007, 395353, 59992)[i], rise=0.02, fall=0.08)
    air = take(
        (395352, 395342, 60013, 395352, 395336, 395353)[i], low=250, db=-4, rise=0.02, fall=0.08
    )
    sleeve = struck(396429, i % 3, 0.3, low=500, db=-14, clean=14)
    return blow(low, (0.02, air), (0.03, sleeve), fall=0.1)


def vault(i):
    cloth = struck(60381, 1 + i, 0.6, low=120, clean=16)
    palm = struck(326954, 1 + 3 * i, 0.16, low=300, db=-6, clean=16)
    rail = struck(369088, 0, 0.5, pitch=1.0 + 0.08 * i, db=-12)
    return blow(cloth, (0.02, palm), (0.02, rail), (0.24, struck(405114, i, 0.3, db=-6)))


def grab(i):
    sleeve = struck(396429, i % 3, 0.32, low=150, clean=14, pitch=1 + 0.06 * i)
    return blow(sleeve, struck(326954, 2 + 3 * i, 0.14, low=250, db=-9, clean=16))


def breath_in(i):
    """Drawn after a hard run, or on coming up."""
    source, at, long = (
        (344417, 0.0, 0.7),
        (344416, 0.0, 0.85),
        (235586, 0.0, 0.8),
        (202271, None, 0.7),
    )[i]
    at = hits(202271)[1] if at is None else at
    return blow(
        take(source, at, long, low=250, high=9000, rise=0.05, fall=0.12, clean=18),
        drive=1.2,
        fall=0.12,
    )


def breath_out(i):
    source, k = ((235586, 1), (202271, 3), (235586, 3), (202271, 7))[i]
    return blow(struck(source, k, 0.7, low=150, rise=0.05, fall=0.2, clean=18), drive=1.1, fall=0.2)


# Each a recording, where in it and how long, seconds, and its pitch: none holds a word.
HURTS = (
    (128227, 0.05, 0.21),
    (128227, 2.20, 0.20),
    (128227, 4.17, 0.18),
    (128227, 9.87, 0.20),
    (128227, 10.47, 0.22),
    (399626, 0.57, 0.25),
    (50924, 0.01, 0.34),
    (256603, 3.65, 0.49),
)
WOMENS_EFFORTS = (
    (242622, 0.09, 0.23, 1.16),
    (242623, 0.07, 0.21, 1.12),
    (343920, 0.43, 0.15),
    (343920, 0.63, 0.13),
    (343920, 0.02, 0.10),
    (232472, 0.32, 0.17),
)
WOMENS_HURTS = (
    (343962, 0.03, 0.50),
    (343960, 0.15, 0.27),
    (343887, 0.17, 0.35),
    (377738, 0.60, 0.26),
    (232472, 2.33, 0.33),
    (232472, 4.60, 0.25),
)


VOICES = -9.0  # dB, the loudest twentieth of a second of every voice, so none stands out


def loudest(x):
    n = RATE // 20
    return 10 * np.log10(np.convolve(x**2, np.ones(n) / n, "same").max() + 1e-12)


def voice(name, at, long, pitch=1.0):
    """A voice, pressed until it is as loud as `VOICES` under a peak of -1 dB."""
    x = take(
        name,
        max(0.0, at - 0.02),
        long / pitch + 0.06,
        pitch,
        low=90,
        rise=0.008,
        fall=0.05,
        clean=14,
    )
    for drive in np.arange(1.0, 6.0, 0.25):
        y = pressed(x, drive)
        if loudest(y) >= VOICES + 1:
            break
    return shaped(y, 0.004, 0.04)


# ---- Water ----


def splash(i):
    """A body into the sea: the slap, the water thrown after it, and the hole it makes."""
    slap = struck(
        (404829, 398038, 404829, 398039, 425824, 404829)[i],
        0,
        1.9,
        pitch=(0.72, 0.7, 0.85, 0.66, 0.8, 0.95)[i],
    )
    crown = struck(
        (398038, 404829, 398039, 404829, 398038, 398039)[i], 0, 1.9, pitch=0.6 + 0.04 * i, db=-5
    )
    hole = struck(322391, 0, 1.4, high=240, pitch=0.9 + 0.06 * i, db=-10)
    return blow(slap, (0.02, crown), hole, thump(58, 0.22, db=-12), drive=1.2, fall=0.6)


def stroke(i):
    sweep = (431627, 316579, 389621, 431627, 406778)[i]
    at = (0.6, 0.0, 0.1, 8.0, 0.0)[i]
    drips = take((406757, 406761, 406763, 406765, 406771)[i], 0.0, 0.7, low=700, db=-10)
    return blow(
        take(sweep, at, 0.9, low=150, pitch=0.85, rise=0.05, fall=0.35, clean=14),
        (0.12, drips),
        drive=1.3,
        fall=0.2,
    )


def running(name, at, long, **kept):
    return take(name, at, long, rise=0.12, fall=long * 0.6, **kept)


def flood(i):
    """A hold's worth breaking in, then running."""
    burst = struck((415670, 416496, 415668, 417786)[i], 0, 2.4, pitch=0.7)
    stream = running(130368, 1 + 3 * i, 4.0, db=-3)
    deep = running(205177, 1 + 3 * i, 4.0, high=900, db=-6)
    return blow(burst, (0.05, stream), (0.05, deep), drive=1.2, fall=1.0)


def pouring(_):
    """A jet through a hole, heard near."""
    return layered(
        steady(188295, 9, low=100),
        steady(257609, 9, low=150, db=-6),
        steady(130368, 9, db=-3),
    )


def seams(_):
    """Water pressed through a seam, thin and high."""
    return layered(steady(395245, 6, low=500), steady(424971, 6, at=1, low=900, db=-3))


def under(_):
    """What is heard with the head under: her, low, and one's own bubbles."""
    sides = []
    for side in range(2):
        low = layered(
            steady(100400, 28, at=1 + side, high=420, pitch=0.5, db=0),
            steady(328616, 28, at=2 * side, high=150, pitch=0.7, db=-3),
            steady(44880, 28, high=160, pitch=0.6 + 0.05 * side, db=-6),
        )
        bubbles = looped(take(411761, side * 7.0, None, pitch=0.75, high=1500, rise=0, fall=0), 28)
        sides.append(low + bubbles / np.sqrt((bubbles**2).mean()) * decibels(-25))
    return np.stack([pressed(side, 1.3) for side in sides], 1)


def hull(_):
    """Her insides at rest: air in the trunks, steel far off, now and then a plate that settles."""
    rng = np.random.default_rng(12)
    sides = []
    for side in range(2):
        air = layered(
            steady(195091, 32, at=side, low=40, high=300, pitch=0.7, db=0),
            steady(432056, 32, high=900, pitch=0.9 + 0.1 * side, db=-7),
            steady(55041, 32, at=2 * side, low=100, high=1200, db=-13),
        )
        sides.append(air)
    for _ in range(9):
        i, when, pan = rng.integers(0, 14), rng.uniform(0.5, 28), rng.uniform(0.2, 0.8)
        far = band(creak(int(i % CREAKS)), 90, 1100)
        far = in_a_hall(far, 1.8, 2, dark=900, seed=int(i)) * decibels(-25 + rng.uniform(-4, 3))
        first = int(when * RATE)
        for side, level in enumerate((1 - pan, pan)):
            stretch = sides[side][first : first + len(far)]
            stretch += far[: len(stretch)] * level * 1.4
    return np.stack([pressed(side, 1.1) for side in sides], 1)


# ---- Her ----

CREAKS = 10


def creak(i):
    """Her timbers and panels working."""
    name, k, long, pitch = (
        (159645, 0, 1.2, 0.75),
        (159645, 3, 1.1, 0.7),
        (159645, 6, 1.4, 0.8),
        (273466, 0, 2.0, 0.8),
        (273466, 2, 1.8, 0.7),
        (402465, 0, 1.4, 0.8),
        (371023, 0, 1.4, 0.7),
        (371023, 2, 1.3, 0.6),
        (164494, 0, 1.2, 0.8),
        (265754, 11, 1.2, 0.7),
    )[i]
    wood = struck(name, k, long, before=0.03, pitch=pitch, low=50, rise=0.03, fall=0.3, clean=20)
    return blow(wood, drive=1.1, fall=0.25)


def groan(i):
    """Thousands of tons shifting: rubbed skins and doors slowed until they are plates."""
    voice, k, voice_pitch = (
        ("bassdrum_rub1_v1", 0, 0.62),
        ("bassdrum_rub2_v1", 0, 0.55),
        ("bassdrum_rub3_v1", 0, 0.70),
        ("bassdrum_rub4_v1", 0, 0.50),
        ("bassdrum_rub2_v1", 0, 0.80),
        ("bassdrum_rub1_v1", 0, 0.45),
    )[i]
    plate, at, plate_pitch = (
        (172407, 0.2, 0.30),
        (402465, 0.0, 0.32),
        (273466, 0.3, 0.28),
        (399453, 0.2, 0.42),
        (125956, 2.0, 0.30),
        (172407, 2.4, 0.24),
    )[i]
    long = 3.6 + 0.4 * (i % 3)
    moan = take(voice, k, long, pitch=voice_pitch, high=1400, rise=0.35, fall=1.2)
    steel = take(
        plate, at, long, pitch=plate_pitch, low=60, high=2600, rise=0.3, fall=1.4, db=-3, clean=22
    )
    under_it = take(100400, 3 + 3 * i, long, pitch=0.35, high=220, rise=0.6, fall=1.5, db=-6)
    settles = struck(401041, i % 2, 1.2, pitch=0.7, high=700, db=-7)
    x = layered(moan, (0.15, steel), under_it, (long * 0.55, settles))
    return blow(in_a_hall(x, 2.6, -7, dark=1800, seed=i), drive=1.7, fall=1.2)


def strike(_):
    """The ice along her side: a blow deep in her, then plates torn open one after another."""
    boom = layered(
        take(149966, 0.0, 4.0, pitch=1.5, high=160),
        take(366088, 0.0, 4.0, pitch=0.8, high=600, db=-3),
        (0.0, struck(406197, 0, 2.0, pitch=0.55, high=2500, db=-3)),
        (0.0, struck(369078, 0, 1.4, pitch=0.6, high=500, db=-2)),
        (0.05, struck(406073, 0, 0.7, pitch=0.6, low=300, db=-9)),
    )
    tearing = [
        (
            0.25,
            take(
                172407, 0.0, 4.6, pitch=0.34, low=60, high=3000, rise=0.5, fall=1.6, db=-4, clean=18
            ),
        ),
        (
            0.45,
            take(
                "gongscrape_mf", 0.0, 4.2, pitch=0.42, low=60, high=2600, rise=0.4, fall=1.8, db=-5
            ),
        ),
        (0.2, take(245581, 0.9, 4.4, pitch=0.5, low=50, high=2400, rise=0.3, fall=1.8, db=-7)),
        (
            0.3,
            take(
                188204, 2.0, 4.4, pitch=0.35, low=60, high=1800, rise=0.5, fall=1.6, db=-7, clean=16
            ),
        ),
    ]
    plates = [
        (0.55 + 0.52 * n, struck(400866, n, 1.4, pitch=0.5 + 0.04 * n, high=2200, db=-7 - n))
        for n in range(6)
    ]
    ice = [
        (
            0.1 + 0.37 * n,
            struck(
                (406071, 406074, 406076, 405634)[n % 4],
                0,
                0.6,
                pitch=0.7,
                low=350,
                db=-13 - n * 0.6,
            ),
        )
        for n in range(8)
    ]
    china = (
        0.35,
        take(421154, 2.0, 4.0, pitch=0.8, low=900, high=9000, rise=0.4, fall=2.2, db=-20),
    )
    x = layered(boom, *tearing, *plates, *ice, china)
    return blow(in_a_hall(x, 3.2, -9, dark=1500, seed=5), drive=2.2, fall=1.8)


def collapse(i):
    """A bulkhead or a deck giving way: the crack, the fall, the beams after it."""
    crack = struck((183453, 109359, 164472)[i], 0, 0.8, pitch=0.75, db=-3)
    falls = take(
        (366086, 132929, 366086)[i], (0.0, 0.0, 2.0)[i], 3.2, pitch=0.85 + 0.08 * i, fall=1.4
    )
    beams = [
        (0.3 + 0.3 * n, struck((349267, 349268)[n % 2], 0, 1.2, pitch=0.65 + 0.05 * n, db=-7 - n))
        for n in range(5)
    ]
    return blow(crack, (0.1, falls), *beams, drive=1.3, fall=1.0)


def crack(i):
    """A panel that has had enough."""
    split = struck((183453, 183451, 164472, 109359)[i], 0, 0.7, pitch=0.85)
    splinters = struck(400653, 2 + 3 * i, 0.6, low=500, db=-9, clean=14)
    body = struck(349267, 0, 0.6, pitch=0.7 + 0.08 * i, high=1500, db=-8)
    return blow(split, (0.03, splinters), body, drive=1.3)


def thud(i):
    """Something heavy that lands: a chest, a cabinet, a stove."""
    first = struck((349267, 349268, 146977, 218821)[i], 0, 0.9, pitch=0.72)
    second = struck((349268, 349267, 349268, 349267)[i], 0, 0.6, pitch=0.85, db=-7)
    return blow(
        first, struck(400997, 2 + i, 0.6, high=280, db=-6), (0.12, second), drive=1.3, fall=0.15
    )


def scrape(i):
    """Furniture going down a floor that tips."""
    if i < 3:
        drag = struck(188204, 1 + 2 * i, 1.1, pitch=0.6, low=60, rise=0.04, fall=0.35, clean=20)
    else:
        drag = struck(108268, 2 * i - 4, 1.1, pitch=0.7, rise=0.04, fall=0.35, clean=16)
    return blow(drag, drive=1.1, fall=0.3)


def burst(i):
    """A door or a panel burst in by the water behind it."""
    door = struck((218821, 406197)[i], 0, 1.6, pitch=0.7)
    split = struck((183453, 109359)[i], 0, 0.9, pitch=0.7, db=-3)
    slap = struck((398038, 425824)[i], 0, 1.6, pitch=0.65, db=-5)
    jet = running(215711, 4 + 3 * i, 4.2, db=-5)
    gurgle = struck(257609, 2 + 2 * i, 3.4, pitch=0.8, db=-7, fall=1.5)
    floor = struck(400997, i, 0.8, high=280, db=-5)
    return blow(
        door, (0.01, split), floor, (0.04, slap), (0.06, jet), (0.06, gurgle), drive=1.4, fall=1.0
    )


def quench(i):
    """The sea on a furnace: coals that scream."""
    hiss = take(21066, hits(21066)[(1, 4)[i]], 3.6, pitch=0.8, low=100, fall=1.8, clean=12)
    roar = take(387924, 2 + 6 * i, 2.6, high=900, rise=0.02, fall=2.0, db=-6)
    return blow(hiss, roar, struck(386215, 0, 0.8, pitch=0.5, db=-13), drive=1.25, fall=0.8)


BEAT = 0.8  # seconds a crank takes to come round: 75 turns a minute


def engine(_):
    """Her engines through a bulkhead: cranks, a pump's knock, steam let go at each stroke."""
    turns, long = 8, 8 * BEAT
    bed = layered(
        steady(328615, long, low=30),
        steady(386789, long, pitch=0.6, high=900, db=-6),
        steady(55041, long, low=200, db=-14),
    )
    out = np.concatenate([bed, np.zeros(RATE)])
    for turn in range(turns):
        for part, (name, pitch, high, db) in enumerate(
            (
                (400997, 0.8, 300, -13),
                (401126, 0.9, 420, -18),
                (400997, 0.92, 340, -16),
                (401126, 0.75, 380, -18),
            )
        ):
            first = int((turn + part / 4) * BEAT * RATE)
            knock = struck(name, turn % 3, 0.5, pitch=pitch, high=high, db=db)
            out[first : first + len(knock)] += knock
        rod = struck(386374, turn % 5, 0.18, pitch=0.6, low=200, high=1500, db=-24, clean=12)
        puff = take(
            203175,
            1 + 0.37 * turn,
            0.36,
            pitch=0.8,
            low=300,
            high=2400,
            rise=0.08,
            fall=0.24,
            db=-23,
        )
        for part, x in ((0.5, rod), (0.25, puff), (0.75, puff * 0.7)):
            first = int((turn + part) * BEAT * RATE)
            out[first : first + len(x)] += x
    n = int(long * RATE)
    out[:RATE] += out[n : n + RATE]
    return pressed(out[:n], 1.4)


def steam(_):
    """Her boilers blowing off up the funnels: an edge over a roar."""
    return layered(steady(398077, 8, low=500), steady(387924, 8, at=2, high=900, db=-4))


def furnace(_):
    x = layered(
        steady(387924, 8, at=6, low=40, high=700, pitch=0.8, db=0),
        steady(249418, 8, low=80, high=7000, db=-3),
        steady(234548, 8, at=2, low=40, high=500, db=-6),
    )
    crackle = looped(take(249418, 1.0, None, low=1500, clean=20, rise=0, fall=0), 8)
    return pressed(x + crackle / np.abs(crackle).max() * decibels(-12), 1.3)


def horn(_):
    """Three notes at once, from the funnel."""
    blast = take(352374, hits(352374)[0], 6.0, low=60, rise=0.08, fall=1.4)
    chord = take(
        352374, hits(352374)[0], 6.0, pitch=0.749, low=50, high=3000, rise=0.12, fall=1.6, db=-5
    )
    return blow(in_a_hall(layered(blast, chord), 3.0, -12, dark=1600), drive=1.4, fall=1.6)


def bell(_):
    return blow(
        take(353233, hits(353233)[0], 3.6, low=200, fall=1.4, clean=14), drive=1.1, fall=1.2
    )


FAMILIES = {
    "steps/wood": (step_wood, 8),
    "steps/metal": (step_metal, 8),
    "steps/wet": (step_wet, 5),
    "brawl/land_wood": (land_wood, 4),
    "brawl/land_metal": (land_metal, 4),
    "brawl/land_wet": (land_wet, 4),
    "brawl/impact": (impact, 8),
    "brawl/thump": (weight, 0),
    "brawl/fall": (body_falls, 4),
    "brawl/whoosh": (whoosh, 6),
    "brawl/vault": (vault, 4),
    "brawl/grab": (grab, 4),
    "brawl/splash": (splash, 6),
    "brawl/stroke": (stroke, 5),
    "voice/hurt": (lambda i: voice(*HURTS[i]), len(HURTS)),
    "voice/womans_effort": (lambda i: voice(*WOMENS_EFFORTS[i]), len(WOMENS_EFFORTS)),
    "voice/womans_hurt": (lambda i: voice(*WOMENS_HURTS[i]), len(WOMENS_HURTS)),
    "body/in": (breath_in, 4),
    "body/out": (breath_out, 4),
    "ship/creak": (creak, CREAKS),
    "ship/groan": (groan, 6),
    "ship/strike": (strike, 0),
    "ship/collapse": (collapse, 3),
    "ship/crack": (crack, 4),
    "ship/thud": (thud, 4),
    "ship/scrape": (scrape, 5),
    "ship/burst": (burst, 2),
    "ship/flood": (flood, 4),
    "ship/quench": (quench, 2),
    "ship/horn": (horn, 0),
    "ship/bell": (bell, 0),
    "ship/engine": (engine, 0),
    "ship/pour_loop": (pouring, 0),
    "ship/seams": (seams, 0),
    "ship/steam": (steam, 0),
    "ship/furnace": (furnace, 0),
    "beds/under": (under, 0),
    "beds/hull": (hull, 0),
}


KEPT = {  # another author's, better than what is made here
    "brawl/land_wet_0",
    "brawl/land_wet_1",
}


def write(name, x, peak=-1.0):
    x = x - x.mean(0)
    x = x / np.abs(x).max() * decibels(peak)
    if name.startswith("voice/"):
        x *= decibels(min(0.0, VOICES - loudest(x)))
    path = OUT / f"{name}.{'ogg' if name.startswith('beds/') else 'wav'}"
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.suffix == ".ogg":
        with soundfile.SoundFile(
            path, "w", RATE, x.shape[1], format="OGG", subtype="VORBIS"
        ) as file:
            for first in range(0, len(x), 4096):
                file.write(x[first : first + 4096])
    else:
        dither = np.random.default_rng(0).triangular(-1, 0, 1, x.shape) / 32768
        soundfile.write(path, x + dither, RATE, subtype="PCM_16")
    print(f"{name}: {len(x) / RATE:.2f} s", flush=True)


def main(asked):
    for family, (made, count) in FAMILIES.items():
        for i in range(max(1, count)):
            name = f"{family}_{i}" if count else family
            if name in KEPT:
                continue
            if not asked or any(name.startswith(one) for one in asked):
                write(name, made(i))


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    recordings, orchestra = Path(sys.argv[1]), Path(sys.argv[2])
    main(sys.argv[3:])
