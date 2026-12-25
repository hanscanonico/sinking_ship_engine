"""The intro film's effects: one stereo track for each shot, laid to the reel's own cut (ADR 0370).

    uv run --with numpy --with soundfile tools/make_film_sound.py RECORDINGS ORCHESTRA [SHOT...]

RECORDINGS and ORCHESTRA are tools/make_foley.py's: public-domain clips, fetched where missing. The
shots' seconds, the bell's strokes, her lamps' failures and the lens going under are read from
assets/film/intro.json, so a cut that moves is a run of this away. A track starts with its shot and
rings on over the next. Levels are the mix's own: none is brought up to full scale by itself. Every
clip's author is in assets/audio/SOURCES.md.
"""

import sys
from functools import lru_cache
from pathlib import Path

import make_foley as foley
import numpy as np
import soundfile
from film_reel import CLIMBS, ROOT, SHOTS, SHUTS, arcs, dips, parts
from make_foley import (
    RATE,
    band,
    crack,
    creak,
    decibels,
    groan,
    layered,
    scrape,
    shaped,
    steady,
    struck,
    take,
    thud,
    thump,
)

AUDIO = ROOT / "assets" / "audio"
CEILING = decibels(-1.0)


# ---- How a track is laid ----


def sided(x, pan=0.0):
    """Mono stood at `pan`, -1 left to 1 right, at one power; stereo as it is."""
    if x.ndim == 2:
        return x
    turn = (pan + 1) * np.pi / 4
    return np.stack([x * np.cos(turn), x * np.sin(turn)], 1) * np.sqrt(2)


class Track:
    def __init__(self, name, rings=1.2, on=()):
        """A shot's, and on through those cut to after it that have none of their own."""
        self.shot, self.rings = SHOTS[name], rings
        self.long = sum(SHOTS[each]["seconds"] for each in (name, *on))
        self.all = self.long + rings
        self.out = np.zeros((int(self.all * RATE), 2))

    def put(self, at, x, db=0.0, pan=0.0):
        """A sound from `at` s, its peak at `db`; begun before the cut, what is left of it."""
        x = sided(x, pan) * decibels(db)
        first = int(at * RATE)
        x, first = x[max(0, -first) :], max(first, 0)
        x = x[: max(0, len(self.out) - first)]
        self.out[first : first + len(x)] += x

    def bed(self, x, *levels):
        """A sound that lies under the shot, its level by `(second, dB)`."""
        x = sided(x)
        t = np.arange(len(x)) / RATE
        self.put(0, x * decibels(np.interp(t, *zip(*levels)))[:, None])

    def done(self):
        n = int(self.long * RATE)
        self.out[n:] *= np.cos(np.linspace(0, np.pi / 2, len(self.out) - n))[:, None] ** 1.5
        return self.out


def spread(name, seconds, at=0.0, apart=4.0, middle=0.35, **kept):
    """A steady recording on both sides, each from a stretch of its own."""
    a, b = (steady(name, seconds, at=at + side * apart, **kept) for side in (0, 1))
    return np.stack([a + middle * b, b + middle * a], 1) / np.sqrt(1 + middle**2)


def wet(x, seconds, db, dark=4000.0, seed=0, before=0.015):
    """What stands round it answering from both sides, `db` under it."""
    x = sided(x)
    rng = np.random.default_rng(seed)
    n = int(seconds * RATE)
    t = np.arange(n) / RATE
    out = np.pad(x, ((0, n), (0, 0)))
    size = 2 ** int(np.ceil(np.log2(len(out) + n)))
    one = np.fft.rfft(x.mean(1), size)
    for side in (0, 1):
        answer = band(rng.standard_normal(n) * np.exp(-6.9 * t / seconds), 80, dark, steep=1)
        answer[: int(before * RATE)] = 0
        tail = np.fft.irfft(one * np.fft.rfft(answer, size), size)[: len(out)]
        out[:, side] += tail * decibels(db) * np.sqrt((x**2).sum() / 2 / ((tail**2).sum() + 1e-12))
    return out


def band_of(x, high):
    """Both sides of it under `high` hertz."""
    return np.stack([band(side, high=high) for side in x.T], 1)


def muffled(x, *corners, steep=2):
    """A low-pass that moves: its corner in Hz by `(second, hertz)`."""
    x = sided(x)
    size, hop = 1024, 256
    window = np.sqrt(np.hanning(size + 1)[:-1])
    f = np.fft.rfftfreq(size, 1 / RATE)
    when, hertz = zip(*corners)
    padded = np.pad(x, ((size, size), (0, 0)))
    out = np.zeros_like(padded)
    for first in range(0, len(padded) - size, hop):
        corner = np.exp(np.interp((first - size / 2) / RATE, when, np.log(hertz)))
        gain = 1 / np.sqrt(1 + (f / corner) ** (2 * steep))
        piece = np.fft.rfft(padded[first : first + size] * window[:, None], axis=0)
        out[first : first + size] += (
            np.fft.irfft(piece * gain[:, None], size, axis=0) * window[:, None]
        )
    return out[size : size + len(x)] / 2


def away(x, metres):
    """What the air between leaves of it."""
    if x.ndim == 2:
        return np.stack([away(side, metres) for side in x.T], 1)
    return band(x, high=max(700.0, 12_000 * np.exp(-metres / 130)), steep=1)


@lru_cache(maxsize=64)
def ours(name):
    """One of the game's own sounds."""
    path = next(path for end in ("wav", "ogg") if (path := AUDIO / f"{name}.{end}").exists())
    x, rate = soundfile.read(path, always_2d=True)
    sides = [foley.at_rate(side, rate / RATE) for side in x.T]
    return np.stack(sides, 1) if len(sides) == 2 else sides[0]


def of_ours(name, pitch=1.0, long=None, low=0.0, high=0.0):
    x = foley.at_rate(ours(name), pitch)
    x = x[: int(long * RATE)] if long else x
    return shaped(band(x, low, high), 0.001, 0.08 if long else 0.0)


# ---- What several shots hear ----


def falters(track, name, db, high=9000.0, pan=0.0, after=0.0):
    """Each failure of her lamps heard: a tick, and the current through what is left."""
    for i, (at, long) in enumerate(dips(name)):
        at += after
        if long:
            hum = take(
                341612, 0.2 + 0.5 * (i % 5), long + 0.05, low=140, high=high, rise=0.004, fall=0.03
            )
            tick = take(262635, 0.13, 0.05, high=high, fall=0.04)
            track.put(at, layered(hum, (0.0, tick * 0.7)), db, pan)


def arcs_heard(track, name, db, high=9000.0, pan=0.0, rings=0.9):
    """Each arc as it is seen: a snap that strikes twice more, and the current through it."""
    for i, (at, hard) in enumerate(arcs(name)):
        burns = struck(396240, i, 0.36, pitch=0.85, low=160, high=high, rise=0.001, fall=0.2)
        snap = take(262635, 0.13, 0.06, pitch=0.8 + 0.09 * (i % 5), high=high, fall=0.05)
        x = layered(burns * 0.8, snap, (0.085, snap * 0.65), (0.21, snap * 0.4))
        lies = pan + 0.3 * np.sin(2.4 * i)
        track.put(at, wet(x, rings, -11, dark=high / 2, seed=i), db + 14 * (hard - 1), lies)


CRIES = (
    (391358, 0.03, 1.1),
    (391358, 1.32, 1.05),
    (391358, 2.5, 1.2),
    (391362, 0.05, 1.0),
    (391362, 1.35, 1.0),
    (391362, 2.6, 1.3),
    (336537, 1.12, 0.75),
    (336537, 3.17, 0.5),
    (336538, 7.1, 1.3),
    (336538, 9.4, 1.4),
)


def cry(i, **kept):
    name, at, long = CRIES[i]
    return take(name, at, long / kept.get("pitch", 1.0), rise=0.02, fall=0.25, **kept)


def crowd(seconds, count, seed, dark=1500.0, wide=0.8):
    """Hundreds crying out, too far off for any one of them to be told."""
    rng = np.random.default_rng(seed)
    out = np.zeros((int((seconds + 2) * RATE), 2))
    for _ in range(count):
        x = cry(int(rng.integers(len(CRIES))), pitch=rng.uniform(0.74, 1.18), high=dark, low=220)
        x = sided(x, rng.uniform(-wide, wide)) * decibels(rng.uniform(-15, 0))
        first = int(rng.uniform(0, seconds) * RATE)
        out[first : first + len(x)] += x[: len(out) - first]
    out = wet(out, 4.0, 4, dark=dark, seed=seed)[: int(seconds * RATE)]
    return out / np.sqrt((out**2).mean()) * decibels(-18)


def runs(name, seconds, at=0.0, apart=5.0, **kept):
    """A recording as it is, its own swells kept, on both sides from two stretches of it."""
    sides = []
    for side in (0, 1):
        x = take(name, at + side * apart, None, rise=0, fall=0, **kept)
        while len(x) < seconds * RATE:
            x = foley.joined(x, x, 0.8)
        sides.append(x[: int(seconds * RATE)])
    return level(np.stack(sides, 1))


def level(x):
    """At the loudness a bed is given its levels over."""
    return x / np.sqrt((x**2).mean()) * decibels(-18)


def mixed(*parts):
    return sum(x * decibels(db) for db, x in parts)


def surges(seconds, pitch, high, every, seed):
    """One wave breaking after another."""
    rng = np.random.default_rng(seed)
    out = np.zeros((int((seconds + 6) * RATE), 2))
    at = 0.0
    while at < seconds + 1:
        first, turns = (0.2, 4.6, 18.8)[rng.integers(3)], pitch * rng.uniform(0.9, 1.1)
        x = take(376799, first, 3.2, pitch=turns, low=50, high=high, rise=0.4, fall=1.6)
        x = sided(x, rng.uniform(-0.6, 0.6)) * decibels(rng.uniform(-6, 0))
        i = int(at * RATE)
        out[i : i + len(x)] += x[: len(out) - i]
        at += every * rng.uniform(0.8, 1.2)
    return level(out[RATE : RATE + int(seconds * RATE)])


def wind(track, *levels):
    """Round the mast, in its wires and its stays."""
    n = track.all
    aloft = mixed(
        (0, runs(407014, n, at=1, apart=4)),
        (-3, runs(361414, n, at=2, apart=7, pitch=0.8)),
        (-6, runs(179906, n, at=0.1, apart=0.5, low=160)),
    )
    track.bed(level(aloft), *levels)


def night(track, *levels, at=1.0):
    """The open sea, near: small waves, and nothing else for miles."""
    track.bed(runs(400660, track.all, at=at, apart=6, pitch=0.8, high=4000), *levels)


def seethes(track, *levels, at=5.0):
    """The sea past her side."""
    n = track.all
    way = mixed(
        (0, runs(379906, n, at=at, apart=9, pitch=0.8, high=3000)),
        (0, runs(400660, n, at=2, apart=5, pitch=0.7)),
        (-6, surges(n, 0.75, 5000, 1.2, 1)),
        (-9, runs(328615, n, apart=2, high=300)),
    )
    track.bed(level(way), *levels)


def off_her_stem(track, *levels):
    """The wave she throws at full way: it tears open, falls over on itself and hisses out."""
    n = track.all
    wave = mixed(
        (0, runs(361309, n, at=3, apart=8, pitch=0.8, low=70, high=6000)),
        (-2, surges(n, 0.85, 7000, 0.75, 5)),
        (-5, runs(395105, n, at=1, apart=8, low=1800, high=9000)),
        (-7, runs(130368, n, at=2, apart=6, pitch=0.55, low=45, high=700)),
    )
    track.bed(level(wave), *levels)


def torrent(seconds, seed=1):
    """The sea coming in: its body, what it says in a passage, and its waves."""
    return level(
        mixed(
            (-6, runs(361309, seconds, at=1, apart=9, pitch=0.6, low=50)),
            (0, runs(130368, seconds, at=1, apart=6, pitch=0.5, low=60)),
            (0, surges(seconds, 0.6, 5000, 1.1, seed)),
        )
    )


def rumble(seconds, high=200):
    """Weight that is felt more than heard."""
    return runs(430977, seconds, at=0.6, apart=0.8, pitch=0.5, high=high)


def people(track, count, seed, *levels, high=3500, cries=-14.0):
    """On her decks: a murmur, and here and there one who cries out."""
    n = track.all
    near = runs(260122, n, at=6, apart=6, low=150, high=high)
    near = level(wet(near, 2.5, 0, dark=high, seed=4)[: int(n * RATE)])
    track.bed(level(mixed((0, near), (cries, crowd(n, count, seed, dark=high / 2)))), *levels)


