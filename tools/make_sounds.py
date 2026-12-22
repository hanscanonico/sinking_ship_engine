"""A heart, glass, gulls, her dynamos and her straining plates: synthesised, the same bytes on every run.

    python tools/make_sounds.py          # writes them into assets/audio (numpy)

Mono 44.1 kHz 16-bit WAV, peak-normalised to -1 dBFS. What was recorded is tools/make_foley.py's,
the score tools/make_score.py's.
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


if __name__ == "__main__":
    heart()
    for pane in range(3):
        glass(pane)
    for cry in range(3):
        gull(cry)
    power()
    for plate in range(3):
        strain(plate)
