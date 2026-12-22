"""Her engine, her pours, a tired body, the score's layers: the sounds made here, the same bytes on every run.

    python tools/make_sounds.py          # writes them into assets/audio (numpy)

Mono 44.1 kHz 16-bit WAV, peak-normalised to -1 dBFS. The loops are made round: their noise is
shaped in the frequency domain of the whole loop, so end meets start with no seam. The pours are
grains of the kit's own CC0 flood recordings; everything else is synthesised.
"""

import wave
from pathlib import Path

import numpy as np

RATE = 44_100
PEAK = 10 ** (-1 / 20)
AUDIO = Path(__file__).resolve().parent.parent / "assets" / "audio"


def write(name, samples, rate=RATE):
    path = AUDIO / f"{name}.wav"
    path.parent.mkdir(parents=True, exist_ok=True)
    peak = np.abs(samples).max()
    whole = np.round(samples / peak * PEAK * 32767).astype("<i2")
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes(whole.tobytes())
    rms = 20 * np.log10(np.sqrt(np.mean((whole / 32767) ** 2)))
    print(f"{path.relative_to(AUDIO.parent.parent)}: {len(whole) / rate:.2f} s, {rms:.1f} dB RMS")


def read(name):
    with wave.open(str(AUDIO / f"{name}.wav")) as file:
        assert file.getframerate() == RATE and file.getnchannels() == 1
        return np.frombuffer(file.readframes(file.getnframes()), "<i2") / 32768


def round_noise(rng, count, low, high, slope=0.0):
    """Noise of one loop between two frequencies, `slope` dB an octave, unit RMS."""
    spectrum = np.fft.rfft(rng.standard_normal(count))
    hz = np.maximum(np.fft.rfftfreq(count, 1 / RATE), 1.0)
    edge = 1 / (1 + (low / hz) ** 6) / (1 + (hz / high) ** 6)
    noise = np.fft.irfft(spectrum * np.sqrt(edge) * hz ** (slope / 6.02), count)
    return noise / np.sqrt(np.mean(noise**2))


def strike(into, at, sound):
    """Adds a sound into a loop, running over its end into its start; its last 5 ms let go."""
    sound = sound * np.minimum(np.arange(len(sound), 0, -1) / (0.005 * RATE), 1)
    places = (int(at * RATE) + np.arange(len(sound))) % len(into)
    np.add.at(into, places, sound)


def seconds(length):
    return np.arange(int(length * RATE)) / RATE


def engine():
    """A triple-expansion engine at 76 turns a minute, six strokes a turn, heard in its room."""
    rng = np.random.default_rng(1912)
    turns, turn = 8, 60 / 76
    count = int(turns * turn * RATE)
    out = np.zeros(count)
    knock_noise = round_noise(rng, count, 420, 1_100)
    steam_noise = round_noise(rng, count, 250, 2_600, -4)
    # Per cylinder, high, middle and low pressure: its crank, thump Hz, thump, knock, steam.
    cylinders = [
        (0.0, 62.0, 0.55, 0.16, 0.22),
        (1 / 3, 52.0, 0.75, 0.12, 0.30),
        (2 / 3, 41.0, 1.00, 0.10, 0.42),
    ]
    for at in range(turns):
        for crank, hz, thump, knock, steam in cylinders:
            for stroke in (0.0, 0.5):
                when = (at + crank + stroke) * turn + rng.normal(0, 0.004)
                give = rng.uniform(0.85, 1.0) * (1.0 if stroke == 0 else 0.8)
                t = seconds(0.34)
                body = np.sin(2 * np.pi * (hz * t + 5 * (1 - np.exp(-t * 18)) / 18))
                strike(out, when, give * thump * body * (1 - np.exp(-t * 220)) * np.exp(-t * 13))
                t = seconds(0.06)
                start = rng.integers(count - len(t))
                tick = knock_noise[start : start + len(t)] * np.exp(-t * 90)
                strike(out, when + 0.012, give * knock * tick)
                t = seconds(0.42)
                start = rng.integers(count - len(t))
                puff = steam_noise[start : start + len(t)] * (1 - np.exp(-t * 30)) * np.exp(-t * 11)
                strike(out, when + 0.05, give * steam * puff)
    t = np.arange(count) / RATE
    # The dynamo, each tone a whole number of cycles round the loop.
    for hz, level in ((98, 0.030), (196, 0.022), (294, 0.010)):
        whole = round(hz * count / RATE) * RATE / count
        out += level * np.sin(2 * np.pi * whole * t)
    out += 0.14 * round_noise(rng, count, 30, 190, -3)
    out += 0.022 * round_noise(rng, count, 500, 5_000, -3)
    write("ship/engine", np.tanh(out * 0.9))