def stroke_of_the_bell():
    near = take(353233, 0.105, 3.8, low=180, clean=14, fall=1.2)
    under = take(353233, 0.105, 3.8, pitch=0.5, low=120, high=2600, clean=14, fall=1.6, db=-13)
    return wet(layered(near, under), 1.6, -17, dark=5000, seed=3)


def gong(db=0.0):
    """The telegraph's: two strokes."""
    one = take(221515, 0.0, 0.9, pitch=1.12, low=500, fall=0.5)
    return layered(one, (0.16, one)) * decibels(db)


ICE = (406071, 406074, 406076, 405634)


def scrapes(seconds, seed=1):
    """Ice dragged along her plates, and what breaks off it."""
    drags = mixed(
        (0, runs(10360, seconds, at=0.3 * seed, apart=6, pitch=0.42, low=45, high=3800)),
        (-2, runs(10362, seconds, at=0.6 * seed, apart=5, pitch=0.4, low=45, high=3200)),
        (-5, runs(375551, seconds, at=0.5, apart=2, pitch=0.4, low=40, high=2500)),
    )
    rng = np.random.default_rng(seed)
    out, at = np.zeros_like(drags), 0.0
    while at < seconds - 0.2:
        breaks = struck(ICE[rng.integers(4)], 0, 0.5, pitch=rng.uniform(0.4, 0.8), low=140)
        first = int(at * RATE)
        x = sided(breaks, rng.uniform(-0.7, 0.7))[: len(out) - first]
        out[first : first + len(x)] += x * decibels(rng.uniform(-10, 0))
        at += rng.exponential(0.09)
    return level(mixed((0, level(drags)), (-5, level(out))))


def hall(seconds):
    """Her dining saloon, some two hundred at their tables."""
    return mixed(
        (0, spread(174229, seconds, at=1, apart=8, middle=0.5, low=90, high=8500)),
        (-5, runs(260123, seconds, at=2, apart=9, low=120)),
    )


def groans(track, at, i, db, pan=0.0, pitch=1.0, metres=0.0, rings=3.0, back=-7.0):
    x = foley.at_rate(groan(i), pitch)
    x = away(x, metres) if metres else x
    track.put(at, wet(x, rings, back, dark=1300, seed=i), db, pan)


# ---- Her voyage, and the ice ----


def stars():
    t = Track("stars", 1.0)
    night(t, (0, -60), (1.6, -20), (8, -13))
    t.bed(runs(364694, t.all, at=1, apart=7, pitch=0.8, high=5000), (0, -60), (3, -24), (8, -16))
    t.bed(runs(407014, t.all, at=1, apart=4, high=2500), (0, -60), (2, -26), (8, -24))
    t.bed(steady(328615, t.all, high=130), (0, -70), (3.6, -50), (8, -21))
    t.put(5.6, wet(away(of_ours("ship/bell", 0.9), 200), 5.0, 2, dark=1400, seed=8), -38, 0.1)
    return t.done()


def bow():
    t = Track("bow", 0.35)
    seethes(t, (0, -15), (3, -9), (6.4, -4))
    off_her_stem(t, (0, -22), (3, -9), (6.4, 0))
    t.bed(ours("ship/engine")[: int(t.all * RATE)], (0, -20), (6.4, -10))
    t.bed(spread(398077, t.all, low=120, high=1500), (0, -28), (6.4, -21))
    t.bed(runs(407014, t.all, at=1, apart=4, high=3000), (0, -22), (6.4, -22))
    for at, first, db, pan in ((0.8, 0.2, -15, -0.3), (2.6, 4.6, -11, 0.2), (4.6, 18.8, -5, -0.1)):
        slap = take(376799, first, 2.4, pitch=0.72, high=4500, rise=0.3, fall=1.5)
        t.put(at, slap, db, pan)
    return t.done()


def nest():
    t = Track("nest", 0.06)
    wind(t, (0, -5), (2.4, 0), (5, -4))
    t.bed(runs(400660, t.all, at=4, apart=6, pitch=0.6, high=900), (0, -20), (5, -20))
    t.bed(steady(328615, t.all, high=110), (0, -26), (5, -26))
    t.put(0.9, band(creak(3), 160), -17, -0.5)
    t.put(3.3, band(creak(5), 160), -18, 0.5)
    t.put(2.3, wet(take(353233, 0.105, 1.4, low=900, fall=1.0), 1.5, -8, seed=2), -30, -0.35)
    t.put(1.5, of_ours("body/out_1"), -24, 0.05)
    t.put(4.0, of_ours("body/out_3", 0.92), -26, 0.35)
    return t.done()


def salon():
    t = Track("salon", 0.05)
    t.bed(hall(t.all), (0, -3), (5.5, -3))
    t.bed(steady(328615, t.all, high=110), (0, -30), (5.5, -30))
    tings = ((0.35, 0.38, -15), (1.15, 1.62, -21), (2.05, 3.25, -17), (2.9, 5.12, -22))
    tings += ((3.6, 6.98, -16), (4.35, 9.92, -21), (4.9, 12.0, -18))
    for i, (at, first, db) in enumerate(tings):
        ting = take(316643, first, 0.7, low=350, high=9000, fall=0.4)
        t.put(at, wet(ting, 1.1, -9, seed=i), db, np.sin(i * 2.3) * 0.7)
    for at, first, db, pan in (
        (1.7, 0.5, -18, 0.35),
        (1.78, 2.72, -21, 0.42),
        (4.0, 4.55, -22, -0.5),
    ):
        clink = take(419471, first, 0.8, low=900, fall=0.6)
        t.put(at, wet(clink, 1.2, -10, seed=9), db, pan)
    return t.done()


def flower():
    """The same room, gone back now that there are only the two of them: her sleeve, a pin, his breath."""
    t = Track("flower", 0.06)
    t.bed(hall(t.all), (0, -10), (3.2, -13))
    t.bed(steady(328615, t.all, high=110), (0, -28), (3.2, -28))
    for at, first, pitch, db, pan in (
        (0.05, 0.05, 1.0, -9, -0.15),
        (0.72, 0.4, 1.25, -14, 0.1),
        (1.5, 0.1, 0.9, -11, -0.25),
    ):
        sleeve = take(396429, first, 0.9, pitch=pitch, low=350, high=7000, rise=0.15, fall=0.4)
        t.put(at, wet(sleeve, 0.5, -18, seed=4), db, pan)
    t.put(1.0, take(419471, 4.55, 0.3, pitch=1.9, low=2500, fall=0.2), -27, 0.05)
    t.put(1.75, of_ours("body/out_2", 1.05), -17, 0.2)
    for i, (at, first, db) in enumerate(((0.5, 5.12, -27), (2.3, 9.92, -25))):
        ting = take(316643, first, 0.7, low=350, high=6000, fall=0.4)
        t.put(at, wet(ting, 1.3, -5, seed=i), db, 0.6 - i)
    return t.done()


def eyes():
    """The wind goes out of his ears when he sees it."""
    t = Track("eyes", 0.5)
    wind(t, (0, -3), (1.3, -6), (1.9, -24), (3.4, -17))
    t.bed(rumble(t.all, 120), (0, -60), (2.0, -34), (3.4, -12))
    for at, db in ((0.45, -17), (1.3, -14), (2.1, -8), (2.8, -5)):
        t.put(at, of_ours("body/heart", long=0.6), db)
    t.put(0.2, of_ours("body/out_0"), -22)
    t.put(1.86, take(344417, 0.08, 0.42, low=250, fall=0.12), -14)
    return t.done()


def shape():
    t = Track("shape", 0.6)
    t.bed(rumble(t.all, 160), (0, -14), (1.2, -11), (3.8, -4))
    night(t, (0, -12), (3.8, -8), at=8)
    t.bed(runs(279047, t.all, at=8.2, apart=2, pitch=0.6, high=2500), (0, -20), (3.8, -12))
    t.bed(runs(410369, t.all, at=0.4, apart=1, pitch=0.6), (0, -22), (2, -14), (3.8, -16))
    for at, first, db, pan in ((0.75, 1.02, -9, 0.3), (2.35, 1.42, -6, -0.1)):
        t.put(at, wet(take(177214, first, 0.5, pitch=0.42), 3.2, 1, dark=3000, seed=3), db, pan)
    groans(t, 1.5, 2, -15, 0.2, pitch=0.7, metres=120)
    return t.done()


def bells():
    t = Track("bells", 3.4)
    wind(t, (0, -10), (2, -10), (2.2, -30))
    strokes = next(p["struck"] for p in t.shot["props"] if p["part"] == "nest_bell")
    for i, at in enumerate(strokes):
        t.put(at - 0.14, take(396429, 0.05 + 0.2 * i, 0.3, low=250, fall=0.1), -27, 0.1)
        t.put(at, stroke_of_the_bell(), (-5, -4, -3)[i], 0.12)
    return t.done()


def shout():
    t = Track("shout", 0.05)
    wind(t, (0, -10), (3.2, -6))
    t.bed(rumble(t.all, 120), (0, -34), (3.2, -16))
    seethes(t, (0, -20), (3.2, -12))
    # He swings round, his hands come down on the rim, and one is flung back at the ice.
    t.put(0.0, take(396429, 0.05, 0.4, low=250, fall=0.2), -22, -0.1)
    t.put(0.34, of_ours("steps/wood_3", 0.8), -15, -0.15)
    t.put(1.28, take(396429, 0.05, 0.4, low=250, fall=0.2), -21, -0.3)
    t.put(2.62, take(328760, 0.9, 0.62, low=250, rise=0.03, fall=0.05), -12, 0.45)
    return t.done()


def bridge():
    t = Track("bridge", 0.25)
    ends = t.long
    t.put(0, wet(take(269380, 1.5, 0.62, low=300, fall=0.03), 0.5, -11, seed=1), -11, -0.55)
    t.bed(steady(328615, t.all, high=140), (0, -20), (ends, -18))
    t.bed(runs(407014, t.all, at=1, apart=4, high=600), (0, -20), (ends, -18))
    t.bed(rumble(t.all, 120), (0, -30), (ends, -16))
    t.put(0, take(414469, 0.18, 2.6, low=1300), -25, -0.35)
    # He is in at a run, and turns to the telegraph.
    for i, (at, db) in enumerate(((-0.02, -9), (0.24, -10), (0.49, -13), (1.98, -14), (2.26, -11))):
        step = of_ours(f"steps/wood_{i + 2}", 0.94)
        t.put(at, wet(step, 0.45, -13, seed=i), db, 0.6 - 0.12 * i if i < 3 else 0.35)
    t.put(0.62, take(396429, 0.3, 0.35, low=250, fall=0.2), -22, 0.3)
    t.put(1.92, take(396429, 0.05, 0.5, pitch=0.9, low=200, fall=0.25), -17, 0.4)
    return t.done()


def rings():
    """The order rung down: from full ahead to full astern, a stroke of its bell at each it passes."""
    t = Track("rings", 0.7)
    t.bed(steady(328615, t.all, high=150), (0, -20), (t.long, -18))
    t.bed(rumble(t.all, 140), (0, -18), (t.long, -14))
    turns = next(prop for prop in t.shot["props"] if prop["part"] == "order_lever")["worked"]
    throws, stops = turns[0][0], turns[1][0]
    grips = next(g["from"] + g["over"] for g in t.shot["extras"][0]["grasps"] if g["from"] > 0)
    t.put(0.0, take(396429, 0.05, 0.45, pitch=0.85, low=200, fall=0.2), -14, 0.3)
    t.put(0.12, wet(of_ours("steps/wood_4", 0.82), 0.45, -13, seed=1), -10, 0.3)
    palm = layered(take(386206, 0.12, 0.34, pitch=0.62, fall=0.05), (0.004, thud(2) * 0.25))
    t.put(grips, wet(palm, 0.4, -14, seed=2), -10, -0.2)
    # Brass on brass all the way round.
    t.put(throws, take(386172, 0.05, stops - throws + 0.1, pitch=1.1, low=300, high=7000), -13)
    one = take(221515, 0.0, 0.9, pitch=1.12, low=500, fall=0.6)
    for n, at in enumerate(np.linspace(throws + 0.05, stops - 0.02, 5)):
        t.put(at, wet(one, 0.8, -11, seed=n), -13 + n, -0.2 + 0.1 * n)
    clunk = layered(take(386206, 0.12, 0.34, pitch=0.45, fall=0.1), thud(1) * 0.6)
    t.put(stops, wet(clunk, 0.6, -11, seed=7), -6, 0.2)
    t.put(turns[2][0], take(386206, 0.12, 0.2, pitch=0.7, fall=0.1), -15, 0.2)
    t.put(stops + 0.03, wet(gong(), 1.0, -9, seed=8), -5, 0.15)
    t.put(stops + 0.06, wet(of_ours("body/out_2", 0.92), 0.4, -15, seed=9), -14, 0.3)
    return t.done()


