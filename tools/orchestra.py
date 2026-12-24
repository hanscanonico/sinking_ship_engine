"""An orchestra of recorded players: notes in, a stereo mix in a hall out (`tools/make_score.py` writes for it).

The players are VSCO 2 Community Edition's recordings (Versilian Studios, CC0): nothing here is a
synthesiser. A held note blends the soft and the loud recording of its pitch as its dynamics move,
a section is doubled from the recordings a step away, and a connected note begins inside its bow.
A `Loop` is rendered round: what rings past its end is heard at its start.
"""

import re
from pathlib import Path

import numpy as np

RATE = 44_100
STEPS = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def midi(name):
    """D4 is 62; `#` and `b` as written."""
    found = re.fullmatch(r"([A-G])([#b]?)(-?\d)", name)
    sharp = {"#": 1, "b": -1, "": 0}[found[2]]
    return STEPS[found[1]] + sharp + 12 * (int(found[3]) + 1)


def hertz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def decibels(level):
    return 10 ** (level / 20)


def read(path):
    import soundfile

    samples, rate = soundfile.read(path, always_2d=True, dtype="float32")
    assert rate == RATE, path
    return samples if samples.shape[1] == 2 else np.repeat(samples, 2, axis=1)


def envelope(samples, window=0.02):
    """RMS each `window` seconds."""
    step = int(window * RATE)
    mono = samples.mean(axis=1)
    whole = len(mono) // step * step
    return np.sqrt((mono[:whole].reshape(-1, step) ** 2).mean(axis=1) + 1e-14)


def pitch_of(samples, near):
    """The recording's own pitch within half a step of `near`, a midi note, as a fraction of steps."""
    middle = samples.mean(axis=1)[int(0.3 * RATE) : int(1.5 * RATE)]
    if len(middle) < 0.1 * RATE:
        return float(near)
    size = 1 << int(np.ceil(np.log2(len(middle) * 4)))
    power = np.abs(np.fft.rfft(middle * np.hanning(len(middle)), size))
    cents = np.arange(-60, 61, 2)
    best, most = 0, 0.0
    for cent in cents:
        hz = hertz(near + cent / 100)
        bins = (np.arange(1, 9) * hz * size / RATE).astype(int)
        bins = bins[bins < len(power)]
        heard = float((power[bins] / np.arange(1, len(bins) + 1) ** 0.5).sum())
        if heard > most:
            best, most = cent, heard
    return near + best / 100


def at_pitch(samples, ratio):
    """Read faster or slower, by four-point interpolation."""
    if abs(ratio - 1) < 1e-6:
        return samples
    places = np.arange(0, len(samples) - 3, ratio)
    whole = places.astype(int)
    t = (places - whole)[:, None].astype("float32")
    a, b, c, d = (samples[np.clip(whole + n, 0, len(samples) - 1)] for n in (-1, 0, 1, 2))
    return b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a)))


# A file's marking to its layer.
HARD = {"pp": 1, "p": 1, "mp": 2, "mf": 2, "f": 3, "ff": 3, "fff": 3}


class Recording:
    def __init__(self, path, note, layer):
        self.path, self.note, self.layer = path, note, layer
        self.samples = None

    def load(self, held):
        if self.samples is not None:
            return
        samples = read(self.path)
        loud = envelope(samples)
        top = np.percentile(loud, 90)
        starts = int(np.argmax(loud > 0.06 * top))
        samples = samples[max(0, starts * int(0.02 * RATE) - int(0.004 * RATE)) :]
        loud = envelope(samples)
        whole = self.note is not None and float(self.note).is_integer()
        # A note given in fractions is one measured: a drum has no harmonics to find it by.
        self.tuned = pitch_of(samples, self.note) if whole else self.note
        if held:
            body = loud[int(0.4 / 0.02) : int(3.0 / 0.02)]
            self.level = float(np.sqrt((body**2).mean())) if len(body) else float(loud.max())
            # Seconds until it speaks: the beat is where a listener hears the note, not the bow.
            self.speaks = 0.02 * float(np.argmax(loud > 0.5 * self.level))
        else:
            self.level = float(np.abs(samples).max())
            self.speaks = 0.02 * float(np.argmax(loud > 0.4 * loud.max()))
        self.samples = samples