def pour():
    """Water that goes on falling: grains of the kit's two recordings of it, laid over each other."""
    rng = np.random.default_rng(1721)
    sources = [read("ship/flood_0"), read("ship/flood_1")]
    sources = [source / np.sqrt(np.mean(source**2)) for source in sources]
    length, grain = 7.0, 0.9
    count, size = int(length * RATE), int(grain * RATE)
    window = np.sin(np.pi * (np.arange(size) + 0.5) / size)
    out = np.zeros(count)
    grains = int(length / grain * 4)
    for at in range(grains):
        source = sources[at % 2]
        # Past each recording's own swell and before its end.
        start = rng.integers(int(0.5 * RATE), len(source) - size - int(0.3 * RATE))
        cut = source[start : start + size]
        strike(out, at * length / grains, cut / np.sqrt(np.mean(cut**2)) * window)
    write("ship/pour_loop", np.tanh(out / np.sqrt(np.mean(out**2)) * 0.28))


def thump():
    """The weight under a full shove: a body's low knock, over in a fifth of a second."""
    rng = np.random.default_rng(7)
    t = seconds(0.32)
    fall = np.cumsum(46 + 70 * np.exp(-t * 38)) / RATE
    low = np.sin(2 * np.pi * fall) * (1 - np.exp(-t * 900)) * np.exp(-t * 15)
    slap = round_noise(rng, len(t), 180, 900) * np.exp(-t * 70)
    write("brawl/thump", np.tanh(1.6 * low + 0.12 * slap) * np.clip((0.32 - t) / 0.03, 0, 1))


def heart():
    """One beat, heard from inside: two dull knocks."""
    t = seconds(0.5)
    out = np.zeros(len(t))
    for at, hz, level, rate in ((0.0, 48, 1.0, 24), (0.19, 60, 0.62, 30)):
        late = np.maximum(t - at, 0)
        out += (
            level * np.sin(2 * np.pi * hz * late) * (1 - np.exp(-late * 160)) * np.exp(-late * rate)
        )
    write("body/heart", out * np.clip((0.5 - t) / 0.05, 0, 1))


def breath(rng, kind, length, formants, rise):
    """Air through a throat: noise in its formants, swelling and dying as a chest does."""
    t = seconds(length)
    share = t / length
    air = 0.18 * round_noise(rng, len(t), 400, 7_000, -5)
    for hz, width, level in formants:
        air += level * round_noise(rng, len(t), hz - width, hz + width)
    swell = np.sin(np.pi * share**rise) ** 1.4
    flutter = 1 + 0.08 * np.interp(t, seconds(length)[::900], rng.standard_normal(len(t[::900])))
    write(kind, air * swell * flutter)


def breaths():
    rng = np.random.default_rng(1844)
    gasp = [(1_150, 190, 0.30), (2_500, 340, 0.26), (3_700, 500, 0.12)]
    blow = [(620, 150, 0.42), (1_250, 240, 0.24), (2_450, 380, 0.08)]
    for at in range(3):
        bend = 1 + 0.05 * (at - 1)
        inward = [(hz * bend, width, level) for hz, width, level in gasp]
        outward = [(hz * bend, width, level) for hz, width, level in blow]
        breath(rng, f"body/in_{at}", 0.46 + 0.04 * at, inward, 1.25)
        breath(rng, f"body/out_{at}", 0.62 + 0.05 * at, outward, 0.7)