def helm():
    """The wheel spun hard over, hand over hand, and the engine room's answer from below."""
    t = Track("helm", 0.25)
    t.bed(steady(328615, t.all, high=150), (0, -18), (t.long, -14))
    t.bed(rumble(t.all, 140), (0, -15), (t.long, -7))
    for n, (at, pitch) in enumerate(((0.0, 0.62), (0.62, 0.66), (1.2, 0.7))):
        t.put(at, take(386172, 0.05, 0.75, pitch=pitch, high=5200, fall=0.2), -12, 0.1 * n - 0.1)
    holds = (g for g in t.shot["extras"][0]["grasps"] if isinstance(g.get("on"), dict))
    for n, at in enumerate(sorted(g["from"] + g["over"] for g in holds if g["from"] > 0)):
        palm = take(386206, 0.12, 0.24, pitch=0.85 + 0.07 * (n % 3), fall=0.1)
        t.put(at - 0.02, wet(palm, 0.4, -14, seed=n), -13, 0.15 * (-1) ** n)
        t.put(at - 0.16, take(396429, 0.3, 0.25, pitch=1.1, low=300, fall=0.12), -22, 0.1)
    t.put(0.8, band(creak(5), 160), -12, 0.1)
    t.put(0.22, of_ours("body/out_2", 0.95), -16, 0.1)
    t.put(1.05, of_ours("body/in_2", 0.95), -19, 0.1)
    t.put(0.42, wet(away(gong(), 60), 1.0, -4, dark=3000, seed=6), -15, 0.45)
    groans(t, 0.9, 3, -19, -0.1, pitch=0.6, metres=40)
    return t.done()


def looms():
    """It climbs all the way to the blow."""
    t = Track("looms", 0.1)
    seethes(t, (0, -9), (4.2, -2))
    off_her_stem(t, (0, -10), (4.2, -3))
    turning = ours("ship/engine")[int(0.2 * RATE) :][: int(t.all * RATE)]
    shudder = 1 + 0.45 * np.sin(2 * np.pi * 5.2 * np.arange(len(turning)) / RATE)
    t.bed(turning * shudder, (0, -14), (4.2, -5))
    t.bed(rumble(t.all, 160), (0, -20), (2, -13), (4.2, -1))
    t.bed(runs(279047, t.all, at=8.2, apart=2, pitch=0.8, high=4000), (0, -26), (4.2, -8))
    groans(t, 0.5, 0, -11, 0.3, metres=60)
    groans(t, 2.2, 3, -8, 0.1, metres=40)
    return t.done()


def grinds():
    """On her well deck: the blow, her side along the ice, and what it lets fall about them."""
    t = Track("grinds", 0.5)
    blow, ends = t.shot["shakes"][1]["at"], t.long
    seethes(t, (0, -11), (blow, -8), (ends, -10))
    t.bed(rumble(t.all), (0, -14), (blow - 0.05, -8), (blow + 0.1, -1), (ends, -4), (t.all, -8))
    drags = ((0, -50), (blow - 0.1, -24), (blow + 0.15, -3), (ends, -2), (t.all, -8))
    t.bed(scrapes(t.all), *drags)
    t.put(blow, wet(ours("ship/strike"), 3.0, -13, dark=1500, seed=2), -3)
    t.put(blow, take(430977, 0.0, 5.0, pitch=0.9, fall=2.0), -5)
    t.put(blow, thump(37, 1.8, 1.5), -6)
    for at, first, pitch, db, pan in ((blow + 0.02, 0.2, 0.5, -7, 0.2), (1.5, 0.5, 0.62, -9, 0.5)):
        chain = take(104003, first, 2.2, pitch=pitch, high=4500)
        t.put(at, wet(chain, 2.0, -10, seed=3), db, pan)
    # It is on her planks a moment after she touches, in lumps and in their crumbs.
    rng = np.random.default_rng(19)
    for n in range(26):
        at = blow + 0.12 + 1.9 * (n / 26) ** 0.9 + rng.uniform(-0.04, 0.04)
        heavy = rng.uniform() < 0.35
        lands = struck((349267, 349268)[n % 2], 0, 0.7, pitch=rng.uniform(0.55, 0.8), high=1800)
        breaks = struck(ICE[n % 4], 0, 0.6, pitch=rng.uniform(0.55, 0.95), low=250)
        chunk = layered(lands * (0.9 if heavy else 0.35), (0.004, breaks))
        db = (-5 if heavy else -12) - n * 0.12
        t.put(at, wet(chunk, 0.7, -14, seed=n), db, rng.uniform(-0.5, 0.9))
    # The great face of it goes by the lens, and the air with it.
    t.put(1.3, take(263925, 1.0, 3.0, pitch=0.7, low=120, rise=0.5, fall=1.2), -9, 0.55)
    # Two run for it: one comes at the lens and by it, breath and all.
    for begins, till, far, near, pan in ((0.30, 2.5, -19, -13, -0.25), (0.45, 1.95, -16, -7, -0.1)):
        at = begins
        while at < till:
            step = of_ours(f"steps/wood_{rng.integers(8)}", rng.uniform(0.9, 1.05))
            share = min(1.0, (at - begins) / 1.2)
            db = far + (near - far) * share + rng.uniform(-1.5, 0.5)
            t.put(at, wet(step, 0.5, -13, seed=int(at * 50)), db, pan - 0.6 * share**3)
            at += rng.uniform(0.25, 0.30)
    t.put(0.38, wet(cry(4, pitch=0.95), 1.0, -10, dark=4000, seed=5), -9, 0.1)
    t.put(1.42, wet(of_ours("body/in_1", 1.05), 0.3, -16, seed=6), -9, -0.35)
    return t.done()


def passes():
    """By the bridge: it goes by, dragging lower down along her now, and he lets go his breath."""
    t = Track("passes", 0.5)
    ends = t.long
    seethes(t, (0, -13), (1.6, -9), (ends, -11))
    t.bed(rumble(t.all), (0, -7), (1.6, -6), (ends, -13), (t.all, -20))
    t.bed(scrapes(t.all, 2), (0, -8), (1.5, -4), (2.4, -8), (ends, -13), (t.all, -24))
    turning = ours("ship/engine")[int(0.2 * RATE) :][: int(t.all * RATE)]
    shudder = 1 + 0.45 * np.sin(2 * np.pi * 5.2 * np.arange(len(turning)) / RATE)
    t.bed(turning * shudder, (0, -14), (ends, -19))
    t.put(0.5, take(263925, 1.0, 3.0, pitch=0.62, low=90, rise=1.0, fall=1.3), -9, 0.4)
    groans(t, 0.9, 0, -11, 0.2, pitch=0.7, metres=30)
    # Crumbs of it go down its face into the sea.
    rng = np.random.default_rng(23)
    for n in range(11):
        at = 0.5 + 2.2 * n / 11 + rng.uniform(-0.08, 0.08)
        falls = struck(ICE[n % 4], 0, 0.6, pitch=rng.uniform(0.7, 1.1), low=300, high=5000)
        t.put(at, wet(away(falls, 12), 0.9, -10, seed=n), -14, rng.uniform(0.1, 0.8))
    for n, at in enumerate((1.15, 1.85, 2.5)):
        splash = away(of_ours(f"brawl/splash_{n + 1}", 0.7), 25)
        t.put(at, wet(splash, 0.8, -10, seed=n), -13, 0.5)
    (first, _), (second, _) = t.shot["extras"][0]["blows"]
    t.put(first - 0.45, wet(of_ours("body/in_2", 0.95), 0.3, -18, seed=1), -13, -0.3)
    t.put(second, wet(of_ours("body/out_2", 0.88), 0.3, -18, seed=2), -11, -0.3)
    return t.done()


def tremor():
    """Below, a shudder in the glasses; then the quiet where her engines were."""
    t = Track("tremor", 0.25)
    comes = t.shot["shakes"][0]["at"]
    t.bed(hall(t.all), (0, -4), (comes + 0.1, -5), (comes + 0.9, -19), (2.5, -25))
    engine = ours("ship/engine")[: int(t.all * RATE)]
    t.bed(engine, (0, -22), (comes, -20), (1.6, -24), (2.4, -50))
    far_off = band_of(scrapes(t.all, 3), 420)
    shudders = ((0, -50), (comes - 0.03, -40), (comes + 0.12, -4), (1.3, -9), (2.5, -26))
    t.bed(mixed((0, rumble(t.all, 170)), (-3, far_off)), *shudders)
    t.put(comes, thump(43, 1.0, 1.3), -11)
    swings = take(84526, 0.0, 2.2, fall=1.0)
    t.put(comes + 0.08, wet(swings, 1.4, -10, seed=5), -13, 0.2)
    rng = np.random.default_rng(12)
    for n in range(18):
        at = comes + 0.03 + 1.5 * (n / 18) ** 1.4 + rng.uniform(0, 0.03)
        name, first = ((419471, 0.5), (419471, 2.72), (316643, 1.62), (316643, 5.12))[n % 4]
        ting = take(name, first, 0.5, pitch=rng.uniform(1.0, 1.35), low=900, fall=0.35)
        t.put(at, wet(ting, 1.0, -10, seed=n), -13 - 0.6 * n, rng.uniform(-0.6, 0.6))
    t.put(1.5, wet(of_ours("body/in_2", 1.12), 0.8, -14, seed=3), -20, -0.3)
    return t.done()


# ---- The water in her ----


def boilers():
    """A shovel by a fire, then the sea."""
    t = Track("boilers", 0.06)
    bursts, drowns = t.shot["torrents"][0]["from"], t.shot["looks"]["fires"][0][0]
    fire = ours("ship/furnace")[: int(t.all * RATE)]
    t.bed(fire, (0, -7), (bursts, -8), (drowns, -12), (drowns + 0.4, -40), (5, -60))
    # Its door stands open: the draught drawn in over the coals.
    draught = level(runs(407014, t.all, at=2, apart=5, pitch=0.55, low=60, high=1400))
    t.bed(draught, (0, -29), (bursts, -27), (drowns - 0.4, -30), (drowns, -50), (5, -70))
    t.bed(ours("ship/engine")[: int(t.all * RATE)], (0, -32), (bursts, -32), (bursts + 0.3, -32))
    t.put(bursts - 0.9, take(386145, 0.0, 0.78, pitch=0.85, fall=0.2), -14, -0.15)
    coals = struck(386374, 1, 0.4, pitch=0.7, low=150)
    t.put(bursts - 0.28, wet(coals, 1.4, -9, seed=1), -14, -0.1)
    # The seam goes.
    for x, db, pan in (
        (take(430977, 0.0, 4.0, pitch=1.15, fall=1.6), -5, 0.0),
        (take(366086, 0.0, 3.2, pitch=0.8, fall=1.6), -6, 0.1),
        (struck(340583, 0, 1.4, pitch=0.4, fall=0.6), -5, 0.25),
        (struck(104003, 0, 1.8, pitch=0.6), -6, -0.15),
        (take(398039, 0.0, 1.4, pitch=0.6, fall=0.6), -5, 0.2),
    ):
        t.put(bursts, wet(x, 1.6, -13, dark=2500, seed=2), db, pan)
    t.put(bursts, thump(41, 1.4, 1.7), -6)
    pours = ((0, -90), (bursts - 0.01, -90), (bursts + 0.05, -4), (bursts + 0.9, -7), (5, -2))
    t.bed(torrent(t.all, 2), *pours)
    t.bed(runs(395105, t.all, apart=8, low=1500), *[(at, db - 13) for at, db in pours])
    for at, name, db, pan in (
        (0.42, 398038, -6, 0.3),
        (0.85, 398039, -4, -0.2),
    ):
        t.put(bursts + at, take(name, 0.0, 1.2, pitch=0.5, fall=0.7), db, pan)
    t.put(bursts + 0.14, wet(cry(6), 1.7, -7, dark=3500, seed=5), -7, -0.05)
    t.put(bursts + 0.62, wet(cry(3, pitch=0.92), 1.7, -5, dark=3500, seed=6), -9, 0.2)
    t.put(drowns - 0.2, wet(ours("ship/quench_0"), 1.2, -14, seed=7), -7, -0.2)
    for n in range(4):
        ring = take(353233, 0.105, 0.44, pitch=1.6, low=400, fall=0.2)
        t.put(bursts + 0.5 + 0.44 * n, wet(ring, 1.2, -3, dark=3500, seed=n), -20, 0.6)
    groans(t, bursts + 0.6, 1, -14)
    return t.done()


