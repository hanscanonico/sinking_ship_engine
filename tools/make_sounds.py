"""Her engine, her pours, a tired body: the sounds made here, the same bytes on every run.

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


def write(name, samples):
    path = AUDIO / f"{name}.wav"
    path.parent.mkdir(parents=True, exist_ok=True)
    peak = np.abs(samples).max()
    whole = np.round(samples / peak * PEAK * 32767).astype("<i2")
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(whole.tobytes())
    rms = 20 * np.log10(np.sqrt(np.mean((whole / 32767) ** 2)))
    print(f"{path.relative_to(AUDIO.parent.parent)}: {len(whole) / RATE:.2f} s, {rms:.1f} dB RMS")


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


if __name__ == "__main__":
    engine()
    pour()
    thump()
    heart()
    breaths()