def glass(at):
    """A pane going: a crack, then its shards ringing as they fall, most of them at once."""
    rng = np.random.default_rng(1851 + at)
    length = 1.1
    out = np.zeros(int(length * RATE))
    t = seconds(0.03)
    out[: len(t)] += 0.9 * round_noise(rng, len(t), 1_500, 12_000) * np.exp(-t * 160)
    for _ in range(70 + 15 * at):
        when = min(rng.exponential(0.11), length - 0.25)
        # A shard rings at a few tones of its own, none a whole multiple of another.
        tone = rng.uniform(2_200, 9_500)
        dies = rng.uniform(18, 70)
        t = seconds(min(0.24, 6 / dies))
        ring = sum(
            level * np.sin(2 * np.pi * tone * part * t + rng.uniform(0, 6.28))
            for part, level in ((1.0, 1.0), (1.47, 0.5), (2.09, 0.3))
        )
        hard = rng.uniform(0.05, 0.4) * np.exp(-when * 2.2)
        start = int(when * RATE)
        out[start : start + len(t)] += hard * ring * np.exp(-t * dies) * (1 - np.exp(-t * 4_000))
    write(f"ship/glass_{at}", out * np.clip((length - seconds(length)) / 0.05, 0, 1))


def mew(rng, length, low, high, rough):
    """One note of a gull: up fast and down slow, nasal, a rasp in it."""
    t = seconds(length)
    share = t / length
    hz = low + (high - low) * np.sin(np.pi * share**0.6) * (1 + 0.012 * np.sin(2 * np.pi * 23 * t))
    turn = 2 * np.pi * np.cumsum(hz) / RATE
    note = np.zeros(len(t))
    for part in range(1, 11):
        at = part * hz
        # Its throat: little of the fundamental, most about 2.6 and 3.9 kHz.
        throat = (
            0.22 + np.exp(-(((at - 2_600) / 750) ** 2)) + 0.6 * np.exp(-(((at - 3_900) / 650) ** 2))
        )
        note += throat / part**0.6 * np.sin(part * turn + rng.uniform(0, 6.28))
    rasp = 1 + rough * np.sin(2 * np.pi * rng.uniform(62, 85) * t + rng.uniform(0, 6.28))
    air = 0.04 * round_noise(rng, len(t), 2_000, 7_000)
    swell = np.sin(np.pi * share**0.5) ** 0.8 * np.minimum(t / 0.012, 1)
    return (note / np.abs(note).max() * rasp + air) * swell


def gull(at):
    """A gull's cry: one long mew, a mew of two notes, or its long call quickening to a wail."""
    rng = np.random.default_rng(1863 + at)
    calls = [
        [(0.0, 0.78, 640, 1_080, 0.22)],
        [(0.0, 0.24, 760, 1_280, 0.15), (0.31, 0.56, 660, 1_120, 0.25)],
        [(0.26 * n * 0.93**n, 0.19, 700 + 28 * n, 1_180 + 45 * n, 0.3) for n in range(5)]
        + [(1.07, 0.62, 720, 1_300, 0.3)],
    ][at]
    out = np.zeros(int((calls[-1][0] + calls[-1][1] + 0.05) * RATE))
    for start, length, low, high, rough in calls:
        note = mew(rng, length, low, high, rough)
        begin = int(start * RATE)
        out[begin : begin + len(note)] += note
    write(f"ship/gull_{at}", out)


def dynamo(rng, length, hz_from, hz_to, level_from, level_to):
    """A dynamo running down or up: its whine and its harmonics, and the hum it lights by."""
    t = seconds(length)
    share = t / length
    hz = hz_from * (hz_to / hz_from) ** (share**0.7)
    turns = 2 * np.pi * np.cumsum(hz) / RATE
    whine = sum(k**-1.3 * np.sin(k * turns + rng.uniform(0, 6.28)) for k in range(1, 9))
    level = level_from + (level_to - level_from) * share
    clack_t = seconds(0.06)
    clack = round_noise(rng, len(clack_t), 300, 5_000, -3) * np.exp(-clack_t * 80)
    clack += 1.5 * np.sin(2 * np.pi * 110 * clack_t) * np.exp(-clack_t * 45)
    out = 0.35 * whine * level
    out[: len(clack_t)] += 0.8 * clack
    return out * np.clip((length - t) / 0.08, 0, 1)


def power():
    rng = np.random.default_rng(1882)
    write("ship/power_down", dynamo(rng, 2.6, 380, 45, 1.0, 0.0))
    write("ship/power_up", dynamo(rng, 1.5, 70, 380, 0.3, 1.0))