def belts():
    """At the foot of her great stair: all who can go up it, and from under it one calls who cannot."""
    t = Track("belts", 0.2)
    ends, called = t.long, next(told["at"] for told in t.shot["says"] if told["how"] == "speech")
    aloft = muffled(runs(395105, t.all, apart=5, pitch=0.6), (0, 420), (ends, 520))
    t.bed(aloft, (0, -21), (ends, -20))
    people(t, 14, 31, (0, -15), (2.0, -17), (called, -21), (ends, -19), high=2200, cries=-22)
    # Eight pairs of feet on oak, the nearer the lower on it.
    rng = np.random.default_rng(15)
    climbs = (extra for extra in t.shot["extras"][2:] if extra.get("walks"))
    for who, extra in enumerate(climbs):
        walk = extra["walks"][0]
        pace, near = (0.30, 2.0) if walk["how"] == "Run" else (0.52, 0.0)
        at = walk["from"] + 0.4 + 0.13 * who
        while at < min(ends, walk["from"] + walk["seconds"]):
            foot = of_ours(f"steps/wood_{rng.integers(8)}", rng.uniform(0.76, 0.86), high=1900)
            pan = float(np.clip(0.35 * extra["at"][2], -0.6, 0.6))
            t.put(at, wet(foot, 1.1, -8, seed=who), near - 17 - 2.5 * at / ends, pan)
            at += pace * rng.uniform(0.94, 1.06)
    # Out of his lapel, and under the canvas over his heart.
    taken, tucked = 0.25, t.shot["extras"][0]["holds"][0]["during"][0]
    silk = take(396429, 0.3, 0.6, pitch=1.4, low=400, high=7000, rise=0.08, fall=0.25)
    t.put(taken, wet(silk, 0.4, -15, seed=1), -17, -0.05)
    canvas = layered(thud(1) * 0.2, (0.03, band(creak(1), 300) * 0.4))
    t.put(tucked, wet(canvas, 0.4, -14, seed=2), -15, 0.05)
    t.put(tucked + 0.35, wet(silk, 0.4, -15, seed=3), -19, 0.0)
    t.put(0.05, wet(of_ours("body/in_1", 1.2), 0.4, -15, seed=4), -17, -0.15)
    t.put(1.45, wet(of_ours("body/out_1", 0.95), 0.4, -15, seed=5), -17, 0.15)
    # A lamp dips and her frames take a weight.
    dip = dips("belts")[0][0]
    falters(t, "belts", -21)
    groans(t, dip - 0.25, 2, -17, 0.1, pitch=0.55, metres=50, rings=3.5, back=-4)
    # Fists on an iron gate two decks down: before the words, between them and after.
    blows = ((-0.62, -12), (-0.43, -10), (-0.24, -9), (0.92, -11), (1.10, -10), (1.86, -11))
    for i, (after, db) in enumerate((*blows, (2.02, -12))):
        iron = of_ours(f"brawl/land_metal_{i % 4}", 0.66 + 0.02 * (i % 3), 0.45)
        rattles = take(104003, 0.6 + 0.35 * i, 0.26, pitch=1.25, high=4000, rise=0.004, fall=0.2)
        fist = layered(iron, thud(i % 4) * 0.35, (0.015, rattles * 0.45))
        t.put(called + after, wet(away(fist, 95), 1.5, -4, dark=1300, seed=i), db, -0.12)
    t.put(called + 0.28, wet(of_ours("body/in_2", 1.15), 0.4, -15, seed=7), -14, -0.1)
    return t.done()


def corridor():
    """A bore comes down it after them, and over the lens: from then on it is heard from under it."""
    t = Track("corridor", 0.5)
    comes, strikes = t.shot["torrents"][0]["from"], t.shot["shakes"][1]["at"]
    under = strikes + 0.22
    nears = ((0, 420), (comes, 600), (2.2, 2200), (strikes, 12_000), (under, 900), (5, 600))
    grows = ((0, -18), (comes, -12), (2.2, -5), (strikes, 3), (under, 1), (4.4, 0))
    t.bed(muffled(torrent(t.all, 3), *nears), *grows)
    t.bed(rumble(t.all, 160), *[(at, db - 4) for at, db in grows])
    # In it to the waist: each stride is pushed through it.
    rng = np.random.default_rng(4)
    for who, (pace, pan) in enumerate(((0.44, -0.25), (0.47, 0.25), (0.36, 0.45), (0.5, -0.1))):
        at = 0.05 + 0.11 * who
        while at < 3.0 - 0.35 * who:
            wades = layered(
                of_ours(f"brawl/stroke_{rng.integers(5)}", rng.uniform(0.75, 0.95), 0.7),
                (0.05, of_ours(f"steps/wet_{rng.integers(5)}", rng.uniform(0.7, 0.85)) * 0.5),
            )
            db = -8 - 1.5 * who + rng.uniform(-2, 1)
            t.put(at, wet(wades, 0.5, -14, seed=who), db, pan)
            at += pace * rng.uniform(0.92, 1.08)
    splits = (
        (0.6, -18, 0.5),
        (1.15, -15, -0.6),
        (1.8, -13, 0.5),
        (2.4, -11, -0.5),
        (2.9, -9, 0.6),
    )
    for i, (at, db, pan) in enumerate(splits):
        t.put(at, wet(crack(i % 4), 0.7, -10, seed=i), db, pan)
    for i, (at, db, pan) in enumerate(((0.95, -17, 0.2), (1.6, -14, -0.3), (2.6, -11, 0.3))):
        t.put(at, wet(thud(i), 0.7, -10, seed=i), db, pan)
    for at, i, pitch, db, pan in (
        (comes + 0.05, 1, 1.05, -7, -0.25),
        (1.3, 7, 0.95, -9, 0.3),
        (2.05, 0, 1.12, -6, 0.1),
        (2.7, 6, 1.0, -8, -0.3),
    ):
        t.put(at, wet(cry(i, pitch=pitch), 0.8, -8, dark=5000, seed=i), db, pan)
    falters(t, "corridor", -15)
    # Each lamp that goes for good is nearer than the last.
    for i, at in enumerate(at for at, long in dips("corridor") if long is None):
        lamp = take(389793, (0.1, 0.72)[i % 2], 0.5, fall=0.2)
        t.put(at + 0.02, wet(lamp, 0.7, -10, seed=i), -13 + 3 * i, 0.05)
    # What it brings with it, on the walls.
    for i, (at, db, pan) in enumerate(((1.9, -14, 0.4), (2.4, -12, -0.4), (2.9, -9, 0.3))):
        wood = struck(340583, i % 2, 0.7, pitch=0.62 + 0.08 * i, low=90, fall=0.3)
        t.put(at, wet(wood, 0.8, -9, seed=i + 3), db, pan)
    t.put(strikes, take(398039, 0.0, 1.2, pitch=0.6, fall=0.3), -3)
    t.put(strikes + 0.06, take(398038, 0.0, 1.0, pitch=0.5, fall=0.3), -5)
    t.put(strikes, thump(38, 1.0, 1.4), -5)
    return t.done()


def staircase():
    """The sea round the lifts and on them both at the foot of the stairs, and she hauling him out of
    it; then the two of them clear of it, and only their breath near."""
    t = Track("staircase", 1.5, on=("climbs", "held"))
    cut = SHOTS["staircase"]["seconds"]
    rests = cut + SHOTS["climbs"]["seconds"]
    calm = rests + 0.12
    bursts, takes = t.shot["shakes"][0]["at"], cut + SHOTS["climbs"]["shakes"][0]["at"]
    feet = np.stack([take(361172, at, 5.0, low=60, rise=0.05, fall=0.6) for at in (9.0, 12.2)], 1)
    t.put(-0.1, wet(feet, 1.6, -12, seed=1), -6)
    people(t, 14, 7, (0, -9), (bursts, -5), (rests, -8), high=5000, cries=-8)
    for at, i, pitch, db, pan in (
        (0.15, 2, 1.0, -11, -0.4),
        (0.75, 5, 1.05, -12, 0.3),
        (1.45, 0, 1.0, -7, 0.55),
        (2.15, 4, 0.95, -9, -0.6),
    ):
        t.put(at, wet(cry(i, pitch=pitch), 1.8, -7, seed=i), db, pan)
    t.put(0.3, wet(take(84526, 0.0, 3.2, fall=1.2), 1.5, -12, seed=5), -13, 0.15)
    t.bed(runs(364701, t.all, at=0.2, apart=1.5, pitch=0.8), (0, -13), (bursts, -10))
    # Heard before it is seen, it comes round the lifts to starboard and is on the stairs; then to port.
    comes = away(torrent(bursts + 0.6, 9), 22.0)
    t.put(0, comes * np.linspace(0.05, 1.0, len(comes))[:, None] ** 2, -5, 0.45)
    for at, side, down in ((bursts, 1.0, 0), (bursts + 0.62, -1.0, -3)):
        for x, db, pan in (
            (struck(218821, 0, 1.6, pitch=0.6), -6, 0.55),
            (take(233607, 0.12, 0.85, low=300), -8, 0.5),
            (take(156578, 0.0, 1.5), -5, 0.6),
            (take(398039, 0.0, 1.4, pitch=0.6, fall=0.6), -4, 0.4),
        ):
            t.put(at, wet(x, 1.8, -12, seed=6), db + down, pan * side)
    t.put(bursts, wet(take(430977, 0.0, 4.0, pitch=1.1, fall=1.6), 1.8, -12, seed=6), -9, 0.1)
    t.put(bursts, thump(40, 1.4, 1.7), -7)
    pours = ((0, -90), (0.3, -30), (bursts, -7), (cut, -3), (takes, 0), (rests, 1))
    t.bed(torrent(t.all, 4), *pours)
    falters(t, "staircase", -15)
    falters(t, "climbs", -14, after=cut)
    groans(t, 2.4, 2, -9)
    # It is at their backs: a chair against the pier, and wave on wave up the steps.
    for x, db, pan in (
        (take(398039, 0.0, 1.3, pitch=0.5, fall=0.6), -3, 0.1),
        (struck(340583, 0, 1.2, pitch=0.5, fall=0.6), -10, -0.2),
        (wet(crack(1), 0.9, -9, seed=2), -7, -0.25),
        (wet(thud(2), 0.9, -9, seed=3), -5, -0.15),
    ):
        t.put(takes, x, db, pan)
    waves = ((cut - 0.05, 4.6, -5, 0.2), (takes + 0.1, 0.5, -3, -0.3), (4.85, 18.8, -2, 0.0))
    for at, first, db, pan in waves:
        t.put(at, take(376799, first, 2.0, pitch=0.75, rise=0.3, fall=0.8), db, pan)
    t.put(takes + 0.15, wet(cry(3, pitch=0.98), 1.0, -10, dark=5000, seed=8), -7, 0.2)
    # He is struck and goes under; then his arm is out of it, and his breath after.
    t.put(
        bursts + 0.28, wet(layered(thud(1), of_ours("brawl/splash_3")), 1.0, -11, seed=4), -4, 0.1
    )
    t.put(bursts + 0.36, wet(cry(3, pitch=1.24), 1.0, -10, dark=5000, seed=3), -11, 0.2)
    t.put(cut - 0.55, wet(of_ours("brawl/splash_4", 1.1), 0.8, -12, seed=5), -6, -0.1)
    t.put(
        cut - 0.34, wet(take(318078, 0.42, 0.52, pitch=0.8, high=7000), 0.6, -13, seed=6), -8, -0.1
    )
    # Pull by pull she has him up the steps: her breath, the sea let go of, his knees on the oak.
    pulls = [w["from"] for w in SHOTS["climbs"]["extras"][0]["walks"] if w["from"] > 1]
    for n, at in enumerate(pulls):
        slosh = of_ours(f"brawl/stroke_{(2 * n) % 5}", 0.85)
        t.put(cut + at, wet(slosh, 0.8, -12, seed=n), -5, -0.1)
        t.put(
            cut + at + 0.05, wet(of_ours(f"body/out_{n + 1}", 1.2), 0.6, -14, seed=4), -9 + n, 0.2
        )
        knee = layered(thud(n % 4) * 0.7, (0.03, of_ours(f"steps/wood_{2 * n + 1}", 0.7)))
        t.put(cut + at + 0.24, wet(knee, 0.8, -13, seed=n), -9, -0.05)
    t.put(cut + 0.30, wet(of_ours("body/in_1", 1.25), 0.6, -14, seed=3), -12, 0.2)
    chokes = take(344415, 0.12, 0.42, pitch=0.9, high=7000)
    t.put(cut + 1.52, wet(chokes, 0.6, -13, seed=5), -8, -0.15)
    t.put(cut + 2.05, wet(of_ours("body/in_2", 0.92), 0.6, -14, seed=6), -10, -0.15)
    # The sea and the crowd are below them now, and round a corner of the stairs.
    first = int(rests * RATE)
    late = np.arange(len(t.out) - first) / RATE
    t.out[first:] *= decibels(np.interp(late, (0, 0.06, 0.4), (0, -9, -26)))[:, None]
    below = ((0, -90), (rests - 0.01, -90), (calm, -15), (t.long, -18), (t.all, -50))
    t.bed(band_of(torrent(t.all, 4), 1300), *below)
    people(t, 14, 7, *((at, db - 9) for at, db in below), high=1800, cries=-8)
    # He coughs up the sea he has swallowed till she has his face up; then no more than their breath.
    for at, x, db, pan in (
        (-0.28, take(399624, 1.02, 0.80, pitch=0.93, low=110, high=7000, fall=0.15), -5, 0.12),
        (0.42, take(344415, 0.12, 0.42, pitch=0.86, high=7000), -9, 0.12),
        (0.80, sobs(6.6, 0.7), -15, -0.18),
        (1.50, of_ours("body/out_1", 1.12), -17, -0.05),
        (1.86, take(318078, 0.42, 0.52, high=7000, fall=0.12), -11, -0.15),
        (2.10, of_ours("body/in_2", 0.95), -13, 0.1),
        (2.62, of_ours("body/out_2", 0.95), -14, 0.1),
    ):
        t.put(rests + at, wet(x, 0.9, -12, seed=9), db, pan)
    for at, name, db, pan in (
        (0.35, 166317, -18, 0.3),
        (0.85, 166322, -20, -0.4),
        (1.5, 166317, -19, 0.1),
    ):
        t.put(rests + at, wet(take(name, 0.24, 0.3, pitch=0.9), 1.2, -8, seed=3), db, pan)
    # Her frames give over their heads, a rocket bursts, and they look up; then her lamps go out.
    groans(t, rests + 1.62, 2, -12, 0.15, pitch=0.8, back=-5)
    bursts_aloft(t, rests + 1.84, 0.64, -17, 0.1, 150)
    falters(t, "held", -15, after=rests)
    return t.done()