class Players:
    """One instrument in one way of playing, its recordings by pitch and by how hard they play."""

    def __init__(self, folder, pattern, up=0, held=True, trim=0.0, notes=None):
        """`up`: octaves its files' names sit under what sounds; `notes`: a name to its midi note."""
        self.held, self.trim = held, trim
        self.turn = 0
        self.of = {}
        for path in sorted(Path(folder).glob("*.wav")):
            found = re.search(pattern, path.name)
            if not found:
                continue
            named = found.groupdict()
            note = notes(found["note"]) if notes else midi(found["note"]) + 12 * up
            layer = named.get("layer", "1")
            layer = HARD[layer] if layer in HARD else int(layer)
            self.of.setdefault(layer, []).append(Recording(path, note, layer))
        assert self.of, f"no recordings in {folder} like {pattern}"
        self.layers = sorted(self.of)

    def nearest(self, note, layer, skip=0):
        """The `skip`th nearest recording; none is pulled further than it must be."""
        by_far = sorted(self.of[layer], key=lambda r: (abs(r.note - note), str(r.path)))
        notes = list(dict.fromkeys(r.note for r in by_far))
        chosen = [r for r in by_far if r.note == notes[min(skip, len(notes) - 1)]]
        take = chosen[self.turn % len(chosen)]
        take.load(self.held)
        return take

    def cut(self, take, note, cents, skip, length):
        """`length` seconds of a recording at a pitch, `skip` seconds of its start left out."""
        ratio = 2 ** ((note + cents / 100 - take.tuned) / 12)
        first = int(skip * RATE)
        need = int((length * ratio + 0.05) * RATE) + 4
        source = take.samples[first:]
        if len(source) < need:
            source = lasting(source, need)
        return at_pitch(source[:need], ratio)[: int(length * RATE)]


def lasting(samples, need):
    """Its held middle repeated, each turn faded into the next, until it is long enough."""
    fade = int(0.35 * RATE)
    whole = len(samples)
    begin, end = int(whole * 0.3), int(whole * 0.8)
    if end - begin < 2 * fade:
        return np.concatenate([samples, np.zeros((max(0, need - whole), 2), samples.dtype)])
    rise = np.sqrt(np.linspace(0, 1, fade, dtype="float32"))[:, None]
    out = samples[:end].copy()
    while len(out) < need:
        turn = samples[begin:end].copy()
        turn[:fade] = turn[:fade] * rise + out[-fade:] * rise[::-1]
        out = np.concatenate([out[:-fade], turn])
    return out


# Where each sits, -1 left to 1 right, and how far back, 0 at the desk to 1 at the wall.
SEATS = {
    "violins": (-0.45, 0.35),
    "seconds": (-0.18, 0.45),
    "violas": (0.20, 0.45),
    "cellos": (0.42, 0.35),
    "basses": (0.58, 0.5),
    "solo": (-0.12, 0.2),
    "harp": (-0.55, 0.45),
    "piano": (-0.25, 0.4),
    "flute": (-0.08, 0.5),
    "clarinet": (0.10, 0.5),
    "horns": (-0.35, 0.75),
    "trumpets": (0.12, 0.75),
    "trombones": (0.38, 0.75),
    "tuba": (0.48, 0.75),
    "timpani": (-0.10, 0.85),
    "drums": (0.0, 0.7),
    "metal": (0.15, 0.85),
}