def furnace():
    """A boiler's fire heard at its door: a low roar that breathes, and coal cracking."""
    rng = np.random.default_rng(1769)
    count = 6 * RATE
    t = np.arange(count) / RATE
    roar = round_noise(rng, count, 35, 900, -5)
    breath = 1 + 0.22 * np.sin(2 * np.pi * 3 * t / 6) + 0.12 * np.sin(2 * np.pi * 7 * t / 6 + 1)
    air = 0.10 * round_noise(rng, count, 900, 6_000, -4)
    out = (roar + air) * breath
    for _ in range(26):
        tick = seconds(0.012)
        crack = round_noise(rng, len(tick), 1_500, 8_000) * np.exp(-tick * 400)
        strike(out, rng.uniform(0, 6), rng.uniform(0.3, 1.2) * crack)
    write("ship/furnace", np.tanh(out * 0.3))


def quench():
    """Water reaching a grate: steam thrown off in one long spit."""
    rng = np.random.default_rng(1802)
    t = seconds(2.2)
    hiss = round_noise(rng, len(t), 1_400, 11_000, -1.5)
    spit = 1 + 0.5 * np.interp(t, t[::1_100], rng.standard_normal(len(t[::1_100])))
    swell = (1 - np.exp(-t * 40)) * np.exp(-t * 2.1)
    thump = 0.6 * np.sin(2 * np.pi * 70 * t) * np.exp(-t * 18)
    write("ship/quench", (0.5 * hiss * spit * swell + thump) * np.clip((2.2 - t) / 0.1, 0, 1))


def steam():
    """Her boilers blowing off through the pipes up her funnels, once her engines stop."""
    rng = np.random.default_rng(1912)
    count = 5 * RATE
    t = np.arange(count) / RATE
    out = round_noise(rng, count, 700, 12_000, -1.5)
    out += 0.5 * round_noise(rng, count, 2_100, 2_900)
    out += 0.4 * round_noise(rng, count, 90, 500, -3)
    write("ship/steam", out * (1 + 0.06 * np.sin(2 * np.pi * 11 * t / 5)) * 0.25)


def strain(at):
    """Her plates under pressure: steel groaning as it slips and holds, and rivets letting go."""
    rng = np.random.default_rng(2101 + at)
    t = seconds(1.5)
    hz = (62 + 9 * at) * (1 + 0.35 * t / 1.5) * (1 + 0.03 * np.sin(2 * np.pi * (5 + at) * t))
    turn = np.cumsum(hz) / RATE
    slips = sum(np.sin(2 * np.pi * n * turn) / n**0.7 for n in range(1, 14))
    grip = 0.55 + 0.45 * np.interp(t, t[::2_400], rng.uniform(-1, 1, len(t[::2_400])))
    out = 0.3 * slips * grip * np.sin(np.pi * t / 1.5) ** 0.7
    for when in np.sort(rng.uniform(0.15, 1.2, 3 + at)):
        tick = seconds(0.16)
        ping = sum(
            np.sin(2 * np.pi * rng.uniform(1_300, 4_200) * tick)
            * np.exp(-tick * rng.uniform(30, 60))
            for _ in range(4)
        )
        snap = round_noise(rng, len(tick), 900, 7_000) * np.exp(-tick * 220)
        strike(out, when, rng.uniform(0.35, 0.8) * (0.25 * ping + 0.5 * snap))
    write(f"ship/strain_{at}", np.tanh(out) * np.clip((1.5 - t) / 0.05, 0, 1))


def seams():
    """The seams of a room about to give way: water hissing through them, the plate droning behind."""
    rng = np.random.default_rng(2107)
    count = 4 * RATE
    t = np.arange(count) / RATE
    gusts = 1 + 0.25 * np.sin(2 * np.pi * 7 * t / 4) + 0.18 * np.sin(2 * np.pi * 19 * t / 4 + 2)
    out = 0.8 * round_noise(rng, count, 1_800, 9_500, -2) * gusts
    out += 0.35 * round_noise(rng, count, 2_600, 3_300) * (1 + 0.5 * np.sin(2 * np.pi * 5 * t / 4))
    for hz, loud in [(51, 1.0), (51.5, 0.9), (102.25, 0.5), (154, 0.3), (207.5, 0.16)]:
        out += 0.5 * loud * np.sin(2 * np.pi * hz * t)
    for _ in range(34):
        tick = seconds(0.03)
        spit = round_noise(rng, len(tick), 1_200, 7_000) * np.exp(-tick * 150)
        strike(out, rng.uniform(0, 4), rng.uniform(0.3, 1.4) * spit)
    write("ship/seams", np.tanh(out * 0.35))