# ---- Her end ----


def bursts_aloft(track, at, pitch, db, pan, metres):
    """A distress rocket's report, and the sea's answer."""
    for name, long, turns, under in (
        (186949, 2.0, pitch, 0),
        (422079, 2.9, pitch, -2),
        (394174, 1.3, pitch * 0.8, -4),
    ):
        report = away(take(name, 0.0, long / turns, pitch=turns, fall=1.0), metres)
        track.put(at, wet(report, 4.5, -4, dark=1500, seed=2), db + under, pan)


def rocket():
    t = Track("rocket", 1.6)
    fired = t.shot["rockets"][0]["from"]
    night(t, (0, -14), (5.6, -12))
    t.bed(spread(398077, t.all, low=120, high=1300), (0, -24), (5.6, -24))
    people(t, 5, 11, (0, -24), (2.8, -22), (5.6, -17), high=1100, cries=-10)
    # Heard a while after it is seen: she lies far off.
    up = layered(
        take(186956, 0.05, 1.3, pitch=0.62, high=5200, rise=0.02, fall=0.5),
        (0.0, take(404434, 6.02, 0.5, pitch=0.7, low=200, high=5000, fall=0.3) * 0.6),
    )
    t.put(fired + 0.32, wet(up, 3.0, -7, dark=2600, seed=1), -11, 0.1)
    bursts = fired + CLIMBS + 0.38
    bursts_aloft(t, bursts, 0.62, -5, 0.15, 150)
    sparks = take(404436, 8.86, 1.8, low=900, high=6000, rise=0.1, fall=1.0)
    t.put(bursts + 0.25, wet(sparks, 3.0, -4, seed=3), -24, 0.2)
    return t.done()


def band_plays():
    t = Track("band", 0.6)
    night(t, (0, -14), (5.6, -12))
    people(t, 9, 12, (0, -17), (5.6, -14), high=2500, cries=-20)
    rng = np.random.default_rng(6)
    for who in range(3):
        at, i = 0.5 + 0.55 * who, 0
        while at < 5.6:
            db = np.interp(at, (0.5, 2.8 + 0.5 * who, 5.6), (-30, -19, -25)) + rng.uniform(-2, 1)
            step = of_ours(f"steps/wood_{rng.integers(8)}")
            pan = np.interp(at, (0.5, 5.6), (0.8, -0.5))
            t.put(at, wet(step, 0.8, -10, seed=i), db, pan)
            at, i = at + rng.uniform(0.27, 0.33), i + 1
    groans(t, 3.2, 4, -27, -0.2, metres=120)
    t.put(1.4, wet(away(cry(9, pitch=0.9), 90), 2.5, -3, dark=1800, seed=5), -25, 0.6)
    return t.done()


def rail():
    t = Track("rail", 2.4)
    bursts = t.shot["rockets"][0]["from"] + CLIMBS + 0.12
    bursts_aloft(t, bursts, 0.78, -6, -0.2, 70)
    sparks = take(404434, 8.3, 2.0, low=900, high=7000, rise=0.1, fall=1.2)
    t.put(bursts + 0.2, wet(sparks, 2.5, -6, seed=3), -20, -0.2)
    people(t, 14, 13, (0, -15), (4.6, -11), (5.5, -26), high=2800, cries=-10)
    night(t, (0, -15), (4.6, -14))
    t.put(bursts + 0.16, of_ours("body/in_2", 1.12), -19, -0.25)
    for at, first, long, db, pan in ((1.75, 3.1, 1.6, -17, -0.35), (3.5, 6.6, 1.3, -19, 0.4)):
        t.put(at, sobs(first, long), db, pan)
    groans(t, 2.5, 2, -19, 0.1)
    groans(t, 3.7, 5, -15, -0.1)
    return t.done()


def sobs(first, long):
    x = take(368388, first, long, low=250, high=6000, rise=0.03, fall=0.4)
    return wet(x, 0.8, -14, seed=4)


def pays_out(track, *when):
    """The falls let go through their blocks, a little at a time."""
    for n, (at, db, pan) in enumerate(when):
        squeals = take(386172, 0.05, 0.9, pitch=0.46 + 0.05 * (n % 3), high=3600, fall=0.3)
        track.put(at, wet(squeals, 0.8, -12, seed=n), db, pan)
        track.put(at + 0.12, wet(band(creak(n), 150), 0.7, -12, seed=n), db + 1, -pan)


def barred():
    """An officer's arm across him: her hand is drawn out of his, and she is over the side."""
    t = Track("barred", 0.5)
    people(t, 14, 24, (0, -11), (t.long, -9), high=3200, cries=-11)
    night(t, (0, -22), (3.4, -19), at=5)
    # Caught against that arm; then their sleeves, as they are drawn apart.
    cloth = take(396429, 0.05, 1.1, pitch=0.8, low=140, rise=0.02, fall=0.4)
    t.put(0.0, wet(layered(thud(2) * 0.5, cloth), 0.6, -14, seed=1), -12, 0.15)
    drawn = take(396429, 0.3, 1.6, pitch=1.1, low=300, high=6000, rise=0.5, fall=0.5)
    t.put(1.0, wet(drawn, 0.6, -14, seed=2), -17, -0.1)
    for i, (at, db, pan) in enumerate(((0.3, -19, -0.2), (0.85, -18, -0.3), (1.6, -20, -0.45))):
        foot = of_ours(f"steps/wood_{(3 * i) % 8}", 0.9)
        t.put(at, wet(foot, 0.7, -12, seed=i), db, pan)
    t.put(0.15, wet(of_ours("body/out_2", 0.92), 0.5, -14, seed=4), -15, 0.2)
    t.put(1.55, sobs(3.1, 1.6), -14, -0.35)
    t.put(2.45, wet(of_ours("body/in_2", 0.95), 0.5, -14, seed=5), -16, 0.2)
    pays_out(t, (0.5, -21, -0.6), (2.7, -17, -0.55))
    t.put(1.2, wet(away(cry(5, pitch=0.95), 40), 1.8, -6, dark=2800, seed=6), -17, 0.6)
    groans(t, 2.0, 3, -19, 0.1, pitch=0.8)
    return t.done()


def parting():
    """From over the rail: the boat going down, and them behind."""
    t = Track("parting", 0.4)
    people(t, 12, 21, (0, -13), (4.6, -11), high=3000, cries=-12)
    night(t, (0, -18), (4.6, -14), at=3)
    down = ((0.15, -15, 0.4), (1.35, -14, 0.3), (2.5, -14, 0.45), (3.6, -13, 0.35))
    pays_out(t, *down, (4.7, -14, 0.4))
    t.put(0.9, sobs(3.1, 1.6), -16, 0.2)
    t.put(3.0, sobs(6.6, 1.3), -17, 0.25)
    knocks = struck(100400, 0, 0.8, pitch=0.7)
    t.put(2.2, wet(knocks, 1.0, -9, dark=2500, seed=5), -14, 0.4)
    t.put(1.9, wet(away(cry(5, pitch=0.95), 60), 1.8, -6, dark=2500, seed=6), -19, -0.6)
    groans(t, 2.9, 3, -19, -0.2, pitch=0.8)
    return t.done()


def left():
    """From the boat: them over her, and the water under."""
    t = Track("left", 0.6)
    night(t, (0, -10), (3.2, -8), at=9)
    t.bed(runs(364701, t.all, at=0.4, apart=1.5, pitch=0.7, high=2600), (0, -21), (3.2, -19))
    people(t, 9, 22, (0, -17), (3.2, -20), high=1800, cries=-13)
    pays_out(t, (0.3, -15, -0.3), (1.9, -16, -0.35), (3.3, -17, -0.3))
    t.put(1.1, wet(of_ours("body/in_1", 1.2), 0.4, -16, seed=1), -17, 0.1)
    t.put(1.9, wet(of_ours("body/out_1", 1.2), 0.4, -16, seed=2), -16, 0.1)
    t.put(3.0, sobs(6.6, 1.3), -18, 0.1)
    groans(t, 1.3, 2, -21, 0.2, pitch=0.8, metres=40)
    groans(t, 3.6, 4, -21, 0.2, pitch=0.7, metres=40)
    return t.done()


def her():
    """In the boat nobody speaks."""
    t = Track("her", 0.4)
    night(t, (0, -11), (3.6, -11), at=4)
    t.bed(crowd(t.all, 30, 23, dark=1200), (0, -12), (3.6, -15))
    t.bed(away(torrent(t.all, 9), 220), (0, -19), (3.6, -17))
    groans(t, 0.2, 4, -16, -0.2, pitch=0.55, metres=200, rings=5.0, back=-2)
    clara = next(e for e in t.shot["extras"] if e["who"].startswith("clara"))
    for i, (first, _) in enumerate(clara["blows"]):
        t.put(first - 0.55, wet(of_ours("body/in_1", 1.2), 0.3, -18, seed=1), -18, 0.05)
        t.put(first, wet(of_ours(f"body/out_{i}", 1.2), 0.3, -18, seed=2), -15, 0.05)
    t.put(2.1, wet(band(creak(2), 180), 0.4, -14, seed=3), -22, 0.4)
    return t.done()


def rends(seconds, seed=1):
    """Her plates tearing across: steel dragged over steel, and its rivets going by the hundred."""
    drags = mixed(
        (0, runs(10360, seconds, at=0.4 * seed, apart=6, pitch=0.6, low=60, high=7000)),
        (-1, runs(10347, seconds, at=0.3, apart=3, pitch=0.5, low=60, high=7000)),
        (-3, runs(10362, seconds, at=0.6 * seed, apart=5, pitch=0.5, low=60, high=6000)),
        (-8, runs(375551, seconds, at=0.5, apart=2, pitch=0.45, low=40, high=4000)),
    )
    rng = np.random.default_rng(seed)
    out, at = np.zeros_like(drags), 0.0
    while at < seconds - 0.2:
        rivet = struck(386374, int(rng.integers(6)), 0.22, pitch=rng.uniform(0.9, 1.7), low=220)
        buckles = take((398988, 398982, 398981)[rng.integers(3)], 0, None, pitch=0.3, low=50)
        for x, db, every in ((rivet, rng.uniform(-14, 0), 1.0), (buckles, -4, 0.22)):
            if rng.uniform() < every:
                first = int(at * RATE)
                x = sided(x, rng.uniform(-0.8, 0.8))[: len(out) - first] * decibels(db)
                out[first : first + len(x)] += x
        at += rng.exponential(0.14)
    return level(mixed((0, level(drags)), (-6, level(out))))