class Hall:
    """A concert hall's answer: its first returns off the walls, then a tail darker as it dies."""

    def __init__(self, seconds=2.3, seed=1912):
        rng = np.random.default_rng(seed)
        count = int(3.4 * RATE)
        t = np.arange(count) / RATE
        hz = np.fft.rfftfreq(count, 1 / RATE)
        tail = np.zeros((count, 2))
        bands = [(40, 180, 1.12), (180, 700, 1.0), (700, 2_500, 0.86), (2_500, 9_000, 0.5)]
        for side in range(2):
            noise = np.fft.rfft(rng.standard_normal(count))
            for low, high, lasts in bands:
                edge = 1 / (1 + (low / np.maximum(hz, 1)) ** 6) / (1 + (hz / high) ** 6)
                band = np.fft.irfft(noise * np.sqrt(edge), count)
                tail[:, side] += band * 10 ** (-3 * t / (seconds * lasts))
        tail *= (1 - np.exp(-t * 28))[:, None] * (t > 0.018)[:, None]
        tail /= np.sqrt((tail**2).sum(axis=0)).mean()
        early = np.zeros((count, 2))
        for side in range(2):
            for when in np.sort(rng.uniform(0.009, 0.085, 12)):
                early[int(when * RATE), side] += rng.choice([-1, 1]) * 0.42 * np.exp(-when * 20)
        # A wall takes the highs.
        dull = 1 / (1 + (hz / 5_500) ** 2)
        early = np.fft.irfft(np.fft.rfft(early, axis=0) * dull[:, None], count, axis=0)
        self.early, self.tail = early, tail


def through_water(x, when, over, corner):
    """Dull from `when` on, over `over` seconds: little above `corner` Hz comes through."""
    hz = np.fft.rfftfreq(len(x), 1 / RATE)
    gain = 1 / np.sqrt(1 + (hz / corner) ** 4)
    dull = np.fft.irfft(np.fft.rfft(x, axis=0) * gain[:, None], len(x), axis=0)
    share = np.clip((np.arange(len(x)) / RATE - when) / over, 0, 1)[:, None]
    return x * (1 - share) + dull * share