def burst(at):
    """A room giving way: the boom in the chest, plate torn open and ringing, the sea after it."""
    rng = np.random.default_rng(2111 + at)
    t = seconds(2.6)
    fall = np.cumsum(32 + (88 - 10 * at) * np.exp(-t * 13)) / RATE
    boom = np.sin(2 * np.pi * fall) * (1 - np.exp(-t * 700)) * np.exp(-t * 3.4)
    crack = round_noise(rng, len(t), 250, 7_500, -2) * np.exp(-t * 26)
    rips = np.interp(t, t[::900], rng.uniform(0, 1, len(t[::900]))) ** 3
    tear = round_noise(rng, len(t), 380, 3_600) * rips * np.exp(-t * 5.5)
    ring = sum(
        np.sin(2 * np.pi * hz * (1 + 0.02 * at) * t) * np.exp(-t * fade) / (n + 1)
        for n, (hz, fade) in enumerate([(147, 3.0), (233, 4.2), (391, 5.5), (613, 7.0), (977, 9.0)])
    )
    rush = round_noise(rng, len(t), 300, 5_500, -3) * (1 - np.exp(-t * 6)) * np.exp(-t * 1.5)
    out = 1.5 * boom + 0.55 * crack + 0.8 * tear + 0.35 * ring + 0.32 * rush
    write(f"ship/burst_{at}", np.tanh(out) * np.clip((2.6 - t) / 0.2, 0, 1))


# The match's tune, Iridescent Deep: 64 bars at 100 beats a minute in E flat minor.
BEAT = 0.6
BAR = 4 * BEAT


def note(name, octave):
    steps = {"Db": 1, "Eb": 3, "F": 5, "Gb": 6, "Ab": 8, "Bb": 10, "Cb": 11}
    return 440 * 2 ** ((steps[name] + 12 * (octave + 1) - 69) / 12)


def dread():
    """The score's low layer: open fifths bowed under the tune, swelling over sixteen bars."""
    rate = 22_050
    rng = np.random.default_rng(1503)
    length = 16 * BAR
    count = round(length * rate)
    t = np.arange(count) / rate
    out = np.zeros(count)
    voices = [("Eb", 1, 1.0, 2), ("Bb", 1, 0.6, 3), ("Eb", 2, 0.5, 4), ("Bb", 2, 0.22, 5)]
    for name, octave, level, swells in voices:
        for cents in (-6, 0, 7):
            # Whole cycles round the loop, so it has no seam.
            cycles = round(note(name, octave) * 2 ** (cents / 1200) * length)
            phase = rng.uniform(0, 2 * np.pi)
            swell = 0.6 + 0.4 * np.sin(2 * np.pi * swells * t / length + phase)
            for k in range(1, int(900 / (cycles / length)) + 1):
                shine = k ** -(1.9 - 0.5 * swell)
                turn = 2 * np.pi * cycles * k * t / length + rng.uniform(0, 2 * np.pi)
                out += level * swell * shine * np.sin(turn)
    # Air over a string: noise held to notes of the key, each with a swell of its own.
    hz = np.fft.rfftfreq(count, 1 / rate)
    for name, octave, at in (("Eb", 4, 4), ("Bb", 4, 9), ("F", 4, 13)):
        middle = note(name, octave)
        spectrum = np.fft.rfft(rng.standard_normal(count))
        air = np.fft.irfft(spectrum * np.exp(-(((hz - middle) / (0.006 * middle)) ** 2)), count)
        away = np.abs((t / BAR - at + 8) % 16 - 8)
        out += 0.5 * air / np.sqrt(np.mean(air**2)) * np.exp(-((away / 1.6) ** 2))
    write("music/dread", np.tanh(out / np.sqrt(np.mean(out**2)) * 0.3), rate)


def drum(rng, hz, length, skin):
    t = seconds(length)
    turns = np.cumsum(hz * (1 + 0.7 * np.exp(-t * 45))) / RATE
    body = np.sin(2 * np.pi * turns) + 0.35 * np.sin(2 * np.pi * 1.5 * turns) * np.exp(-t * 14)
    slap = round_noise(rng, len(t), 250, 2_400, -3) * np.exp(-t * 60)
    return (body * np.exp(-t * 3.2 / length) + skin * slap) * (1 - np.exp(-t * 700))