def falls():
    """Her foremost funnel: its stays part, it leans, and comes down whole into the sea."""
    t = Track("falls", 0.9)
    strikes = t.shot["shakes"][0]["at"]
    night(t, (0, -19), (5.4, -17))
    t.bed(rumble(t.all), (0, -15), (strikes - 0.1, -9), (strikes + 0.1, -2), (5.4, -9))
    leans = ((0, -15), (1.2, -9), (strikes, -5), (strikes + 0.25, -20), (5.4, -30))
    t.bed(away(rends(t.all, 9), 60), *leans)
    for at, first, db, pan in (
        (0.15, 0.2, -9, -0.35),
        (0.52, 4.6, -11, -0.1),
        (0.80, 0.2, -8, -0.4),
        (1.38, 4.6, -9, -0.2),
        (1.95, 0.2, -10, -0.3),
    ):
        stay = take(328760, first, 0.7, pitch=0.42, low=90, high=3800, fall=0.4)
        snaps = struck(386374, 2, 0.3, pitch=0.8, low=150, high=4500)
        t.put(at, wet(layered(snaps, stay * 0.6), 3.0, -4, dark=2000, seed=3), db, pan)
    groans(t, 0.0, 1, -8, -0.25, pitch=0.62, metres=40, rings=3.0, back=-5)
    groans(t, 1.25, 4, -5, -0.3, pitch=0.5, metres=40, rings=3.0, back=-5)
    # Sixty tons of plate through the air, and the water flung up where they land.
    comes = take(376799, 0.2, 1.1, pitch=0.42, low=50, high=700, rise=0.95, fall=0.12)
    t.put(strikes - 1.0, comes, -11, -0.25)
    for after, name, first, long, pitch, db, pan in (
        (0.0, 430977, 0.0, 3.6, 0.72, -2, -0.2),
        (0.0, 398039, 0.0, 1.3, 0.32, -4, -0.25),
        (0.10, 398038, 0.0, 1.3, 0.30, -4, -0.35),
        (0.06, 132929, 0.0, 3.4, 0.62, -7, -0.2),
        (0.02, 406197, 0.0, 1.8, 0.50, -7, -0.25),
        (0.45, 376799, 18.8, 2.6, 0.62, -5, -0.3),
        (1.0, 376799, 4.6, 2.6, 0.55, -8, -0.15),
    ):
        x = take(name, first, long, pitch=pitch, low=32, high=4200, rise=0.004, fall=1.4)
        t.put(strikes + after, wet(x, 3.2, -7, dark=1500, seed=int(after * 100)), db, pan)
    t.put(strikes, thump(31, 2.4, 1.5), -4)
    people(t, 26, 18, (0, -20), (1.2, -16), (strikes, -10), (5.4, -10), high=2400, cries=-3)
    falters(t, "falls", -20, high=2200, pan=0.1)
    arcs_heard(t, "falls", -13, high=4200, pan=-0.2, rings=1.8)
    # In the boat beside the eye they start, and it lifts as the wave comes under it.
    for after, i, pitch, db, pan in ((0.12, 7, 1.06, -13, 0.05), (0.45, 1, 1.0, -15, 0.25)):
        t.put(strikes + after, wet(away(cry(i, pitch=pitch), 25), 0.8, -9, seed=i), db, pan)
    for n, (at, db) in enumerate(((strikes + 1.35, -14), (strikes + 1.8, -16))):
        t.put(at, wet(band(creak(n + 2), 170), 0.5, -12, seed=n), db, 0.1)
    return t.done()


def cracks():
    """From the sea by her side: she groans, and one crack runs from her promenade to the water."""
    t = Track("cracks", 0.9)
    goes, ends = t.shot["shakes"][0]["at"], t.long
    night(t, (0, -20), (ends, -18))
    people(t, 22, 31, (0, -17), (goes, -14), (ends, -11), high=2600, cries=-4)
    t.bed(rumble(t.all, 220), (0, -11), (goes - 0.06, -8), (goes + 0.03, 3), (ends, -2))
    tearing = ((0, -22), (goes - 0.05, -14), (goes + 0.02, 0), (ends, -4))
    t.bed(away(rends(t.all, 8), 30), *tearing)
    groans(t, -0.35, 3, -5, 0.0, pitch=0.6, metres=25, rings=3.0, back=-6)
    for after, name, first, long, pitch, db, pan in (
        (0.0, 366086, 0.0, 2.4, 0.5, -3, 0.0),
        (0.0, 353928, 0.33, 2.8, 0.66, -1, 0.05),
        (0.03, 218821, 0.1, 1.8, 0.4, -6, -0.1),
        (0.12, 386215, 0.0, 1.4, 0.4, -6, 0.1),
        (0.42, 104003, 0.0, 1.6, 0.5, -8, 0.0),
    ):
        x = take(name, first, long, pitch=pitch, low=32, high=7000, rise=0.002, fall=0.9)
        t.put(goes + after, wet(x, 2.8, -7, dark=2000, seed=int(after * 100) + 3), db, pan)
    t.put(goes, thump(33, 1.8, 1.5), -3)
    # Down her side, a strake of plates after another.
    for i in range(6):
        gives = struck(386374, i, 0.25, pitch=1.2 - 0.1 * i, low=150, high=6000)
        t.put(goes + 0.05 + 0.07 * i, wet(gives, 1.4, -8, seed=i), -9 - i, 0.02 * i)
    arcs_heard(t, "cracks", -9, high=7000, rings=1.2)
    falters(t, "cracks", -18, high=4000, pan=0.1)
    return t.done()


def tears():
    """From there again: her halves draw apart, what she held falls out, and the sea falls in."""
    t = Track("tears", 0.8)
    ends = t.long
    t.bed(away(rends(t.all, 6), 25), (0, 0), (1.0, 2), (ends, -1))
    t.bed(rumble(t.all, 230), (0, 1), (1.2, 3), (ends, 2))
    t.bed(away(torrent(t.all, 13), 20), (0, -16), (0.6, -6), (1.4, 1), (ends, 3))
    people(t, 24, 32, (0, -11), (ends, -9), high=2600, cries=-3)
    groans(t, -0.2, 5, -4, -0.1, pitch=0.5, metres=20, rings=3.5, back=-5)
    groans(t, 1.0, 2, -5, 0.15, pitch=0.42, metres=20, rings=3.5, back=-5)
    # A deck after another lets go of the next.
    for at, name, first, long, pitch, db, pan in (
        (-0.1, 353928, 0.33, 2.6, 0.55, -4, 0.0),
        (0.35, 386215, 0.0, 1.4, 0.38, -7, -0.2),
        (0.8, 366086, 0.0, 2.2, 0.45, -4, 0.1),
        (1.25, 104003, 0.0, 1.8, 0.48, -7, -0.3),
        (1.7, 353928, 0.33, 2.4, 0.46, -5, 0.2),
        (2.1, 340583, 0.0, 1.5, 0.38, -8, 0.0),
    ):
        x = take(name, first, long, pitch=pitch, low=32, high=6000, rise=0.003, fall=0.8)
        t.put(at, wet(x, 2.8, -7, dark=1900, seed=int(at * 100) + 20), db, pan)
    t.put(0.8, thump(35, 1.8, 1.4), -6)
    # The sea bursts up at the foot of it, and her plates come down in that.
    for at, name, first, long, pitch, db, pan in (
        (0.25, 376799, 18.8, 2.2, 0.72, -9, 0.0),
        (0.95, 430977, 0.0, 2.6, 0.80, -6, -0.1),
        (1.55, 376799, 4.6, 2.2, 0.66, -8, 0.3),
        (1.9, 398039, 0.0, 1.3, 0.42, -9, -0.35),
    ):
        x = take(name, first, long, pitch=pitch, low=40, high=6000, rise=0.004, fall=0.9)
        t.put(at, wet(x, 2.0, -9, dark=2200, seed=int(at * 100)), db, pan)
    lets_go = next(
        play for one in t.shot["extras"] for play in one["plays"] if play["clip"] == "Fall"
    )
    t.put(lets_go["from"], wet(away(cry(3, pitch=0.9), 25), 1.8, -8, dark=2600, seed=3), -11, 0.0)
    arcs_heard(t, "tears", -9, high=7000, rings=1.2)
    falters(t, "tears", -18, high=4000, pan=0.1)
    return t.done()


def splits():
    """Her deck opens under those on it: planks, plates and arcs, and her lounge going down the gap."""
    t = Track("splits", 0.3)
    warns, goes, ends = t.shot["shakes"][0]["at"], parts("splits"), t.long
    crying = ((0, -10), (warns + 0.1, -9), (goes, -7), (ends, -6))
    people(t, 18, 23, *crying, high=5000, cries=-6)
    tearing = ((0, -8), (goes - 0.05, -9), (goes, 1), (goes + 1.0, -1), (ends, -3))
    t.bed(rends(t.all, 5), *tearing)
    weight = ((0, -6), (goes - 0.05, -7), (goes + 0.05, 3), (ends, -1))
    t.bed(rumble(t.all, 240), *weight)
    rng = np.random.default_rng(35)
    # Feet on the planks, till there are none under them.
    for who, (pace, pan) in enumerate(((0.26, -0.3), (0.29, 0.35), (0.31, 0.1))):
        at = 0.04 + 0.09 * who
        while at < goes + 0.15 * who:
            foot = of_ours(f"steps/wood_{rng.integers(8)}", rng.uniform(0.8, 0.95))
            t.put(at, wet(foot, 0.4, -16, seed=who), rng.uniform(-13, -9), pan)
            at += pace * rng.uniform(0.92, 1.08)
    t.put(warns, wet(crack(2), 1.6, -8, seed=2), -7, -0.1)
    groans(t, warns, 3, -9, 0.1, pitch=0.9, back=-8)
    for after, name, first, long, pitch, db, pan in (
        (0.0, 366086, 0.0, 2.4, 0.62, -4, 0.0),
        (0.0, 353928, 0.33, 2.6, 0.75, -2, 0.1),
        (0.04, 386215, 0.0, 1.4, 0.45, -5, -0.3),
        (0.5, 104003, 0.0, 1.8, 0.55, -7, -0.4),
        (0.95, 340583, 0.0, 1.5, 0.42, -7, 0.35),
        (1.6, 406197, 0.0, 1.5, 0.6, -8, 0.3),
        (2.05, 218821, 0.1, 1.2, 0.5, -7, -0.2),
    ):
        x = take(name, first, long, pitch=pitch, low=32, high=9000, rise=0.002, fall=0.7)
        t.put(goes + after, wet(x, 2.4, -7, dark=2400, seed=int(after * 100)), db, pan)
    t.put(goes, thump(36, 1.6, 1.5), -3)
    # The planking goes across her from one side to the other, then what was flung comes down.
    for i, (after, db) in enumerate(((0.0, -4), (0.07, -6), (0.15, -5), (0.26, -7), (0.42, -9))):
        t.put(goes + after, wet(crack(i % 4), 1.2, -9, seed=i), db, -0.7 + 0.35 * i)
    for i in range(9):
        board = of_ours(f"steps/wood_{i % 8}", rng.uniform(0.5, 0.8), high=5000)
        at, db = goes + rng.uniform(0.9, 2.3), rng.uniform(-14, -8)
        t.put(at, wet(board, 0.7, -12, seed=i), db, rng.uniform(-0.8, 0.8))
    # Out of the lounge: armchair, table, settee, and what stood on them.
    china = ((421154, 2.0, 1.2), (156578, 0.0, 1.2), (233607, 0.12, 0.8), (389793, 0.1, 0.7))
    for n in range(11):
        name, first, long = (*china, (316643, 9.9, 1.0))[n % 5]
        x = take(name, first, long, pitch=rng.uniform(0.75, 1.15), low=250, fall=0.3)
        at, db = goes + 0.25 + 2.1 * rng.uniform(), rng.uniform(-23, -14)
        t.put(at, wet(x, 1.6, -7, dark=3500, seed=n), db, rng.uniform(-0.6, 0.6))
    for i, prop in enumerate(prop for prop in t.shot["props"] if "lies" in prop):
        lands = away(thud(i), 25)
        falls_at = prop["from"] + prop["lies"] + 0.85
        t.put(falls_at, wet(lands, 1.8, -4, dark=1800, seed=i), -9, 0.2 * i - 0.2)
    arcs_heard(t, "splits", -8, pan=0.05)
    falters(t, "splits", -16, pan=0.1)
    for at, i, pitch, db, pan in ((goes + 0.12, 1, 1.0, -8, -0.4), (goes + 1.2, 0, 1.06, -8, 0.4)):
        t.put(at, wet(cry(i, pitch=pitch), 1.4, -8, dark=4000, seed=i), db, pan)
    return t.done()


