"""A heart, glass, gulls, dynamos, straining plates and her lifts: synthesised, the same bytes on every run.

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


def ring(rng, length, modes, decay):
    """Iron struck: its modes, the higher the sooner gone."""
    t = seconds(length)
    return sum(
        np.sin(2 * np.pi * hz * t + rng.uniform(0, 6.28))
        * np.exp(-t * decay * (hz / modes[0]) ** 0.5)
        for hz in modes
    ) / len(modes)


def gate(at):
    """A lift's iron gate run along its track, its bars rattling, and home against its post."""
    rng = np.random.default_rng(1912 + at)
    length, home = 1.35, 0.93
    t = seconds(length)
    run = np.clip(t / 0.12, 0, 1) * np.clip((home - t) / 0.06, 0, 1)
    wheels = 0.6 + 0.4 * np.sin(2 * np.pi * (21 + 3 * at) * t + 1.5 * np.sin(2 * np.pi * 3 * t))
    out = 0.42 * round_noise(rng, len(t), 140, 900, -3) * run * wheels
    for when in np.sort(rng.uniform(0.04, home - 0.05, 26)):
        bars = rng.uniform(1_100, 3_000) * np.array([1.0, 1.62, 2.41])
        strike(out, when, rng.uniform(0.1, 0.38) * ring(rng, 0.09, bars, 55))
    post = np.array([410, 1_040, 1_870, 2_950, 4_300]) * (1 + 0.04 * at)
    strike(out, home, 1.5 * ring(rng, 0.4, post, 16))
    knock = seconds(0.12)
    strike(out, home, 1.1 * np.sin(2 * np.pi * 118 * knock) * np.exp(-knock * 42))
    write(f"ship/gate_{at}", np.tanh(1.2 * out) * np.clip((length - t) / 0.06, 0, 1))


def lift_door(at):
    """A lift's oak doors: the latch, the hinges, and the leaf fetching up softly."""
    rng = np.random.default_rng(1911 + at)
    t = seconds(1.2)
    out = np.zeros(len(t))
    strike(out, 0.02, 0.5 * ring(rng, 0.06, np.array([1_650, 2_900, 4_700]), 90))
    turn = np.cumsum((210 + 40 * at) * (1 + 0.12 * np.sin(2 * np.pi * 1.7 * t))) / RATE
    hinge = sum(np.sin(2 * np.pi * n * turn) / n for n in range(1, 9))
    grip = np.interp(t, t[::1_600], rng.uniform(0, 1, len(t[::1_600]))) ** 3
    out += 0.12 * hinge * grip * np.sin(np.pi * np.clip(t / 0.9, 0, 1))
    knock = seconds(0.2)
    leaf = sum(np.sin(2 * np.pi * hz * knock) * np.exp(-knock * hz / 5) for hz in (92, 171, 260))
    strike(
        out, 0.9, 0.7 * leaf + 0.15 * round_noise(rng, len(knock), 90, 1_200) * np.exp(-knock * 60)
    )
    write(f"ship/lift_door_{at}", out * np.clip((1.2 - t) / 0.05, 0, 1))


def lift():
    """A car under way: its winding engine's whine, its worm's grumble, its shoes on their rails."""
    rng = np.random.default_rng(1910)
    length = 4.0
    t = seconds(length)
    # Whole turns in the loop, so that it meets itself.
    turns, slots = 13.25, 371.0
    whine = sum(
        k**-1.6 * np.sin(2 * np.pi * k * slots * t + rng.uniform(0, 6.28)) for k in range(1, 6)
    )
    whine *= 1 + 0.3 * np.sin(2 * np.pi * turns * t)
    worm = sum(
        np.sin(2 * np.pi * k * 2 * turns * t + rng.uniform(0, 6.28)) / k for k in range(1, 9)
    )
    out = 0.13 * whine + 0.24 * worm + 0.34 * round_noise(rng, len(t), 45, 260, -3)
    shoes = 1 + 0.5 * np.sin(2 * np.pi * 0.75 * t)
    out += 0.06 * round_noise(rng, len(t), 900, 4_200, -4) * shoes
    for joint in (0.85, 2.9):
        knock = seconds(0.09)
        strike(out, joint, 0.35 * np.sin(2 * np.pi * 96 * knock) * np.exp(-knock * 50))
    write("ship/lift", out)


if __name__ == "__main__":
    heart()
    for pane in range(3):
        glass(pane)
    for cry in range(3):
        gull(cry)
    power()
    for plate in range(3):
        strain(plate)
    for run in range(3):
        gate(run)
    for leaf in range(2):
        lift_door(leaf)
    lift()