def pulse():
    """The score's drums: a low heart of two strokes a bar, answered, with a dry tick over it."""
    rng = np.random.default_rng(1628)
    out = np.zeros(round(8 * BAR * RATE))
    bars = {
        "plain": [(0, 1.0), (3, 0.4), (8, 0.8), (11, 0.35)],
        "answer": [(0, 1.0), (3, 0.4), (8, 0.8), (10, 0.4), (13, 0.45), (14, 0.55)],
        "turn": [
            (0, 1.0),
            (4, 0.6),
            (8, 0.8),
            (10, 0.5),
            (12, 0.6),
            (13, 0.5),
            (14, 0.7),
            (15, 0.8),
        ],
    }
    order = ["plain", "answer", "plain", "answer", "plain", "answer", "plain", "turn"]
    for bar, kind in enumerate(order):
        for step, hard in bars[kind]:
            when = bar * BAR + step * BEAT / 4 + rng.normal(0, 0.003)
            high = 1.0 if step % 8 == 0 else 4 / 3
            strike(
                out, when, hard * drum(rng, note("Bb", 1) * high, 0.75 / high, 0.18 + 0.12 * hard)
            )
        for step in range(8):
            t = seconds(0.05)
            tick = round_noise(rng, len(t), 2_800, 9_000) * np.exp(-t * 110)
            strike(out, bar * BAR + step * BEAT / 2, (0.075 if step % 2 else 0.045) * tick)
    write("music/pulse", np.tanh(out * 0.8))


def bowed(rng, hz, length, hard):
    """A short stroke of low strings, three players not quite together."""
    t = seconds(length)
    out = np.zeros(len(t))
    for _ in range(3):
        late = np.maximum(t - rng.uniform(0, 0.012), 0)
        own = hz * 2 ** (rng.normal(0, 5) / 1200)
        phase = rng.uniform(0, 2 * np.pi)
        for k in range(1, int(4_500 / own) + 1):
            dies = 7 + 0.9 * k
            level = k**-1.1 * (1 - np.exp(-late * 130)) * np.exp(-late * dies)
            out += level * np.sin(2 * np.pi * own * k * late + k * phase)
    rosin = round_noise(rng, len(t), 900, 5_000, -3) * np.exp(-t * 45)
    return hard * (out / 3 + 0.10 * rosin) * np.clip((length - t) / 0.02, 0, 1)


def drive():
    """The score's last layer: low strings in eighths on the key's root, and great drums."""
    rng = np.random.default_rng(1915)
    out = np.zeros(round(8 * BAR * RATE))
    home = [("Eb", 3), ("Eb", 3), ("Bb", 2), ("Eb", 3), ("F", 3), ("Eb", 3), ("Db", 3), ("Eb", 3)]
    lift = [("Eb", 3), ("Eb", 3), ("Bb", 2), ("Eb", 3), ("Gb", 3), ("F", 3), ("Eb", 3), ("Db", 3)]
    for bar in range(8):
        for step, (name, octave) in enumerate(lift if bar % 4 == 3 else home):
            when = bar * BAR + step * BEAT / 2 + rng.normal(0, 0.003)
            hard = 1.0 if step in (0, 3, 6) else 0.62
            strike(out, when, bowed(rng, note(name, octave), 0.42, hard))
            if step in (0, 3, 6):
                strike(out, when, bowed(rng, note(name, octave - 1), 0.5, 0.8))
        for step, hard in ((0, 1.0), (6, 0.6), (12, 0.75)):
            when = bar * BAR + step * BEAT / 4
            strike(out, when, 0.9 * hard * drum(rng, note("Eb", 1), 0.9, 0.5))
        if bar % 4 == 3:
            for step in range(8, 16):
                hard = 0.25 + 0.05 * (step - 8)
                strike(out, bar * BAR + step * BEAT / 4, hard * drum(rng, note("Eb", 2), 0.3, 0.6))
    write("music/drive", np.tanh(out * 0.55))


if __name__ == "__main__":
    engine()
    pour()
    thump()
    heart()
    breaths()
    dread()
    pulse()
    drive()
    for pane in range(3):
        glass(pane)
    for cry in range(3):
        gull(cry)
    power()
    furnace()
    quench()
    steam()
    for plate in range(3):
        strain(plate)
    seams()
    for room in range(2):
        burst(room)