def hinges():
    """Two hundred metres off, from her boat: her back is broken, and her stern on its way down."""
    t = Track("hinges", 0.5)
    ends = t.long
    breaks = [sparks["from"] for sparks in t.shot["sparks"]]
    first = breaks[0]
    night(t, (0, -14), (ends, -17), at=7)
    t.bed(away(rends(t.all, 2), 110), (0, -2), (1.2, -6), (ends, -5))
    t.bed(rumble(t.all), (0, -2), (1.6, -6), (ends, 0))
    # It gives, and gives again as she goes: each time what is left of her is less.
    for n, at in enumerate(breaks):
        for later, name, begins, long, pitch, high, db, pan in (
            (0.0, 353928, 0.33, 4.0, 0.62, 3600, -2, -0.2),
            (0.02, 198496, 5.95, 4.0, 0.8, 2400, -6, -0.1),
            (0.05, 218821, 0.1, 2.4, 0.33, 2400, -4, -0.2),
            (0.75, 402465, 0.4, 3.0, 0.4, 3000, -8, 0.1),
        ):
            lower, less = pitch * 0.86**n, (0, 4, 2.5)[n]
            x = take(name, begins, long, pitch=lower, low=30, high=high, rise=0.004, fall=1.4)
            told = wet(x, 3.5, -8, dark=1300, seed=int((at + later) * 100))
            t.put(at + later, told, db - less, pan + 0.12 * n)
        t.put(at, thump(33 + 3 * n, 2.4, 1.4), -5 - 2 * n)
    # Her frames all the way down: lower as she falls faster.
    for at, i, db, pitch in (
        (-0.4, 2, -11, 0.7),
        (0.9, 5, -8, 0.6),
        (2.2, 0, -7, 0.5),
        (3.3, 5, -6, 0.42),
    ):
        groans(t, at, i, db, 0.1, pitch=pitch, metres=65, rings=4.0, back=-4)
    # A block of her lamps after another goes, and what was behind them with it.
    for i, at in enumerate(sorted({at for at, long in dips("hinges") if long is None})):
        within = wet(away(thud(i % 4), 140), 2.6, -5, dark=900, seed=i)
        t.put(at + 0.05, within, -9, 0.1 + 0.08 * i)
    # The sea drawn from under her, and wind as she comes.
    t.bed(away(torrent(t.all, 8), 90), (0, -34), (1.2, -26), (2.8, -17), (ends, -9))
    people(t, 26, 14, (0, -12), (first + 0.4, -10), (ends, -7), high=2200, cries=-3)
    arcs_heard(t, "hinges", -13, high=3600, pan=-0.2, rings=2.5)
    falters(t, "hinges", -24, high=2200, pan=0.1)
    # In the boat a breath is drawn, and one of them is on her feet.
    t.put(first + 0.45, wet(of_ours("body/in_2", 1.15), 0.3, -18, seed=1), -16, 0.1)
    t.put(first + 0.8, wet(band(creak(2), 170), 0.5, -12, seed=2), -14, 0.15)
    return t.done()


def crashes():
    """Her stern comes down into the sea: its weight, the water it throws, and then the dark."""
    t = Track("crashes", 0.8)
    strikes, dies = t.shot["shakes"][0]["at"], dips("crashes")[-1][0]
    ends = t.long
    falling = ((0, -7), (strikes - 1.4, -5), (strikes, -7), (strikes + 0.6, -14), (dies, -24))
    falling += ((ends, -32),)
    t.bed(away(rends(t.all, 7), 45), *falling)
    weight = ((0, -13), (strikes - 1.2, -8), (strikes - 0.15, -4), (strikes + 0.05, 4), (dies, 0))
    weight += ((ends - 0.8, 1), (ends, 3))
    t.bed(rumble(t.all), *weight)
    # The surge comes on till it has the lens.
    sea = ((0, -16), (strikes - 1.0, -11), (strikes, 0), (strikes + 0.6, 4), (dies, 2))
    sea += ((ends - 0.8, 3), (ends, 7), (ends + 0.35, -6), (ends + 0.8, -30))
    t.bed(torrent(t.all, 11), *sea)
    groans(t, -0.5, 5, -6, 0.0, pitch=0.5, metres=20, rings=3.5, back=-6)
    # She is heard to take her own weight.
    groans(t, dies + 0.2, 3, -9, 0.1, pitch=0.5, metres=20, rings=3.5, back=-6)
    for at, name, first, long, pitch, db, pan in (
        (0.30, 353928, 0.33, 3.0, 0.50, -8, 0.2),
        (strikes - 1.9, 376799, 0.2, 2.4, 0.55, -6, -0.4),
        (strikes - 0.35, 398038, 0.0, 1.3, 0.34, -6, -0.3),
        (strikes, 430977, 0.0, 3.6, 0.60, -1, 0.0),
        (strikes, 398039, 0.0, 1.4, 0.28, -2, -0.15),
        (strikes + 0.04, 353928, 0.33, 3.0, 0.45, -5, 0.1),
        (strikes + 0.12, 132929, 0.0, 3.4, 0.50, -5, 0.2),
        (strikes + 0.30, 376799, 18.8, 2.8, 0.50, -3, -0.5),
        (strikes + 0.42, 376799, 4.6, 2.8, 0.52, -4, 0.5),
        (strikes + 0.62, 398038, 0.0, 1.4, 0.25, -5, 0.0),
    ):
        x = take(name, first, long, pitch=pitch, low=30, high=5200, rise=0.004, fall=1.4)
        t.put(at, wet(x, 3.4, -7, dark=1700, seed=int(abs(at) * 100)), db, pan)
    t.put(strikes, thump(28, 2.8, 1.6), -2)
    t.put(strikes + 0.55, thump(33, 1.8, 1.3), -7)
    # What went up comes down again, all about the lens.
    rain = ((0, -80), (strikes + 0.5, -40), (dies, -12), (ends, -6), (ends + 0.8, -24))
    t.bed(spread(398077, t.all, low=250, high=6500), *rain)
    falters(t, "crashes", -17, high=3000, pan=0.0)
    fails = of_ours("ship/power_down", 0.62, high=2600)
    t.put(dies - 0.3, wet(fails, 4.0, -3, dark=1200, seed=8), -4, 0.0)
    crying = ((0, -10), (strikes - 0.4, -7), (strikes + 0.4, -14), (dies, -14), (ends, -12))
    people(t, 34, 19, *crying, high=2600, cries=-2)
    return t.done()


def slid(prop, long=1.6):
    """Something loose going down her deck: a scrape that quickens."""
    i = {"luggage": 0, "steamer_chair": 1, "deck_bench": 2, "suitcase": 4}[prop["part"]]
    x = layered(scrape(i), (0.5, scrape((i + 1) % 5)), (0.95, scrape((i + 2) % 5)))
    grows = np.interp(np.arange(len(x)) / RATE, (0, 1.0, long), (0.25, 0.8, 1.0))
    return shaped((x * grows)[: int(long * RATE)], 0.02, 0.25)


def stern():
    t = Track("stern", 0.3)
    t.bed(torrent(t.all, 5), (0, -17), (5, -13))
    t.bed(rumble(t.all, 180), (0, -14), (5, -10))
    t.bed(runs(407014, t.all, at=1, apart=4), (0, -16), (5, -14))
    people(t, 24, 15, (0, -7), (5, -4), high=4200, cries=-3)
    groans(t, -0.4, 0, -9, 0.2, back=-8)
    groans(t, 1.7, 5, -9, -0.2, back=-8)
    groans(t, 3.3, 3, -8, 0.1, back=-8)
    # Each thing as it goes; it is by the lens a second and a half after.
    pans = (-0.1, -0.5, 0.6, 0.25)
    loose = [prop for prop in t.shot["props"] if "lies" in prop]
    for i, (prop, pan) in enumerate(zip(loose, pans, strict=True)):
        t.put(prop["lies"] + 0.1, wet(slid(prop), 0.9, -11, seed=i), -9, pan)
        t.put(prop["lies"] + 2.3, wet(thud(i % 4), 1.4, -7, dark=2500, seed=i), -13, pan)
    lets = [p["from"] for e in t.shot["extras"] for p in e["plays"] if p["clip"] == "Slips"]
    goes = next(at for at in lets if at > 0)
    t.put(goes - 0.15, wet(cry(5, pitch=0.96), 1.2, -10, dark=4500, seed=5), -3, 0.0)
    cloth = take(396429, 0.05, 1.1, pitch=0.7, low=120, rise=0.2, fall=0.4)
    t.put(goes + 0.2, layered(cloth, scrape(1) * 0.7), -9, -0.05)
    # He swings round on one arm to look for the boat, and has hold again.
    swings = t.shot["extras"][0]["walks"][0]["from"]
    t.put(swings, wet(band(creak(1), 160), 0.6, -12, seed=1), -11, -0.05)
    t.put(swings + 0.05, wet(of_ours("body/out_3", 0.92), 0.5, -14, seed=2), -10, -0.05)
    t.put(swings + 0.75, wet(layered(thud(1) * 0.6, (0.05, cloth * 0.4)), 0.6, -13, seed=3), -9)
    t.put(swings + 1.1, wet(of_ours("body/in_2", 0.95), 0.5, -14, seed=4), -10, -0.05)
    for at, i, pitch, db, pan in (
        (0.35, 1, 1.05, -9, -0.4),
        (2.5, 0, 1.0, -8, 0.35),
        (3.7, 9, 1.0, -8, -0.3),
    ):
        t.put(at, wet(cry(i, pitch=pitch), 1.6, -8, dark=3500, seed=i), db, pan)
    t.put(3.1, wet(take(421154, 2.0, 1.5, fall=0.6), 1.4, -8, seed=2), -14, 0.4)
    return t.done()


def rears():
    t = Track("rears", 0.4)
    ends = t.long
    t.bed(torrent(t.all, 6), (0, -11), (ends, -4))
    t.bed(rumble(t.all), (0, -11), (ends, -4))
    t.bed(spread(398077, t.all, low=200, high=3200), (0, -20), (ends, -16))
    people(t, 30, 16, (0, -12), (ends, -11), high=2600, cries=-2)
    told = ((-0.6, 1, 0.7, -0.2), (1.1, 3, 0.6, 0.2), (2.4, 5, 0.65, 0.0), (3.6, 1, 0.5, 0.1))
    for at, i, pitch, pan in told:
        groans(t, at, i, -9, pan, pitch=pitch, rings=4.0, back=-5)
    # Those who fall from her, a moment after each is seen to strike: they are 80 m off.
    for i, at in enumerate(plunge["from"] for plunge in t.shot["plunges"]):
        falls = away(struck(401041, i % 2, 1.4, pitch=0.5), 60)
        t.put(at + 0.12, wet(falls, 3.0, -4, dark=1200, seed=i), -8, 0.25)
    return t.done()