class Mix:
    """A stereo canvas `beats` long. `loop`: what rings past the end goes round to the start."""

    def __init__(self, beats, tempo, loop, tail=5.0, seed=7):
        self.beat = 60 / tempo
        self.loop = loop
        self.frames = round(beats * self.beat * RATE)
        self.count = self.frames if loop else self.frames + int(tail * RATE)
        self.seats = {}
        self.scenes = []
        self.sinks = None
        self.rides = [(0, 0)]  # the hand on its fader: (second, dB)
        self.rng = np.random.default_rng(seed)

    def add(self, seat, when, sound, level):
        """`when` in seconds; a loop takes what falls before its start at its end."""
        canvas = self.seats.setdefault(seat, np.zeros((self.count, 2), "float32"))
        first = round(when * RATE)
        if self.loop:
            done = 0
            first %= self.count
            while done < len(sound):
                room = min(self.count - first, len(sound) - done)
                canvas[first : first + room] += level * sound[done : done + room]
                done, first = done + room, 0
            return
        if first < 0:
            sound, first = sound[-first:], 0
        room = min(self.count - first, len(sound))
        if room > 0:
            canvas[first : first + room] += level * sound[:room]

    def hold(self, seat, players, note, at, beats, dynamics, tied=False, desks=2, level=0.0):
        """A held note. `dynamics`: 0 to 1, a number, or (start, middle, end) of its swell."""
        rng = self.rng
        length = beats * self.beat
        swell = dynamics if isinstance(dynamics, tuple) else (dynamics,) * 3
        soft, loud = players.layers[0], players.layers[-1]
        let_go = 0.30 if length > 0.5 else 0.18
        for desk in range(desks):
            cents = rng.normal(0, 2.5) + (0 if desk == 0 else rng.choice([-5, 5]))
            late = rng.uniform(-0.006, 0.010) + (0 if desk == 0 else rng.uniform(0.006, 0.022))
            parts = []
            for layer in dict.fromkeys((soft, loud)):
                take = players.nearest(note, layer, skip=desk)
                skip = min(0.16, take.speaks + 0.05) if tied else 0.0
                early = 0.05 if tied else min(take.speaks, 0.12)
                sound = players.cut(take, note, cents, skip, length + early + let_go)
                parts.append((sound / take.level, early))
            early = max(early for _, early in parts)
            size = int((length + early + let_go) * RATE)
            out = np.zeros((size, 2), "float32")
            t = np.arange(size) / RATE - early
            curve = np.interp(t, (0, 0.55 * length, length), swell)
            blend = np.clip(curve, 0, 1) ** 1.3
            shares = [np.cos(blend * np.pi / 2), np.sin(blend * np.pi / 2)]
            if len(parts) == 1:
                shares = [np.ones(size)]
            for (sound, own), share in zip(parts, shares, strict=True):
                first = int((early - own) * RATE)
                room = min(size - first, len(sound))
                out[first : first + room] += sound[:room] * share[first : first + room, None]
            loudness = decibels(-26 * (1 - curve))
            fade = np.minimum(1, np.maximum(0, (length + let_go - t) / let_go)) ** 1.6
            if tied:
                fade = fade * np.clip((t + early) / 0.09, 0, 1)
            shaped = (out * (loudness * fade)[:, None]).astype("float32")
            gain = decibels(players.trim + level - (0 if desk == 0 else 3.0))
            self.add(seat, at * self.beat - early + late, shaped, gain * 0.10)
        players.turn += 1

    def strike(self, seat, players, note, at, hard, desks=2, rings=None, level=0.0):
        """A short note: plucked, bounced off the string, or struck; it rings as it was recorded."""
        rng = self.rng
        place = hard * len(players.layers)
        layer = players.layers[min(int(place), len(players.layers) - 1)]
        for desk in range(desks):
            take = players.nearest(note, layer, skip=(players.turn + desk) % 2 if desks > 1 else 0)
            length = min(rings or 9.0, len(take.samples) / RATE - 0.02)
            sound = players.cut(take, note, rng.normal(0, 3), 0.0, max(length, 0.1))
            if rings:
                t = np.arange(len(sound)) / RATE
                sound = sound * np.clip((length - t) / min(0.08, length / 2), 0, 1)[:, None]
            late = rng.normal(0, 0.004) + (0 if desk == 0 else rng.uniform(0.003, 0.014))
            loudness = -22 * (1 - hard) + players.trim + level + rng.normal(0, 0.6)
            gain = decibels(loudness - (0 if desk == 0 else 3.0))
            when = at * self.beat - min(take.speaks, 0.04) + late
            self.add(seat, when, (sound / take.level).astype("float32"), gain * 0.32)
        players.turn += 1

    def hit(self, seat, kit, at, hard, pitch=1.0, level=0.0, ends_at=False):
        """A drum or a cymbal of a `Kit`; `ends_at` puts the end of a roll on the beat."""
        take = kit.take(hard)
        sound = at_pitch(take.samples, pitch) if pitch != 1.0 else take.samples
        when = at * self.beat + self.rng.normal(0, 0.003) - take.speaks / pitch
        if ends_at:
            when = at * self.beat - kit.peak_of(take) / pitch
        gain = decibels(-20 * (1 - hard) + kit.trim + level)
        self.add(seat, when, sound / take.level, gain * 0.5)

    def drowned(self, when, over, corner):
        """What is written so far, until it is silenced, is heard from `when` on as through water."""
        self.sinks = (when, over, corner)

    def silence(self, when, over, hall=0.45):
        """All that is written so far stops at `when`, over `over` seconds, and the hall after `hall`."""
        first, fade = int(when * RATE), int(over * RATE)
        for canvas in self.seats.values():
            canvas[first : first + fade] *= np.linspace(1, 0, fade, dtype="float32")[:, None]
            canvas[first + fade :] = 0
        self.scenes.append((self.seats, first, int(hall * RATE), self.sinks))
        self.seats, self.sinks = {}, None

    def rendered(self, hall, wet=0.0):
        """Everyone in their seats, and the hall's answer; `wet` dB over the usual."""
        out = self.in_the_hall(self.seats, hall, wet)
        for seats, first, fade, sinks in self.scenes:
            scene = self.in_the_hall(seats, hall, wet)
            if sinks:
                scene = through_water(scene, *sinks)
            fade = min(fade, len(scene) - first)
            scene[first : first + fade] *= (np.linspace(1, 0, fade) ** 2)[:, None]
            scene[first + fade :] = 0
            out += scene
        fader = np.interp(np.arange(len(out)) / RATE, *zip(*self.rides, strict=True))
        return out * decibels(fader)[:, None]

    def in_the_hall(self, seats, hall, wet):
        out = np.zeros((self.count, 2))
        size = self.count if self.loop else self.count + len(hall.tail)
        size += size % 2
        hz = np.fft.rfftfreq(size, 1 / RATE)
        answers = [np.zeros((size // 2 + 1, 2), complex) for _ in range(2)]
        for seat, canvas in seats.items():
            across, back = SEATS[seat]
            # The recordings are stereo already: narrowed, then turned to their seat.
            middle = canvas.mean(axis=1)
            side = (canvas[:, 0] - canvas[:, 1]) * 0.5
            angle = (across + 1) * np.pi / 4
            left = middle * np.cos(angle) * np.sqrt(2) + 0.55 * side
            right = middle * np.sin(angle) * np.sqrt(2) - 0.55 * side
            spectrum = np.fft.rfft(np.stack([left, right], axis=1), size, axis=0)
            # Far seats are heard duller.
            spectrum *= (1 / (1 + (hz / (16_000 - 8_000 * back)) ** 2))[:, None]
            direct = np.fft.irfft(spectrum, size, axis=0)[: self.count]
            out += direct * decibels(-5.0 * back)
            answers[0] += spectrum * decibels(-3.5)
            answers[1] += spectrum * decibels(-13.5 + 7.0 * back + wet)
        for heard, answer in zip((hall.early, hall.tail), answers, strict=True):
            if self.loop:
                # Round the loop: the tail of the end is under the start.
                turns = np.zeros((size, 2))
                for first in range(0, len(heard), size):
                    part = heard[first : first + size]
                    turns[: len(part)] += part
                heard = turns
            across = np.fft.rfft(heard, size, axis=0)
            out += np.fft.irfft(answer * across, size, axis=0)[: self.count]
        return out


class Kit:
    """Unpitched: files by how hard they are struck, softest first."""

    def __init__(self, files, trim=0.0):
        self.takes = [[Recording(path, None, n) for path in group] for n, group in enumerate(files)]
        self.trim, self.turn = trim, 0

    def take(self, hard):
        group = self.takes[min(int(hard * len(self.takes)), len(self.takes) - 1)]
        self.turn += 1
        take = group[self.turn % len(group)]
        take.load(held=False)
        return take

    def peak_of(self, take):
        """Seconds to where a roll is loudest."""
        return 0.02 * float(np.argmax(envelope(take.samples)))


def smoothed(gain, seconds):
    """A gain that is down before a peak comes and lets go over `seconds`, block by block."""
    block = int(0.002 * RATE)
    whole = int(np.ceil(len(gain) / block))
    least = np.array([gain[n * block : (n + 1) * block].min() for n in range(whole)])
    # Down two blocks ahead.
    ahead = np.minimum.reduce([np.roll(least, -n) for n in range(3)])
    back = np.exp(-block / RATE / seconds)
    held, now = np.empty(whole), 1.0
    # Twice round, so that a loop's start knows its end.
    for _turn in range(2):
        for n in range(whole):
            now = min(ahead[n], 1 - (1 - now) * back)
            held[n] = now
    middles = (np.arange(whole) + 0.5) * block
    return np.interp(np.arange(len(gain)), middles, held)


def finished(mix, warmth=1.0, air=1.0, most=3.0):
    """The desk's last touches: no rumble, some warmth and air, and its peaks held `most` dB at most."""
    count = len(mix)
    hz = np.maximum(np.fft.rfftfreq(count, 1 / RATE), 1.0)
    low = 1 / np.sqrt(1 + (30 / hz) ** 6)
    shelf = 1 + (decibels(warmth) - 1) / (1 + (hz / 180) ** 2)
    open_ = 1 + (decibels(air) - 1) * (hz / 7_000) ** 2 / (1 + (hz / 7_000) ** 2)
    boxy = 1 - 0.16 * np.exp(-((np.log2(hz / 380) / 0.7) ** 2))
    spectrum = np.fft.rfft(mix, axis=0) * (low * shelf * open_ * boxy)[:, None]
    out = np.fft.irfft(spectrum, count, axis=0)
    peaks = np.abs(out).max(axis=1)
    over = peaks.max() * decibels(-most)
    return out * smoothed(np.minimum(1, over / np.maximum(peaks, 1e-9)), 0.12)[:, None]