def gone():
    """She hangs, gathers way and slides under; the sea SHUTS on her with hardly a sound."""
    t = Track("gone", 2.2)
    hangs, runs_on = t.shot["pace"][1][0], next(at for at, pace in t.shot["pace"] if pace > 15)
    night(t, (0, -17), (runs_on, -16), (t.long, -12))
    roars = [(0, -24), (hangs, -20), (runs_on, -9), (SHUTS - 2.0, -7), (SHUTS - 0.6, -9)]
    after = [(SHUTS, -9), (SHUTS + 0.7, -13), (SHUTS + 1.6, -18), (t.long, -26)]
    t.bed(muffled(torrent(t.all, 7), (0, 3200), (14, 1800)), *roars, *after, (t.all, -38))
    t.bed(rumble(t.all), *[(at, db - 1) for at, db in roars + after], (t.all, -40))
    # Those of them the sea has: some near the lens. Once she is gone there is nothing else.
    crying = ((0, -9), (4, -11), (SHUTS - 1, -15), (SHUTS + 0.4, -15), (SHUTS + 1.6, -11))
    people(t, 40, 17, *crying, (t.long, -15), (t.all, -40), high=2400, cries=-1)
    for at, i, pitch, db, pan, metres in (
        (2.3, 1, 0.97, -19, -0.5, 40),
        (5.6, 9, 1.02, -20, 0.45, 50),
        (8.2, 5, 0.95, -19, -0.3, 40),
        (SHUTS + 1.3, 0, 1.04, -15, 0.4, 35),
        (SHUTS + 2.0, 4, 0.95, -15, -0.45, 30),
        (SHUTS + 2.7, 7, 1.0, -18, 0.15, 60),
    ):
        t.put(at, wet(away(cry(i, pitch=pitch), metres), 2.2, -5, dark=2400, seed=i), db, pan)
    for n, falls_in in enumerate(p for p in t.shot["plunges"] if p["from"] < SHUTS - 1):
        splash = away(of_ours(f"brawl/splash_{n + 2}", 0.7), 150)
        t.put(falls_in["from"], wet(splash, 2.4, -6, dark=1800, seed=n), -14, -0.1)
        t.put(falls_in["from"] - 1.1, wet(away(cry(n, pitch=1.05), 150), 2.4, -5, dark=1800), -20)
    rng = np.random.default_rng(42)
    for n, at in enumerate(np.arange(0.7, t.long - 0.3, 0.55)):
        arm = away(of_ours(f"brawl/stroke_{n % 5}", rng.uniform(0.8, 1.1)), 25)
        when, db, pan = at + rng.uniform(-0.2, 0.2), rng.uniform(-25, -19), rng.uniform(-0.7, 0.7)
        t.put(when, wet(arm, 0.9, -8, seed=n), db, pan)
    for at, i, pitch, db, pan in (
        (-0.5, 5, 0.62, -9, 0.15),
        (1.2, 1, 0.55, -7, -0.2),
        (3.4, 3, 0.5, -9, 0.1),
        (6.0, 0, 0.42, -11, -0.1),
    ):
        groans(t, at, i, db, pan, pitch=pitch, rings=5.0, back=-4)
    drains = take(117295, 14.2, 5.0, pitch=0.62, low=35, high=1500, rise=1.4, fall=0.6)
    t.put(SHUTS - 5.2, wet(drains, 2.5, -8, dark=900, seed=4), -6, -0.05)
    shut = take(83740, 2.25, 1.7, pitch=0.55, fall=1.1)
    t.put(SHUTS, wet(shut, 3.5, -4, dark=900, seed=5), -10)
    t.put(SHUTS, thump(33, 2.2, 1.6), -9)
    closes = take(376799, 19.3, 2.4, pitch=0.55, low=60, high=1800, rise=0.5, fall=1.7)
    t.put(SHUTS - 0.1, closes, -10)
    # Her air comes up after her, a breath of it and another.
    boils = runs(411761, t.all, at=1, apart=7, pitch=0.42, low=30, high=900)
    comes = ((0, -80), (SHUTS + 0.1, -60), (SHUTS + 0.7, -14), (SHUTS + 1.6, -18))
    t.bed(boils, *comes, (t.long, -24), (t.all, -45))
    for at, first, pitch, db, pan in (
        (0.75, 19.3, 0.66, -17, 0.15),
        (1.75, 24.0, 0.6, -20, -0.12),
    ):
        falls = take(376799, first, 1.9, pitch=pitch, low=70, high=2800, rise=0.12, fall=1.3)
        t.put(SHUTS + at, falls, db, pan)
    for at, i, pan in ((4.6, 1, 0.6), (8.6, 8, 0.5)):
        t.put(at, band(creak(i), 200, 3500), -24, pan)
    return t.done()


def lays():
    """At the water's edge with her: a breath, her sleeve on the planks, and next to nothing."""
    t = Track("lays", 0.6)
    night(t, (0, -16), (5, -16), at=8)
    t.bed(crowd(t.all, 9, 21, dark=1000), (0, -33), (5, -36))
    lapping = runs(364701, t.all, at=0.4, apart=1.5, pitch=0.7, high=2600)
    t.bed(lapping, (0, -20), (2.0, -14), (5, -14))
    clara, light = t.shot["extras"][0], next(p["from"] for p in t.shot["props"] if "from" in p)
    for i, (first, _) in enumerate(clara["blows"]):
        t.put(first - 0.5, wet(of_ours("body/in_1", 1.2), 0.3, -18, seed=1), -17, 0.05)
        t.put(first, wet(of_ours(f"body/out_{i}", 1.2), 0.3, -18, seed=2), -14, 0.05)
    t.put(0.75, wet(take(368388, 6.6, 1.2, low=250, high=5000, rise=0.05, fall=0.4), 0.5, -14), -21)
    leans = take(14186, 1.1, 1.1, pitch=0.8, low=120, high=5000, rise=0.25, fall=0.35)
    t.put(1.35, wet(leans, 0.3, -14, seed=3), -17, 0.1)
    t.put(1.9, wet(band(creak(2), 180), 0.5, -12, seed=4), -20, 0.2)
    # It is let go: a drop, the water her fingers leave, the small waves they made.
    t.put(light + 0.04, wet(take(166320, 0.24, 0.32, pitch=0.8), 0.6, -16, seed=5), -13)
    draws = take(431627, 0.85, 1.4, pitch=0.85, low=140, rise=0.1, fall=0.6)
    t.put(light + 0.02, wet(draws, 0.4, -16, seed=6), -9)
    for after, first, db in ((0.75, 0.24, -20), (1.15, 0.24, -23)):
        drips = take((166317, 166322)[db < -21], first, 0.3, pitch=0.9)
        t.put(light + after, wet(drips, 0.6, -14, seed=7), db, 0.05)
    return t.done()


# Seconds between two strokes at an oar, and into one that the blades bite (`film_acts.py`, `Rows`).
STROKES, BITES = 3.0, 0.24


def empty():
    """The flower on the water, and the boat's oars going off from it into the dark."""
    t = Track("empty", 1.5)
    night(t, (0, -11), (9, -10), at=6)
    t.bed(runs(364694, t.all, at=2, apart=7, pitch=0.8, high=5000), (0, -15), (9, -14))
    t.bed(crowd(t.all, 9, 21, dark=1000), (0, -29), (4.5, -38), (9, -60))
    lapping = runs(364701, t.all, at=0.4, apart=1.5, pitch=0.7, high=2600)
    t.bed(lapping, (0, -17), (4, -20), (9, -22))
    strokes = (316593, 316586, 316589, 316579)
    for n in range(4):
        at, off = BITES + n * STROKES, 9.0 + 3.3 * n
        db = -9 - 20 * np.log10(off / 9.0) * 1.3
        for side, pan, late in ((0, 0.30, 0.0), (1, 0.46, 0.05)):
            blade = take(strokes[(n + 2 * side) % 4], 0, None, pitch=0.74, low=70, fall=0.5)
            blade = away(blade, 3 * off)
            t.put(at + late, wet(blade, 1.4, -9 + n, dark=2600, seed=n), db - 3 * side, pan)
        # The looms in their rowlocks, as they take the pull and as they are let off it.
        for late, i, less in ((0.10, n + 1, 4), (1.16, n + 3, 8)):
            oar = away(band(creak(i), 170), 3 * off)
            knocks = away(struck(100400, i % 2, 0.5, pitch=0.8), 3 * off)
            x = wet(layered(oar, (0.05, knocks * 0.5)), 1.2, -9 + n, dark=2400, seed=i)
            t.put(at + late, x, db - less, 0.38)
    return t.done()


TRACKS = {
    "stars": stars,
    "bow": bow,
    "nest": nest,
    "salon": salon,
    "flower": flower,
    "eyes": eyes,
    "shape": shape,
    "bells": bells,
    "shout": shout,
    "bridge": bridge,
    "rings": rings,
    "helm": helm,
    "looms": looms,
    "grinds": grinds,
    "passes": passes,
    "tremor": tremor,
    "boilers": boilers,
    "belts": belts,
    "corridor": corridor,
    "staircase": staircase,
    "rocket": rocket,
    "rail": rail,
    "barred": barred,
    "parting": parting,
    "left": left,
    "band": band_plays,
    "falls": falls,
    "cracks": cracks,
    "splits": splits,
    "tears": tears,
    "hinges": hinges,
    "crashes": crashes,
    "stern": stern,
    "rears": rears,
    "her": her,
    "gone": gone,
    "lays": lays,
    "empty": empty,
}


# How loud each shot stands: LUFS over its loudest three seconds, or over all of a shorter one.
LOUD = {
    "stars": -33,
    "bow": -21,
    "nest": -28,
    "salon": -23,
    "flower": -28,
    "eyes": -28,
    "shape": -25,
    "bells": -20,
    "shout": -30,
    "bridge": -25,
    "rings": -19,
    "helm": -21,
    "looms": -18,
    "grinds": -12.5,
    "passes": -17,
    "tremor": -24,
    "boilers": -15,
    "belts": -25,
    "corridor": -14,
    "staircase": -14,
    "rocket": -25,
    "rail": -24,
    "barred": -24,
    "parting": -26,
    "left": -28,
    "band": -30,
    "falls": -15,
    "cracks": -15,
    "splits": -14,
    "tears": -13.5,
    "hinges": -15,
    "crashes": -13.5,
    "stern": -16,
    "rears": -15,
    "her": -24,
    "gone": -16,
    "lays": -31,
    "empty": -32,
}


def loudness(x, long=3.0):
    """BS.1770's, over the loudest `long` seconds."""
    size = 2 * len(x)
    s = 1j * (np.fft.rfftfreq(size, 1 / RATE) + 1e-6)
    shelf, low = s / 1681.97, s / 38.135
    weighs = (1.58489 * shelf**2 + 1.25872 / 0.70717 * shelf + 1) / (shelf**2 + shelf / 0.70717 + 1)
    weighs *= low**2 / (low**2 + low / 0.50033 + 1)
    heard = np.fft.irfft(np.fft.rfft(x, size, axis=0) * weighs[:, None], axis=0)[: len(x)]
    power = np.concatenate([[0], np.cumsum((heard**2).sum(1))])
    n = min(int(long * RATE), len(x))
    return -0.691 + 10 * np.log10((power[n:] - power[:-n]).max() / n + 1e-12)


def held(x):
    """Under the ceiling by a gain that moves before the peak does and lets go after it."""
    peaks = np.abs(x).max(1)
    n, ahead = len(peaks), int(0.004 * RATE)
    want = np.minimum(1, CEILING / np.maximum(peaks, 1e-9))
    blocks = np.pad(want, (0, -n % ahead), constant_values=1).reshape(-1, ahead).min(1)
    lets_go, gain = decibels(0.35), 1.0
    out = np.empty(len(blocks) + 1)
    for i, low in enumerate(np.minimum(blocks, np.append(blocks[1:], 1))):
        gain = min(low, gain * lets_go, 1.0)
        out[i] = gain
    out[-1] = gain
    smooth = np.interp(np.arange(n), np.arange(len(out)) * ahead, out)
    return x * np.minimum(smooth, want)[:, None], -20 * np.log10(out.min())


def write(name, x):
    x = np.stack([band(side, low=26) for side in x.T], 1)  # under it a speaker only moves air
    x, pressed = held(x * decibels(LOUD[name] - loudness(x)))
    path = AUDIO / "film" / f"{name}.ogg"
    path.parent.mkdir(parents=True, exist_ok=True)
    # libsndfile's encoder falls over on one long write.
    with soundfile.SoundFile(path, "w", RATE, 2, format="OGG", subtype="VORBIS") as file:
        for first in range(0, len(x), 4096):
            file.write(x[first : first + 4096])
    rms = 20 * np.log10(np.sqrt((x**2).mean()) + 1e-9)
    print(
        f"film/{name}: {len(x) / RATE:.2f} s, {rms:.1f} dB RMS, held {pressed:.1f} dB", flush=True
    )


def main(asked):
    unknown = [name for name in asked if name not in TRACKS]
    heard = {name for name, shot in SHOTS.items() if shot.get("sounds")}
    if unknown or set(TRACKS) != heard:
        sys.exit(f"no such shot: {unknown or sorted(set(TRACKS) ^ heard)}")
    for name in asked or TRACKS:
        write(name, TRACKS[name]())


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    foley.recordings, foley.orchestra = Path(sys.argv[1]), Path(sys.argv[2])
    main(sys.argv[3:])
