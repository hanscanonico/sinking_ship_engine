"""The score: her theme, the match's five layers, the menu's piece and the cues, played by an orchestra.

    git clone --depth 1 https://github.com/sgossner/VSCO-2-CE ORCHESTRA      # 2.3 GB, CC0
    uv run --with numpy --with soundfile tools/make_score.py ORCHESTRA [NAME...]

One theme in D minor runs through all of it. The match's layers are 32 bars at 100 beats a minute
over one harmony, each a loop of the same length, so any of them may sound with any other
(`sound::score` brings them in and out on the bar). Written into assets/audio/music as Ogg Vorbis,
the same notes on every run; the levels they are balanced at are printed for `soundkit.json`.
"""

import sys
from pathlib import Path

import numpy as np
from film_reel import CLIMBS, SHOTS, SHUTS, act, dips, parts
from orchestra import RATE, Hall, Kit, Mix, Players, decibels, envelope, finished, midi

MUSIC = Path(__file__).resolve().parent.parent / "assets" / "audio" / "music"
TEMPO = 100
BARS = 32
BAR = 4

# One chord a bar: its root, and the tones a section may take.
CHORDS = {
    "Dm": ("D", "D F A"),
    "Bb": ("Bb", "Bb D F"),
    "C": ("C", "C E G"),
    "F": ("F", "F A C"),
    "Gm": ("G", "G Bb D"),
    "A": ("A", "A C# E"),
    "Asus": ("A", "A D E"),
    "C/E": ("E", "C E G"),
    "Edim": ("G", "E G Bb"),
    "D": ("D", "D F# A"),
    "G": ("G", "G B D"),
    "Bm": ("B", "B D F#"),
    "A7": ("A", "A C# E G"),
}
HARMONY = (
    "Dm Dm Bb C Dm F Gm A Dm Dm Bb C F C/E Bb Dm Bb F C Dm Bb F Gm A Gm Dm A Dm Gm Edim Asus A"
).split()

# Her theme, a bar between bars: each note and its beats.
CALL = "D4 1.5 E4 .5 F4 2 | A4 3 G4 1 | F4 1.5 G4 .5 F4 1 D4 1 | E4 3 C4 1"
ANSWER = "D4 1.5 E4 .5 F4 1 A4 1 | C5 3 A4 1 | Bb4 1.5 A4 .5 G4 1 D4 1 | E4 3 C#4 1"
AGAIN = "D4 1.5 E4 .5 F4 2 | A4 3 A4 1 | D5 1.5 C5 .5 Bb4 1 A4 1 | G4 3 E4 1"
HOME = "F4 1.5 G4 .5 A4 1 C5 1 | G4 3 E4 1 | F4 1.5 E4 .5 D4 1 F4 1 | D4 4"
RISE = "D5 1.5 D5 .5 D5 1 F5 1 | C5 3 A4 1 | E5 1.5 D5 .5 C5 1 G4 1 | A4 3 F4 .5 G4 .5"
CREST = "D5 1.5 D5 .5 D5 1 F5 1 | C5 3 F5 1 | D5 1.5 C5 .5 Bb4 1 G4 1 | A4 4"
STORM = "G4 .5 A4 .5 Bb4 1 D5 2 | F4 .5 G4 .5 A4 1 D5 2 | E4 .5 F4 .5 G4 1 C#5 2 | D5 3 A4 1"
BREAK = "Bb4 1 D5 1 G5 2 | E5 2 Bb4 1 G4 1 | A4 2 D5 2 | C#5 4"
THEME = " | ".join([CALL, ANSWER, AGAIN, HOME, RISE, CREST, STORM, BREAK])
# Nearer, My God, to Thee (Bethany, Lowell Mason, 1856): what her band is said to have played last.
HYMN = "F#4 2 E4 1 D4 1 | D4 1.5 B3 .5 B3 2 | A3 2 D4 1 F#4 1 | E4 4"
HYMN_HOME = "F#4 2 E4 1 D4 1 | D4 1.5 B3 .5 B3 2 | A3 2 C#4 1 E4 1 | D4 4"


def phrase(notes, first, last):
    return [(b, n, d) for b, n, d in notes if first * 4 <= b < last * 4]


def raised(notes, by):
    return [(b, n + by, d) for b, n, d in notes]


def tune(written, up=0):
    """(beat, note, beats) of each note; a bar that is not four beats is a slip of the pen."""
    out, at = [], 0.0
    for bar, text in enumerate(written.split("|")):
        words = text.split()
        length = 0.0
        for name, beats in zip(words[::2], words[1::2], strict=True):
            if name != "-":
                out.append((at + length, midi(name) + 12 * up, float(beats)))
            length += float(beats)
        assert abs(length - 4) < 1e-9, f"bar {bar + 1} is {length} beats: {text}"
        at += 4
    return out


def tones(chord, low, high):
    """The chord's notes between two midi notes, lowest first."""
    names = CHORDS[chord][1].split()
    return sorted(
        n for name in names for o in range(0, 8) if low <= (n := midi(f"{name}{o}")) <= high
    )


def root(chord, low):
    """Its root at or over a midi note."""
    note = midi(CHORDS[chord][0] + "0")
    while note < low:
        note += 12
    return note


def near(chord, target, low, high):
    return min(tones(chord, low, high), key=lambda n: (abs(n - target), n))


class Orchestra:
    def __init__(self, at):
        at = Path(at)
        strings, brass, winds = at / "Strings", at / "Brass", at / "Woodwinds"
        drums, old = at / "Percussion", at / "VSCO 1 Percussion"
        note = r"_(?P<note>[A-G]#?\d)_"
        hard = note + r"v(?P<layer>\d)"
        self.violins = Players(strings / "Violin Section/susVib", hard, 1)
        self.violins_short = Players(strings / "Violin Section/Spic", hard, 1, held=False)
        self.violins_trem = Players(strings / "Violin Section/Trem", hard, 1, trim=-3)
        self.violins_pizz = Players(strings / "Violin Section/Pizz", hard, 1, held=False)
        self.violas = Players(strings / "Viola Section/susvib", hard, 1)
        self.violas_short = Players(strings / "Viola Section/spic", hard, 1, held=False)
        self.violas_trem = Players(strings / "Viola Section/trem", hard, 1, trim=-3)
        self.cellos = Players(strings / "Cello Section/susvib", hard, 1, trim=1)
        self.cellos_short = Players(strings / "Cello Section/spic", hard, 1, held=False, trim=1)
        self.cellos_pizz = Players(strings / "Cello Section/pizzT", hard, 1, held=False)
        self.cellos_trem = Players(strings / "Cello Section/trem", hard, 1, trim=-2)
        self.basses = Players(strings / "Solo Contrabass/SusVib", hard, 1, trim=2)
        self.basses_short = Players(strings / "Solo Contrabass/Spic", hard, 1, held=False, trim=1)
        self.basses_pizz = Players(strings / "Solo Contrabass/Pizz", hard, 1, held=False)
        solo = r"_(?P<note>[A-G]#?\d)_(?P<layer>[pf])\."
        self.violin = Players(strings / "Solo Violin/Arco Vib", solo, 0, trim=1)
        self.harp = Players(strings / "Harp", note, 0, held=False, trim=-1)
        self.horns = Players(brass / "F Horn/sus", hard, 1, trim=1)
        self.horns_short = Players(brass / "F Horn/stac", hard, 1, held=False, trim=1)
        self.trumpets = Players(brass / "Trumpet/sus", hard, 1, trim=-1)
        self.trumpets_short = Players(brass / "Trumpet/stac", hard, 1, held=False, trim=-1)
        self.trombones = Players(brass / "Tenor Trombone/sus", hard, 1, trim=1)
        self.trombones_short = Players(brass / "Tenor Trombone/stac", hard, 1, held=False, trim=1)
        self.tuba = Players(brass / "Tuba/sus", hard, 1, trim=1)
        self.tuba_short = Players(brass / "Tuba/stac", hard, 1, held=False, trim=1)
        self.clarinet = Players(winds / "Clarinet/susLong", hard, 1, trim=-2)
        self.flute = Players(winds / "Flute/susvib", hard, 1, trim=-3)
        self.piano = Players(
            at / "Keys/Upright Piano",
            r"dyn(?P<layer>\d)_rr1_(?P<note>\d+)",
            held=False,
            notes=lambda index: 21 + 2 * int(index),
        )
        self.bells = Players(drums, r"^TB_hit_(?P<note>[A-G]\d)_", held=False, trim=-4)
        # Measured: each head's principal tone.
        heads = {"1": 41.6, "2": 47.2, "3": 49.6, "4": 52.4, "5": 54.5}
        self.timpani = Players(
            drums / "Timpani",
            r"Timpani(?P<note>\d)_Hit_v(?P<layer>\d)",
            held=False,
            trim=1,
            notes=heads.get,
        )
        self.timpani_roll = Players(
            drums / "Timpani/Rolls",
            r"Timpani(?P<note>\d)_Roll_v(?P<layer>[35])",
            trim=1,
            notes=heads.get,
        )

        def files(folder, *patterns):
            groups = [sorted(folder.glob(pattern)) for pattern in patterns]
            assert all(groups), f"{folder}: {patterns}"
            return groups

        giant = old / "drums/other/ethnic/giant"
        self.great = Kit(
            files(giant / "mallet", "*_pp_*.wav", "*_mf_*.wav", "*_f_*.wav", "*_ff_*.wav"), 2
        )
        self.sticks = Kit(
            files(
                giant / "sticks",
                "*_pp*_*.wav",
                "*_mp_*.wav",
                "*_mf_*.wav",
                "*_f_*.wav",
                "*_fff_*.wav",
            )
        )
        self.bass_drum = Kit(files(drums, *[f"BDrumNewhit_v{n}_*.wav" for n in (1, 3, 5, 6, 7)]), 3)
        low = old / "drums/tenor/tenor_lower"
        self.tenors = Kit(
            files(
                low,
                "tenor_pp_*.wav",
                "tenor_mf_*.wav",
                "tenor_f_*.wav",
                "tenor_ff_*.wav",
                "tenor_fff_*.wav",
            ),
            -3,
        )
        march = old / "drums/snare/drum3_marching"
        self.snare = Kit(
            files(march, "snare3_ppp_*.wav", "snare3_pp_*.wav", "snare3_p_*.wav", "snare3_f_*.wav"),
            -9,
        )
        self.sticks_click = Kit(files(march, "snare3_click_*.wav"), -14)
        self.crash = Kit(
            files(
                drums, "cymbal-crash1_mp_*.wav", "cymbal-crash1_mf_*.wav", "cymbal-crash1_ff_*.wav"
            ),
            -7,
        )
        self.swell = Kit(
            files(drums, "susCymb1-cresc-Short*.wav", "susCymb1-cresc-Median*.wav"), -9
        )
        self.long_swell = Kit(files(drums, "susCymb1-cresc-Long*.wav"), -9)
        self.gong = Kit(
            files(drums, "gongHit_p.wav", "gongHit_mf.wav", "gongHit_f.wav", "gongHit_fff.wav"), -3
        )
        self.rub = Kit(files(drums, "bassdrum_rub*.wav"), -8)
        self.bowed = Kit(files(drums, "susCymb1-bow-*.wav"), -14)
        self.anvil = Kit(files(drums, "Anvil_Hit1_v2*.wav", "Anvil_Hit1_v3*.wav"), -14)


def sing(mix, seat, players, notes, arc, start=0.0, level=0.0, desks=2, tied=True):
    """A melody: connected, each long note swelling, the whole following `arc` (beat to dynamics)."""
    beats, loud = zip(*arc, strict=True)
    ends = None
    for at, note, length in notes:
        d = float(np.interp(at, beats, loud))
        after = float(np.interp(at + length, beats, loud))
        lift = 0.05 if at % 4 == 0 else 0.0
        middle = (d + after) / 2 + (0.09 if length >= 2 else 0.03)
        swell = (min(1, d + lift), min(1, middle), max(0, after - 0.04))
        joined = tied and ends is not None and abs(ends - at) < 0.01
        mix.hold(
            seat, players, note, start + at, length, swell, tied=joined, desks=desks, level=level
        )
        ends = at + length


def pad(mix, seat, players, chords, target, low, high, dynamics, start=0.0, level=0.0, desks=2):
    """One line of a section through the chords by the nearest steps, a common tone held over."""
    line, last = [], target
    for bar, chord in enumerate(chords):
        note = near(chord, last if abs(last - target) < 5 else target, low, high)
        if line and line[-1][1] == note and line[-1][2] < 3 * BAR:
            line[-1][2] += BAR
        else:
            line.append([bar * BAR, note, BAR])
        last = note
    for at, note, length in line:
        a, c = dynamics(at / BAR), dynamics((at + length) / BAR)
        b = max(a, c) + 0.05
        mix.hold(
            seat,
            players,
            note,
            start + at,
            length,
            (a, b, c),
            tied=at > 0,
            desks=desks,
            level=level,
        )


def roots(mix, seat, players, chords, low, dynamics, start=0.0, level=0.0, desks=1):
    for bar, chord in enumerate(chords):
        d = dynamics(bar)
        mix.hold(
            seat,
            players,
            root(chord, low),
            start + bar * BAR,
            BAR,
            (d, d + 0.05, d),
            desks=desks,
            level=level,
        )


def arch(low, high, bars=8):
    """Dynamics by the bar: up to `high` near the end of each `bars`, and back."""
    return lambda bar: low + (high - low) * float(np.sin(np.pi * ((bar % bars) / bars) ** 1.3))


def voyage(o, seed=11):
    """Before the strike: she steams on under the stars. Harp and piano, a violin, then the winds."""
    mix = Mix(BARS * BAR, TEMPO, loop=True, seed=seed)
    for bar, chord in enumerate(HARMONY):
        notes = [root(chord, midi("D2")), *tones(chord, midi("A2"), midi("F4"))]
        order = [0, 2, 3, 4, 5, 4, 3, 2] if len(notes) > 5 else [0, 1, 2, 3, 4, 3, 2, 1]
        for step, n in enumerate(order):
            hard = 0.52 if step == 0 else 0.34 + 0.05 * np.sin(step)
            mix.strike(
                "harp", o.harp, notes[min(n, len(notes) - 1)], bar * BAR + step / 2, hard, desks=1
            )
        if bar % 2 == 0:
            for n in (root(chord, midi("D2")), near(chord, midi("A4"), midi("F4"), midi("D5"))):
                mix.strike("piano", o.piano, n, bar * BAR, 0.38, desks=1, level=-3)
        if bar % 4 == 3:
            top = tones(chord, midi("E5"), midi("E6"))[:3]
            for step, n in enumerate(top):
                mix.strike("harp", o.harp, n, bar * BAR + 2 + step / 2, 0.36, desks=1)
    soft = arch(0.16, 0.34)
    pad(mix, "cellos", o.cellos, HARMONY, midi("A2"), midi("F2"), midi("D3"), soft)
    pad(mix, "violas", o.violas, HARMONY, midi("F3"), midi("C3"), midi("A3"), soft, level=-2)
    pad(mix, "seconds", o.violins, HARMONY, midi("D4"), midi("A3"), midi("F4"), soft, level=-3)
    roots(mix, "basses", o.basses, HARMONY, midi("E1"), lambda bar: 0.28, level=-2)
    theme = tune(THEME)
    sing(
        mix,
        "solo",
        o.violin,
        raised(phrase(theme, 0, 8), 12),
        [(0, 0.42), (20, 0.62), (32, 0.40)],
        desks=1,
        level=-1,
    )
    sing(
        mix,
        "clarinet",
        o.clarinet,
        phrase(theme, 8, 16),
        [(32, 0.45), (48, 0.66), (64, 0.4)],
        desks=1,
    )
    sing(
        mix,
        "flute",
        o.flute,
        raised(phrase(theme, 16, 24), 12),
        [(64, 0.5), (84, 0.72), (96, 0.5)],
        desks=1,
    )
    sing(
        mix,
        "violins",
        o.violins,
        phrase(theme, 16, 24),
        [(64, 0.36), (84, 0.55), (96, 0.36)],
        level=-3,
    )
    sing(
        mix,
        "solo",
        o.violin,
        raised(phrase(theme, 24, 32), 12),
        [(96, 0.5), (116, 0.7), (128, 0.4)],
        desks=1,
        level=-1,
    )
    sing(
        mix,
        "clarinet",
        o.clarinet,
        raised(phrase(theme, 24, 32), -12),
        [(96, 0.4), (116, 0.55), (128, 0.35)],
        desks=1,
        level=-3,
    )
    return mix


def dread(o, seed=12):
    """After the strike: the deep under her. A harp keeps the time, her theme goes from desk to desk."""
    mix = Mix(BARS * BAR, TEMPO, loop=True, seed=seed)
    roots(mix, "basses", o.basses, HARMONY, midi("E1"), arch(0.32, 0.52), desks=2, level=-2)
    pad(
        mix,
        "cellos",
        o.cellos,
        HARMONY,
        midi("F2"),
        midi("E2"),
        midi("Bb2"),
        arch(0.26, 0.46),
        level=-3,
    )
    pad(
        mix,
        "violas",
        o.violas,
        HARMONY,
        midi("D3"),
        midi("C3"),
        midi("G3"),
        arch(0.20, 0.44, 4),
        level=-3,
    )
    pad(
        mix,
        "seconds",
        o.violins,
        HARMONY,
        midi("A3"),
        midi("G3"),
        midi("D4"),
        arch(0.14, 0.40, 8),
        level=-4,
    )
    pad(
        mix,
        "violins",
        o.violins_trem,
        HARMONY,
        midi("D5"),
        midi("A4"),
        midi("F5"),
        arch(0.04, 0.34, 8),
        level=-9,
    )
    for bar, chord in enumerate(HARMONY):
        # A broken chord in eighths, its top note late in the bar: it never settles.
        rungs = [root(chord, midi("D2")), *tones(chord, midi("A2"), midi("D4"))]
        for step, rung in enumerate((0, 2, 1, 3, 2, 4, 3, 1)):
            hard = (0.56 if step == 0 else 0.42) + (0.06 if bar % 8 > 4 else 0.0)
            mix.strike(
                "harp",
                o.harp,
                rungs[min(rung, len(rungs) - 1)],
                bar * BAR + step / 2,
                hard,
                desks=1,
                level=1,
            )
        if bar % 2 == 0:
            mix.strike(
                "piano", o.piano, root(chord, midi("D1")), bar * BAR, 0.46, desks=1, level=-1
            )
    theme = tune(THEME)
    for first, last, seat, players, up, loud, desks in (
        (0, 8, "cellos", o.cellos, -12, 0.62, 2),
        (8, 16, "clarinet", o.clarinet, 0, 0.60, 1),
        (16, 24, "horns", o.horns, -12, 0.56, 2),
        (24, 32, "violas", o.violas, 0, 0.62, 2),
        (24, 32, "cellos", o.cellos, -12, 0.60, 2),
    ):
        notes = [(b, n + up, d) for b, n, d in theme if first * 4 <= b < last * 4]
        a, b = first * 4, last * 4
        arc = [(a, loud - 0.10), (a + 20, loud + 0.04), (b, loud - 0.18)]
        sing(mix, seat, players, notes, arc, desks=desks, level=1)
    # A cry at the top of the strings, a half step over the harmony and falling into it.
    for bar, high, settles in ((6, "Bb5", "A5"), (22, "Bb5", "G5"), (29, "F6", "E6")):
        mix.hold("violins", o.violins, midi(high), bar * BAR, 3, (0.05, 0.34, 0.28), level=-7)
        mix.hold(
            "violins",
            o.violins,
            midi(settles),
            bar * BAR + 3,
            5,
            (0.28, 0.2, 0.02),
            tied=True,
            level=-7,
        )
    for bar in range(BARS):
        # Her heart: two dull strokes, further apart than a man's.
        mix.hit("drums", o.bass_drum, bar * BAR, 0.44 + 0.1 * (bar % 4 == 0), pitch=0.82)
        mix.hit("drums", o.bass_drum, bar * BAR + 0.75, 0.30, pitch=0.82)
    for bar in (0, 16):
        mix.hit("metal", o.gong, bar * BAR, 0.35, pitch=1.03, level=-5)
    for bar, name in ((8, "A3"), (24, "D4")):
        mix.strike("metal", o.bells, midi(name), bar * BAR, 0.30, desks=1, level=-8)
    for bar in (11, 27):
        mix.hit("metal", o.rub, bar * BAR + 1, 0.5, pitch=0.566, level=-6)
    for bar in (7, 15, 23, 31):
        mix.hold(
            "timpani",
            o.timpani_roll,
            midi("A2"),
            bar * BAR,
            4,
            (0.04, 0.22, 0.42),
            desks=1,
            level=-2,
        )
    return mix


# Accents in eighths: three, three and two, turned over in the fourth bar.
LILT = [1.0, 0.45, 0.5, 0.9, 0.45, 0.5, 0.85, 0.5]
TURN = [1.0, 0.5, 0.8, 0.5, 0.9, 0.55, 0.85, 0.75]


def figure(chord, low):
    """Eight eighths on a chord: its root, its neighbours, and home."""
    tonic = root(chord, low)
    third = next(n for n in tones(chord, tonic + 1, tonic + 12) if n > tonic + 2)
    fifth = next((n for n in tones(chord, tonic + 5, tonic + 9)), tonic + 7)
    return [tonic, tonic, third, tonic, tonic, fifth, tonic, third]


def pulse(o, seed=13):
    """She is going: cellos bounce the harmony in eighths, drums under them, a clock over them."""
    mix = Mix(BARS * BAR, TEMPO, loop=True, seed=seed)
    for bar, chord in enumerate(HARMONY):
        beat = bar * BAR
        accents = TURN if bar % 4 == 3 else LILT
        grow = 0.10 * ((bar % 8) / 7)
        for step, (note, accent) in enumerate(zip(figure(chord, midi("C2")), accents, strict=True)):
            hard = min(1, 0.30 + 0.42 * accent + grow)
            mix.strike("cellos", o.cellos_short, note, beat + step / 2, hard)
            if accent > 0.8:
                mix.strike("basses", o.basses_short, root(chord, midi("E1")), beat + step / 2, hard)
        for step in (1, 3, 5, 7):
            tone = near(chord, midi("A3"), midi("E3"), midi("D4"))
            mix.strike("violas", o.violas_short, tone, beat + step / 2, 0.38 + grow, level=-2)
        mix.strike(
            "timpani",
            o.timpani,
            root(chord, midi("D2")) if chord in ("Dm", "A", "F", "D") else midi("D2"),
            beat,
            0.62 + grow,
            desks=1,
        )
        mix.hit("drums", o.great, beat, 0.62 + grow, pitch=0.72)
        mix.hit("drums", o.great, beat + 1.5, 0.42 + grow, pitch=0.72)
        mix.hit("drums", o.great, beat + 3, 0.52 + grow, pitch=0.72)
        if bar % 2:
            mix.hit("drums", o.sticks, beat + 3.5, 0.40, pitch=0.85)
            mix.hit("drums", o.sticks, beat + 3.75, 0.48, pitch=0.85)
        for step in range(8):
            mix.hit("metal", o.sticks_click, beat + step / 2, 0.5 if step % 2 else 0.35, pitch=1.0)
        if bar % 8 == 7:
            for step in range(8):
                mix.hit("drums", o.great, beat + 2 + step / 4, 0.36 + 0.05 * step, pitch=0.80)
            mix.hit("metal", o.swell, beat + 4, 0.5, ends_at=True)
    roots(mix, "tuba", o.tuba, HARMONY, midi("A1"), arch(0.2, 0.42), level=-2)
    # Trombones lean on every fourth bar.
    for bar in range(3, BARS, 4):
        chord = HARMONY[bar]
        for n in tones(chord, midi("A2"), midi("A3"))[:3]:
            mix.hold("trombones", o.trombones, n, bar * BAR, 4, (0.10, 0.34, 0.60), level=-3)
    return mix


def drive(o, seed=14):
    """The brawl: violins and violas in sixteenths, brass struck across the beat, drums run on."""
    mix = Mix(BARS * BAR, TEMPO, loop=True, seed=seed)
    for bar, chord in enumerate(HARMONY):
        beat = bar * BAR
        grow = 0.12 * ((bar % 8) / 7)
        first = near(chord, midi("D4"), midi("A3"), midi("F4"))
        ladder = tones(chord, first, first + 16)
        turn = [0, 1, 2, 1, 0, 1, 2, 3, 0, 1, 2, 1, 3, 2, 1, 2]
        for step, n in enumerate(turn):
            accent = 1.0 if step in (0, 6, 12) else 0.55
            hard = min(1, 0.30 + 0.36 * accent + grow)
            note = ladder[min(n, len(ladder) - 1)]
            mix.strike("violins", o.violins_short, note + 12, beat + step / 4, hard, level=-1)
            mix.strike("violas", o.violas_short, note, beat + step / 4, hard, level=-1)
            if step % 2 == 0:
                low = root(chord, midi("C2"))
                mix.strike("cellos", o.cellos_short, low, beat + step / 4, hard)
                mix.strike("basses", o.basses_short, root(chord, midi("E1")), beat + step / 4, hard)
        stabs = (0, 1.5, 3) if bar % 4 != 3 else (0, 1, 2, 3, 3.5)
        for at in stabs:
            hard = 0.72 + grow if at == 0 else 0.60 + grow
            for n in tones(chord, midi("A2"), midi("A3"))[:3]:
                mix.strike("trombones", o.trombones_short, n, beat + at, hard, rings=0.6)
            for n in tones(chord, midi("D3"), midi("D4"))[-3:]:
                mix.strike("horns", o.horns_short, n, beat + at, hard, rings=0.7)
            mix.strike(
                "tuba", o.tuba_short, root(chord, midi("A1")), beat + at, hard, desks=1, rings=0.6
            )
            mix.hit("drums", o.great, beat + at, 0.78 + grow, pitch=0.66)
        for step in range(16):
            accent = {0: 0.85, 3: 0.6, 6: 0.8, 10: 0.6, 12: 0.8}.get(step, 0.30)
            mix.hit("drums", o.tenors, beat + step / 4, accent + 0.6 * grow)
        for at, hard in ((1, 0.72), (3, 0.78)):
            mix.hit("drums", o.snare, beat + at, hard)
        if bar % 4 == 3:
            for step in range(8):
                mix.hit("drums", o.snare, beat + 2 + step / 4, 0.25 + 0.08 * step)
                mix.hit("drums", o.sticks, beat + 2 + step / 4, 0.4 + 0.06 * step)
            mix.hit("metal", o.swell, beat + 4, 0.9, ends_at=True)
        if bar % 8 == 0:
            mix.hit("metal", o.crash, beat, 0.8)
        if bar % 8 == 4:
            mix.hit("metal", o.crash, beat, 0.4)
    return mix


def last(o, seed=15):
    """The last ones aboard: her theme entire, horns and trombones, then trumpets over the violins."""
    mix = Mix(BARS * BAR, TEMPO, loop=True, seed=seed)
    theme = tune(THEME)
    first = [(0, 0.80), (24, 0.95), (32, 0.82), (56, 1.0), (64, 0.88)]
    sing(mix, "horns", o.horns, phrase(theme, 0, 16), first, desks=3, level=2)
    sing(mix, "trombones", o.trombones, raised(phrase(theme, 0, 16), -12), first, level=0)
    second = [(64, 0.86), (88, 1.0), (96, 0.88), (120, 1.0), (128, 0.95)]
    sing(mix, "trumpets", o.trumpets, phrase(theme, 16, 32), second, level=0)
    sing(mix, "horns", o.horns, raised(phrase(theme, 16, 32), -12), second, desks=3, level=2)
    sing(mix, "violins", o.violins, raised(phrase(theme, 16, 32), 12), second, level=2)
    sing(mix, "seconds", o.violins, phrase(theme, 16, 32), second, level=1)
    high = arch(0.55, 0.85)
    pad(
        mix,
        "violins",
        o.violins_trem,
        HARMONY[:16],
        midi("A5"),
        midi("F5"),
        midi("D6"),
        high,
        level=-3,
    )
    pad(
        mix,
        "seconds",
        o.violins_trem,
        HARMONY[:16],
        midi("D5"),
        midi("A4"),
        midi("F5"),
        high,
        level=-3,
    )
    pad(mix, "violas", o.violas, HARMONY, midi("F3"), midi("D3"), midi("A3"), arch(0.6, 0.85))
    pad(mix, "cellos", o.cellos, HARMONY, midi("D3"), midi("A2"), midi("F3"), arch(0.6, 0.85))
    roots(mix, "tuba", o.tuba, HARMONY, midi("A1"), arch(0.62, 0.88))
    roots(mix, "basses", o.basses, HARMONY, midi("E1"), arch(0.6, 0.85), desks=2)
    for bar, chord in enumerate(HARMONY):
        beat = bar * BAR
        for at, hard in ((0, 1.0), (2, 0.72), (3, 0.8), (3.5, 0.66)):
            mix.hit("drums", o.great, beat + at, hard, pitch=0.6)
        mix.hit("drums", o.bass_drum, beat, 0.95)
        note = midi("A2") if chord in ("A", "Asus", "F", "Edim") else midi("D2")
        mix.strike("timpani", o.timpani, note, beat, 0.9, desks=1)
        mix.strike("timpani", o.timpani, midi("A2"), beat + 3, 0.7, desks=1)
        mix.strike("timpani", o.timpani, midi("D3"), beat + 3.5, 0.75, desks=1)
        if bar % 4 == 0:
            mix.hit("metal", o.crash, beat, 1.0 if bar % 8 == 0 else 0.7)
        if bar % 8 == 7:
            mix.hold("timpani", o.timpani_roll, midi("A2"), beat, 4, (0.3, 0.7, 1.0), desks=1)
            mix.hit("metal", o.swell, beat + 4, 1.0, ends_at=True)
        if bar % 2 == 0:
            mix.strike(
                "metal",
                o.bells,
                midi("D4") if chord != "A" else midi("A3"),
                beat,
                0.6,
                desks=1,
                level=-6,
            )
    return mix


LAYERS = {"voyage": voyage, "dread": dread, "pulse": pulse, "drive": drive, "last": last}


def menu(o, seed=21):
    """The menu: a harp and one violin alone, then all of them, then the sea again; it loops."""
    tempo = 76
    chords = HARMONY[:16] + HARMONY[16:32]
    bars = len(chords) + 4
    chords = ["Dm", "Dm"] + chords + ["Dm", "Dm"]
    mix = Mix(bars * BAR, tempo, loop=True, seed=seed)
    start = 2 * BAR

    def swell(bar):
        """Its dynamics, whole: a hush, a first rise, all of it from the seventeenth bar, a hush."""
        return float(
            np.interp(
                bar,
                [0, 2, 10, 17, 18, 26, 30, 33, 36],
                [0.18, 0.2, 0.32, 0.5, 0.66, 0.92, 0.9, 0.42, 0.16],
            )
        )

    for bar, chord in enumerate(chords):
        full = 18 <= bar < 34
        notes = [root(chord, midi("D2")), *tones(chord, midi("A2"), midi("A4"))]
        order = [0, 2, 3, 4, 5, 4, 3, 4] if len(notes) > 5 else [0, 1, 2, 3, 4, 3, 2, 3]
        for step, n in enumerate(order):
            hard = (0.55 if step == 0 else 0.38) + (0.15 if full else 0)
            mix.strike(
                "harp", o.harp, notes[min(n, len(notes) - 1)], bar * BAR + step / 2, hard, desks=1
            )
        if bar < 18 or bar >= 34:
            for name in (root(chord, midi("D2")), near(chord, midi("A3"), midi("E3"), midi("D4"))):
                mix.strike("piano", o.piano, name, bar * BAR, 0.42, desks=1, level=-2)
    pad(mix, "cellos", o.cellos, chords, midi("A2"), midi("F2"), midi("E3"), swell)
    pad(mix, "violas", o.violas, chords, midi("F3"), midi("C3"), midi("A3"), swell, level=-1)
    pad(mix, "seconds", o.violins, chords, midi("D4"), midi("A3"), midi("F4"), swell, level=-2)
    roots(mix, "basses", o.basses, chords, midi("E1"), swell)
    theme = tune(THEME)
    sing(
        mix,
        "solo",
        o.violin,
        raised(phrase(theme, 0, 8), 12),
        [(0, 0.46), (22, 0.66), (32, 0.44)],
        start,
        desks=1,
    )
    sing(
        mix,
        "clarinet",
        o.clarinet,
        phrase(theme, 8, 16),
        [(32, 0.45), (52, 0.62), (64, 0.5)],
        start,
        desks=1,
    )
    sing(
        mix,
        "horns",
        o.horns,
        raised(phrase(theme, 8, 16), -12),
        [(32, 0.30), (52, 0.55), (64, 0.62)],
        start,
        desks=2,
    )
    arc = [(64, 0.74), (88, 0.96), (96, 0.84), (120, 1.0), (128, 0.6)]
    sing(mix, "violins", o.violins, raised(phrase(theme, 16, 32), 12), arc, start, level=2)
    sing(mix, "seconds", o.violins, phrase(theme, 16, 32), arc, start)
    sing(mix, "horns", o.horns, raised(phrase(theme, 16, 32), -12), arc, start, desks=3, level=1)
    sing(mix, "trumpets", o.trumpets, phrase(theme, 24, 32), arc, start, level=-3)
    sing(mix, "flute", o.flute, raised(phrase(theme, 16, 24), 12), arc, start, desks=1, level=-2)
    for bar in range(18, 34):
        chord, d = chords[bar], swell(bar)
        for n in tones(chord, midi("A2"), midi("A3"))[:3]:
            mix.hold(
                "trombones", o.trombones, n, bar * BAR, 4, (d - 0.25, d - 0.1, d - 0.25), level=-2
            )
        mix.hold(
            "tuba",
            o.tuba,
            root(chord, midi("A1")),
            bar * BAR,
            4,
            (d - 0.2, d - 0.1, d - 0.2),
            desks=1,
        )
        mix.strike(
            "timpani",
            o.timpani,
            midi("A2") if chord in ("A", "Asus", "F") else midi("D2"),
            bar * BAR,
            d - 0.1,
            desks=1,
        )
        mix.hit("drums", o.bass_drum, bar * BAR, d - 0.15)
    for bar, hard in ((18, 0.9), (26, 1.0)):
        mix.hold("timpani", o.timpani_roll, midi("A2"), bar * BAR - 4, 4, (0.1, 0.4, 0.8), desks=1)
        mix.hit("metal", o.long_swell, bar * BAR, hard - 0.2, ends_at=True)
        mix.hit("metal", o.crash, bar * BAR, hard)
        mix.hit("metal", o.gong, bar * BAR, 0.4, pitch=1.03, level=-4)
    for bar, name in ((0, "D4"), (1, "A3"), (35, "D4")):
        mix.strike("metal", o.bells, midi(name), bar * BAR, 0.4, desks=1, level=-5)
    # Bars 33 and 34: the theme's first words again, one violin, going away.
    sing(
        mix,
        "solo",
        o.violin,
        tune("D5 1.5 E5 .5 F5 2 | A5 4"),
        [(0, 0.5), (8, 0.24)],
        34 * BAR,
        desks=1,
    )
    return mix


def struck(o, seed=31):
    """The ice: everything low at once, and what it leaves ringing."""
    mix = Mix(12, TEMPO, loop=False, seed=seed)
    mix.hit("metal", o.swell, 1.0, 0.8, ends_at=True)
    at = 1.0
    for name in ("D2", "Eb2", "A2"):
        mix.hold("trombones", o.trombones, midi(name), at, 6, (1.0, 0.55, 0.12), desks=3)
    for name in ("D3", "Ab3", "Eb3"):
        mix.hold("horns", o.horns, midi(name), at, 5, (1.0, 0.5, 0.1), desks=2)
    mix.hold("tuba", o.tuba, midi("D2"), at, 7, (1.0, 0.7, 0.2), desks=2)
    for name in ("D2", "Eb2"):
        mix.hold("cellos", o.cellos_trem, midi(name), at, 8, (1.0, 0.6, 0.1))
    mix.hold("basses", o.basses, midi("D1") + 12, at, 8, (1.0, 0.7, 0.2))
    for name in ("D5", "Eb5", "A5", "Bb5"):
        mix.hold("violins", o.violins_trem, midi(name), at, 6, (0.9, 0.5, 0.05), level=-4)
    for name in ("D1", "Eb1", "A1", "D2"):
        mix.strike("piano", o.piano, midi(name), at, 1.0, desks=1, level=2)
    for kit, hard, pitch in (
        (o.great, 1.0, 0.5),
        (o.bass_drum, 1.0, 0.8),
        (o.gong, 1.0, 0.97),
        (o.crash, 0.8, 0.8),
    ):
        mix.hit("drums", kit, at, hard, pitch=pitch)
    mix.strike("timpani", o.timpani, midi("D2"), at, 1.0, desks=1)
    mix.hold("timpani", o.timpani_roll, midi("D2"), at + 0.1, 7, (0.7, 0.4, 0.05), desks=1)
    for beat, hard in ((5, 0.6), (5.75, 0.45), (8, 0.45), (8.75, 0.32)):
        mix.hit("drums", o.bass_drum, beat, hard, pitch=0.8)
    return mix


def two_left(o, seed=32):
    """Two left: the call, by every horn she has, over a roll."""
    mix = Mix(10, TEMPO, loop=False, seed=seed)
    mix.hit("metal", o.swell, 2.0, 1.0, ends_at=True)
    mix.hold("timpani", o.timpani_roll, midi("D2"), 0, 2, (0.2, 0.6, 1.0), desks=1)
    call = tune("D4 1.5 E4 .5 F4 2 | A4 4")
    arc = [(0, 0.95), (4, 1.0), (8, 0.7)]
    sing(mix, "horns", o.horns, call, arc, 2.0, desks=3, level=3)
    sing(mix, "trombones", o.trombones, [(b, n - 12, d) for b, n, d in call], arc, 2.0, level=1)
    sing(mix, "trumpets", o.trumpets, call, arc, 2.0, level=-3)
    for beat, hard in ((2, 1.0), (3.5, 0.8), (4, 0.9), (6, 1.0), (7.5, 0.7), (8, 0.8)):
        mix.hit("drums", o.great, beat, hard, pitch=0.6)
    for beat in (2, 6):
        mix.hit("drums", o.bass_drum, beat, 1.0)
        mix.strike("timpani", o.timpani, midi("D2"), beat, 1.0, desks=1)
        mix.hold("tuba", o.tuba, midi("D2"), beat, 4, (0.95, 0.8, 0.5))
        mix.hold("basses", o.basses, midi("D2"), beat, 4, (0.95, 0.8, 0.5))
    mix.hit("metal", o.crash, 2.0, 1.0)
    return mix


def won(o, seed=33):
    """The last one dry: her theme come out into the major, and one great chord."""
    mix = Mix(30, TEMPO, loop=False, seed=seed)
    chords = ["D", "D", "G", "A7", "D", "D"]
    notes = tune(
        "D4 1.5 E4 .5 F#4 2 | A4 3 A4 1 | B4 1.5 A4 .5 G4 1 B4 1 | A4 2 C#5 2 | D5 8".replace(
            "D5 8", "D5 4 | D5 4"
        )
    )
    notes = notes[:-2] + [(notes[-2][0], notes[-2][1], 7.0)]
    arc = [(0, 0.82), (12, 0.95), (16, 1.0), (24, 0.75)]
    mix.hit("metal", o.swell, 1.0, 0.9, ends_at=True)
    mix.hold("timpani", o.timpani_roll, midi("A2"), 0, 1, (0.3, 0.6, 0.9), desks=1)
    at = 1.0
    sing(mix, "trumpets", o.trumpets, notes, arc, at, level=0)
    sing(mix, "horns", o.horns, [(b, n - 12, d) for b, n, d in notes], arc, at, desks=3, level=2)
    sing(mix, "violins", o.violins, [(b, n + 12, d) for b, n, d in notes], arc, at, level=2)
    sing(mix, "seconds", o.violins, notes, arc, at)
    loud = lambda bar: 0.72 + 0.04 * bar  # noqa: E731
    pad(mix, "cellos", o.cellos, chords, midi("A2"), midi("F2"), midi("D3"), loud, at)
    pad(mix, "violas", o.violas, chords, midi("F3"), midi("D3"), midi("B3"), loud, at)
    for bar, chord in enumerate(chords):
        beat = at + bar * BAR
        for n in tones(chord, midi("A2"), midi("A3"))[:3]:
            mix.hold(
                "trombones", o.trombones, n, beat, 4 if bar < 5 else 3, (0.7, 0.75, 0.6), level=-1
            )
        mix.hold(
            "tuba", o.tuba, root(chord, midi("A1")), beat, 4 if bar < 5 else 3, (0.75, 0.8, 0.6)
        )
        mix.hold(
            "basses", o.basses, root(chord, midi("E1")), beat, 4 if bar < 5 else 3, (0.75, 0.8, 0.6)
        )
        if bar < 5:
            mix.strike(
                "timpani",
                o.timpani,
                midi("A2") if chord == "A7" else midi("D2"),
                beat,
                0.95,
                desks=1,
            )
            mix.hit("drums", o.great, beat, 0.9, pitch=0.62)
            mix.hit("drums", o.bass_drum, beat, 0.9)
    for step in range(6):
        mix.hit("drums", o.snare, at + 14.5 + step / 4, 0.4 + 0.09 * step)
    mix.hold("timpani", o.timpani_roll, midi("D2"), at + 16, 7, (0.9, 0.6, 0.85), desks=1)
    for beat, hard in ((1, 0.8), (17, 1.0)):
        mix.hit("metal", o.crash, beat, hard)
    for n in ("D4", "A3"):
        mix.strike("metal", o.bells, midi(n), at + 16, 0.7, desks=1, level=-3)
    for step, n in enumerate(tones("D", midi("D3"), midi("D6"))):
        mix.strike("harp", o.harp, n, at + 15 + step / 10, 0.7, desks=1)
    return mix


def lost(o, seed=34):
    """Out: the hymn her band is said to have played, by a few strings, and her bell."""
    tempo = 66
    mix = Mix(34, tempo, loop=False, seed=seed)
    chords = ["D", "Bm", "D", "A", "D", "Bm", "A7", "D"]
    notes = tune(" | ".join([HYMN, HYMN_HOME]))
    arc = [(0, 0.44), (10, 0.58), (16, 0.44), (26, 0.62), (32, 0.28)]
    at = 1.0
    sing(mix, "solo", o.violin, [(b, n + 12, d) for b, n, d in notes], arc, at, desks=1)
    sing(mix, "seconds", o.violins, notes, [(b, v - 0.14) for b, v in arc], at, level=-3)
    quiet = lambda bar: float(np.interp(bar, [0, 3, 4, 7, 8], [0.28, 0.42, 0.32, 0.46, 0.18]))  # noqa: E731
    pad(mix, "violas", o.violas, chords, midi("F#3"), midi("D3"), midi("A3"), quiet, at, level=-1)
    pad(mix, "cellos", o.cellos, chords, midi("A2"), midi("F#2"), midi("D3"), quiet, at)
    roots(mix, "basses", o.basses, chords, midi("E1"), quiet, at)
    for beat, hard in ((0, 0.5), (17, 0.4), (33, 0.45)):
        mix.strike("metal", o.bells, midi("D4"), beat, hard, desks=1, level=-3)
    for beat, name in ((1, "D2"), (17, "D2"), (29, "D2")):
        mix.strike("harp", o.harp, midi(name), beat, 0.5, desks=1)
    return mix


def out(o, seed=35):
    """You are gone, the others are not: her theme's last bars, falling, low and alone."""
    mix = Mix(9, 76, loop=False, seed=seed)
    fall = tune("A4 1.5 G4 .5 F4 1 E4 1 | D4 4")
    arc = [(0, 0.66), (4, 0.5), (8, 0.15)]
    sing(mix, "cellos", o.cellos, [(b, n - 12, d) for b, n, d in fall], arc, 0.2, level=1)
    sing(mix, "clarinet", o.clarinet, fall, [(b, v - 0.12) for b, v in arc], 0.2, desks=1, level=-2)
    for name, level in (("D2", 0), ("A2", -3)):
        mix.hold("basses", o.basses, midi(name), 0.2, 7.5, (0.3, 0.42, 0.1), desks=1, level=level)
    mix.hold("violas", o.violas, midi("F3"), 0.2, 4, (0.15, 0.3, 0.25), level=-2)
    mix.hold("violas", o.violas, midi("D3"), 4.2, 4, (0.25, 0.25, 0.05), tied=True, level=-2)
    mix.strike("piano", o.piano, midi("D1"), 0.2, 0.5, desks=1)
    mix.hit("drums", o.bass_drum, 0.2, 0.5, pitch=0.8)
    mix.strike("metal", o.bells, midi("D4"), 4.2, 0.35, desks=1, level=-5)
    return mix


def paced(notes, seconds, up=0):
    """A melody at so many seconds a beat, for an act, whose beat is a second."""
    return [(b * seconds, n + up, d * seconds) for b, n, d in notes]


def film_card(o, seed=41):
    """Under the telegram: one low note, held, that loops."""
    mix = Mix(16, 60, loop=True, seed=seed)
    for at in (0, 8):
        mix.hold("basses", o.basses, midi("D2"), at, 8.2, (0.22, 0.34, 0.22), tied=True)
        mix.hold("cellos", o.cellos, midi("D2"), at + 4, 8.2, (0.10, 0.24, 0.10), tied=True)
    mix.hold("violins", o.violins, midi("A5"), 5, 8, (0.02, 0.14, 0.02), level=-10)
    return mix


def film_a(o, seed=42):
    """Stars, her bow, the crow's nest, the salon: alone, noble, cold, warm."""
    at = act("film_a")
    mix = Mix(at["end"], 60, loop=False, tail=3.0, seed=seed)
    nest, salon = at["nest"], at["salon"]
    mix.rides = [
        (0, 4),
        (7, 2),
        (8, 0),
        (nest - 0.4, 0),
        (nest + 1, 5),
        (salon - 0.2, 5),
        (salon, 9),
    ]
    # The stars: two notes at the top of the strings, a harp, one violin with the call.
    mix.hold("violins", o.violins, midi("A5"), 0, 9, (0.06, 0.24, 0.20), level=-6)
    mix.hold("seconds", o.violins, midi("D5"), 0.6, 8.4, (0.05, 0.22, 0.24), level=-5)
    for when, name in (
        (0.3, "D3"),
        (0.6, "A3"),
        (0.9, "D4"),
        (4.2, "D3"),
        (4.5, "A3"),
        (4.8, "F4"),
    ):
        mix.strike("harp", o.harp, midi(name), when, 0.40, desks=1)
    sing(
        mix,
        "solo",
        o.violin,
        paced(tune("D5 1.5 E5 .5 F5 2 | A5 4"), 0.86),
        [(0, 0.38), (4, 0.52), (8, 0.36)],
        1.4,
        desks=1,
    )
    mix.hold("basses", o.basses, midi("D2"), 4, at["bow"] - 4, (0.10, 0.30, 0.55))
    mix.hold(
        "timpani", o.timpani_roll, midi("A2"), at["bow"] - 2.2, 2.2, (0.05, 0.25, 0.7), desks=1
    )
    mix.hit("metal", o.swell, at["bow"], 0.7, ends_at=True)
    # Her bow: two bars of the theme by horns and strings.
    beat = SHOTS["bow"]["seconds"] / 8
    line = paced(tune("D4 1.5 E4 .5 F4 1 A4 1 | C5 3 A4 1"), beat)
    arc = [(0, 0.80), (3, 0.92), (6.4, 0.62)]
    sing(
        mix,
        "horns",
        o.horns,
        [(b, n - 12, d) for b, n, d in line],
        arc,
        at["bow"],
        desks=3,
        level=2,
    )
    sing(mix, "violins", o.violins, [(b, n + 12, d) for b, n, d in line], arc, at["bow"], level=2)
    sing(mix, "seconds", o.violins, line, arc, at["bow"], level=1)
    for bar, (low, chord) in enumerate((("D2", "D3 F3 A3"), ("F2", "C3 F3 A3"))):
        when = at["bow"] + bar * 4 * beat
        mix.hold("basses", o.basses, midi(low), when, 4 * beat, (0.7, 0.75, 0.5))
        mix.hold("tuba", o.tuba, midi(low), when, 4 * beat, (0.6, 0.65, 0.4), desks=1)
        for name in chord.split():
            mix.hold("cellos", o.cellos, midi(name), when, 4 * beat, (0.6, 0.7, 0.45), level=-2)
            mix.hold(
                "trombones", o.trombones, midi(name), when, 4 * beat, (0.45, 0.55, 0.3), level=-4
            )
        mix.strike("timpani", o.timpani, midi(low), when, 0.75, desks=1)
        mix.hit("drums", o.bass_drum, when, 0.7)
    mix.hit("metal", o.crash, at["bow"], 0.6)
    # The salon: the same theme as a waltz, by a violin, a clarinet and a piano.
    step = SHOTS["salon"]["seconds"] / 12
    waltz = [(0, "A4", 2), (2, "Bb4", 1), (3, "C5", 3), (6, "D5", 2), (8, "C5", 1), (9, "A4", 3)]
    waltz = [(b * step, midi(n), d * step) for b, n, d in waltz]
    sing(
        mix, "solo", o.violin, waltz, [(0, 0.5), (3, 0.6), (5, 0.4)], at["salon"], desks=1, level=-1
    )
    sing(
        mix,
        "clarinet",
        o.clarinet,
        [(b, n - 9 if n % 12 != 10 else n - 8, d) for b, n, d in waltz],
        [(0, 0.4), (5, 0.3)],
        at["salon"],
        desks=1,
        level=-4,
    )
    for bar, (low, high) in enumerate(
        (("F2", "A3 C4 F4"), ("F2", "A3 C4 F4"), ("Bb2", "Bb3 D4 F4"), ("F2", "A3 C4 F4"))
    ):
        when = at["salon"] + 3 * bar * step
        mix.strike("piano", o.piano, midi(low), when, 0.5, desks=1)
        mix.strike("cellos", o.cellos_pizz, midi(low), when, 0.45, desks=1)
        for beat_at in (1, 2):
            for name in high.split():
                mix.strike(
                    "piano",
                    o.piano,
                    midi(name),
                    when + beat_at * step,
                    0.36,
                    desks=1,
                    rings=0.35,
                    level=-3,
                )
    # The nest: cold air, and a heart.
    nest, long = at["nest"], SHOTS["nest"]["seconds"]
    mix.hold("violins", o.violins_trem, midi("E6"), nest, long, (0.04, 0.20, 0.30), level=-9)
    mix.hold(
        "seconds", o.violins_trem, midi("D6"), nest + 0.8, long - 0.8, (0.04, 0.18, 0.30), level=-9
    )
    mix.hold("basses", o.basses, midi("D2"), nest + 0.5, long - 0.5, (0.06, 0.3, 0.42))
    for beat_at in range(4):
        when = nest + 1.0 + beat_at * 1.05
        mix.hit("drums", o.bass_drum, when, 0.36 + 0.05 * beat_at, pitch=0.8)
        mix.hit("drums", o.bass_drum, when + 0.3, 0.26 + 0.04 * beat_at, pitch=0.8)
    return mix


def film_b(o, seed=43):
    """The black shape, the bells, nothing under the shout, then all of it until the ice."""
    at = act("film_b")
    blow, hush = at["grinds"] + SHOTS["grinds"]["shakes"][1]["at"], at["tremor"] + 0.9
    mix = Mix(at["end"], 60, loop=False, tail=3.0, seed=seed)
    mix.rides = [
        *((0, 7), (at["shape"], 5), (at["bells"], 2), (at["shout"], 0)),
        *((at["passes"], 0), (at["tremor"], 9)),
    ]
    dark, shout = at["shape"], at["shout"]
    mix.hold("basses", o.basses, midi("D2"), 0, shout, (0.30, 0.55, 0.95))
    mix.hold("cellos", o.cellos_trem, midi("Eb2"), 0.5, shout - 0.5, (0.10, 0.45, 0.95))
    mix.hold("violins", o.violins_trem, midi("E6"), 0, shout, (0.20, 0.35, 0.80), level=-8)
    mix.hold(
        "seconds", o.violins_trem, midi("F6"), dark, shout - dark, (0.10, 0.45, 0.85), level=-8
    )
    for name in ("D2", "Ab2", "Eb3"):
        mix.hold(
            "trombones", o.trombones, midi(name), dark, shout - dark, (0.15, 0.55, 1.0), level=-1
        )
    mix.hold("tuba", o.tuba, midi("D2"), dark, shout - dark, (0.4, 0.6, 0.95))
    mix.hit("drums", o.great, dark, 0.95, pitch=0.42)
    mix.hit("drums", o.bass_drum, dark, 1.0, pitch=0.6)
    mix.hit("metal", o.gong, dark, 0.6, pitch=0.77)
    mix.hit("metal", o.rub, dark + 0.8, 0.6, pitch=0.5)
    mix.hold(
        "timpani",
        o.timpani_roll,
        midi("D2"),
        at["bells"],
        shout - at["bells"],
        (0.2, 0.5, 1.0),
        desks=1,
    )
    mix.silence(shout - 0.03, 0.10)
    # Hard a-starboard: a figure in eighths climbing a step a bar, drums behind it.
    first = at["bridge"]
    beat = (blow - first) / 24
    for bar, low in enumerate(("D2", "Eb2", "F2", "G2", "Ab2", "A2")):
        when, d = first + bar * 4 * beat, 0.52 + 0.08 * bar
        tonic = midi(low)
        for step in range(16):
            hard = min(1, d + (0.2 if step % 6 == 0 else 0))
            mix.strike(
                "cellos",
                o.cellos_short,
                tonic + (0, 0, 7, 0)[step % 4],
                when + step * beat / 4,
                hard,
            )
            if step % 2 == 0:
                mix.strike(
                    "violas",
                    o.violas_short,
                    tonic + 12 + (0, 3)[step // 2 % 2],
                    when + step * beat / 4,
                    hard,
                )
                mix.strike("basses", o.basses_short, tonic, when + step * beat / 4, hard)
            if bar > 1:
                mix.strike(
                    "violins",
                    o.violins_short,
                    tonic + 24 + (0, 1, 3, 7)[step % 4],
                    when + step * beat / 4,
                    hard - 0.1,
                )
        for hit in (0, 1.5, 3):
            mix.hit("drums", o.great, when + hit * beat, min(1, d + 0.25), pitch=0.62)
            for up in (0, 7, 12):
                mix.strike(
                    "trombones",
                    o.trombones_short,
                    tonic + up,
                    when + hit * beat,
                    min(1, d + 0.15),
                    rings=0.5,
                )
        for up in (12, 15, 19):
            mix.hold("horns", o.horns, tonic + up, when, 4 * beat, (d - 0.1, d, d + 0.12), level=1)
        mix.hit("drums", o.tenors, when + 2 * beat, d)
    mix.hold("violins", o.violins_trem, midi("A5"), blow - 3, 3, (0.3, 0.6, 1.0), level=-3)
    mix.hold("timpani", o.timpani_roll, midi("A2"), blow - 2.4, 2.4, (0.3, 0.6, 1.0), desks=1)
    mix.hit("metal", o.swell, blow, 1.0, ends_at=True)
    mix.silence(blow - 0.02, 0.05)
    # The ice: one blow, and nothing of theirs after it.
    for kit, hard, pitch in ((o.great, 1.0, 0.42), (o.bass_drum, 1.0, 0.6), (o.gong, 0.9, 0.72)):
        mix.hit("drums", kit, blow, hard, pitch=pitch, level=8)
    for name in ("D1", "D2"):
        mix.strike("piano", o.piano, midi(name), blow, 1.0, desks=1, level=8)
    mix.hold("tuba", o.tuba, midi("D2"), blow, 1.2, (1.0, 0.6, 0.1))
    # In the quiet she leaves, a half step that does not settle.
    for seat, players, name in (
        ("basses", o.basses, "D2"),
        ("cellos", o.cellos, "Eb3"),
        ("violins", o.violins_trem, "E6"),
    ):
        mix.hold(
            seat, players, midi(name), hush, at["end"] + 1 - hush, (0.04, 0.22, 0.10), level=-4
        )
    return mix


def drives(mix, o, chords, begins, beat, until, grown=0):
    """The chase, a bar to a chord: short strings, brass on three of its beats, and the drums."""
    for bar, chord in enumerate(chords):
        when = begins + bar * BAR * beat
        grow = 0.04 * min(bar + grown, 6)
        first = near(chord, midi("D4"), midi("A3"), midi("F4"))
        ladder = tones(chord, first, first + 16)
        for step, n in enumerate((0, 1, 2, 1, 0, 1, 2, 3, 0, 1, 2, 1, 3, 2, 1, 2)):
            hard = min(1, (0.78 if step in (0, 6, 12) else 0.54) + grow)
            note, now = ladder[min(n, len(ladder) - 1)], when + step * beat / 4
            if now > until - 0.02:
                break
            if bar + grown:
                mix.strike("violins", o.violins_short, note + 12, now, hard)
            mix.strike("violas", o.violas_short, note, now, hard)
            mix.hit("drums", o.tenors, now, hard - 0.2)
            if step % 2 == 0:
                mix.strike("cellos", o.cellos_short, root(chord, midi("C2")), now, hard)
                mix.strike("basses", o.basses_short, root(chord, midi("E1")), now, hard)
        d = min(1, 0.72 + grow)
        long = min(BAR * beat, until - when)
        mix.hold("tuba", o.tuba, root(chord, midi("A1")), when, long, (d, d + 0.05, d))
        for hit in (hit for hit in (0, 1.5, 3) if when + hit * beat < until - 0.02):
            mix.hit("drums", o.great, when + hit * beat, min(1, 0.80 + grow), pitch=0.6)
            for n in tones(chord, midi("A2"), midi("A3"))[:3]:
                stab = min(1, 0.70 + grow)
                mix.strike(
                    "trombones", o.trombones_short, n, when + hit * beat, stab, rings=0.5, level=-2
                )
        for hit in (hit for hit in (1, 3) if when + hit * beat < until - 0.02):
            mix.hit("drums", o.snare, when + hit * beat, 0.7 + grow)
        low = midi("A2") if chord in ("A", "Asus") else midi("D2")
        mix.strike("timpani", o.timpani, low, when, min(1, 0.85 + grow), desks=1)


def film_c(o, seed=44):
    """The stokehold till its seam goes; an hour before, her theme and a clock; the chase from the wave
    till the sea has the lens; the stairs before the same sea, and out of it."""
    at = act("film_c")
    bursts = at["boilers"] + SHOTS["boilers"]["torrents"][0]["from"]
    comes = at["corridor"] + SHOTS["corridor"]["torrents"][0]["from"]
    quiet, wades = at["belts"], at["corridor"]
    stairs, rests = at["staircase"], at["held"]
    doors = stairs + SHOTS["staircase"]["shakes"][0]["at"]
    mix = Mix(at["end"], 60, loop=False, tail=3.0, seed=seed)
    mix.rides = [
        *((bursts, 1), (quiet, 1), (quiet + 0.1, 15), (wades - 0.3, 15), (wades, 5), (comes, 1)),
        *((stairs - 0.05, 1), (stairs, 5), (doors, 1)),
        *((rests, 4), (rests + 0.3, 16)),
    ]

    def blow(when):
        mix.hit("metal", o.crash, when, 1.0)
        mix.hit("drums", o.bass_drum, when, 1.0, pitch=0.7)
        mix.strike("piano", o.piano, midi("D1"), when, 1.0, desks=1, level=2)

    def brass(theme, arc, begins):
        sing(mix, "horns", o.horns, theme, arc, begins, desks=3, level=2)
        sing(mix, "trombones", o.trombones, [(b, n - 12, d) for b, n, d in theme], arc, begins)

    # Before it: something under the plates.
    mix.hold("basses", o.basses, midi("D2"), 0, bursts, (0.30, 0.45, 0.80))
    mix.hold("cellos", o.cellos_trem, midi("Eb2"), 0, bursts, (0.10, 0.35, 0.90))
    mix.hit("metal", o.swell, bursts, 0.9, ends_at=True)
    mix.silence(bursts - 0.02, 0.05)
    bars = STORM.split(" | ")
    beat = (stairs - comes) / (2 * BAR)
    drives(mix, o, ("Dm",), bursts, beat, quiet)
    blow(bursts)
    mix.silence(quiet - 0.02, 0.06, 1.2)
    # An hour before: a clock plucked under one held note, and her theme as if nothing were wrong.
    ends = wades - quiet
    mix.hold("basses", o.basses, midi("D2"), quiet, ends, (0.16, 0.24, 0.50))
    mix.hold("violins", o.violins, midi("A5"), quiet, ends, (0.05, 0.16, 0.26), level=-6)
    mix.hold(
        "seconds",
        o.violins_trem,
        midi("Eb5"),
        quiet + 1.9,
        ends - 1.9,
        (0.04, 0.12, 0.40),
        level=-6,
    )
    for n in range(7):
        mix.strike(
            "cellos",
            o.cellos_pizz,
            midi("D3" if n % 2 else "A2"),
            quiet + 0.1 + n / 2,
            0.42,
            desks=1,
        )
    call = paced(tune("D4 1.5 E4 .5 F4 1 A4 1"), (ends - 0.5) / 4)
    sing(
        mix, "clarinet", o.clarinet, call, [(0, 0.36), (2, 0.46), (4, 0.30)], quiet + 0.35, desks=1
    )
    # In the same passage the sea is to their waists, and then the wave: two bars of the storm.
    for seat, players, name in (
        ("violins", o.violins_trem, "D5"),
        ("violas", o.violas_trem, "Eb4"),
        ("cellos", o.cellos_trem, "D3"),
        ("basses", o.basses, "D2"),
    ):
        mix.hold(seat, players, midi(name), wades, comes - wades, (0.35, 0.55, 1.0))
    mix.hold("timpani", o.timpani_roll, midi("D2"), wades, comes - wades, (0.3, 0.6, 1.0), desks=1)
    mix.hit("metal", o.swell, comes, 1.0, ends_at=True)
    drives(mix, o, ("Dm", "Gm"), comes, beat, stairs, grown=2)
    theme = paced(tune(" | ".join(bars[:2])), beat)
    brass(theme, [(0, 0.88), (BAR * beat, 0.94), (2 * BAR * beat, 1.0)], comes)
    blow(comes)
    mix.silence(stairs - 0.02, 0.06)
    # The stairs: it is held back till the sea is round the lifts, and then it is all of them.
    for seat, players, name in (
        ("violins", o.violins_trem, "A4"),
        ("violas", o.violas_trem, "C#4"),
        ("cellos", o.cellos_trem, "A2"),
        ("basses", o.basses, "A1"),
    ):
        mix.hold(seat, players, midi(name), stairs, doors - stairs, (0.25, 0.45, 0.95))
    mix.hold(
        "timpani", o.timpani_roll, midi("A2"), stairs, doors - stairs, (0.2, 0.6, 1.0), desks=1
    )
    mix.hit("metal", o.swell, doors, 1.0, ends_at=True)
    beat = (rests - doors) / (2.5 * BAR)
    drives(mix, o, ("A", "Gm", "Asus"), doors, beat, rests, grown=4)
    theme = paced(tune(f"{bars[2]} | D5 2 Bb4 1 G4 1 | A4 4"), beat)
    theme = [(b, n, min(d, rests - doors - b)) for b, n, d in theme]
    brass(theme, [(0, 0.95), (rests - doors, 1.0)], doors)
    sing(mix, "trumpets", o.trumpets, theme, [(0, 1.0), (4, 1.0)], doors, level=-2)
    blow(doors)
    mix.silence(rests, 0.07, 1.6)
    # In each other's arms: home to its major, and the hymn's first bar out of the water.
    ends = at["end"] - rests + 0.4
    for seat, players, name, hard in (
        ("basses", o.basses, "D2", 0.26),
        ("cellos", o.cellos, "A2", 0.28),
        ("violas", o.violas, "D4", 0.24),
        ("seconds", o.violins, "F#4", 0.22),
        ("violins", o.violins, "A4", 0.20),
    ):
        mix.hold(seat, players, midi(name), rests, ends, (hard, hard, 0.06), level=-2)
    hymn = paced(tune("F#5 2 E5 1 D5 1"), (ends - 0.5) / 4)
    sing(mix, "solo", o.violin, hymn, [(0, 0.44), (4, 0.20)], rests + 0.15, desks=1, level=2)
    return mix


def film_d(o, seed=45):
    """Rockets, and the hymn: heard before its band is seen, home as she breaks, till her lamps go."""
    at = act("film_d")
    bursts = [at[name] + SHOTS[name]["rockets"][0]["from"] + CLIMBS for name in ("rocket", "rail")]
    aloft = bursts[0]
    first = at["parting"]
    # Her funnel strikes the sea, her deck splits, her stern comes down, and her lamps go.
    strikes = at["falls"] + SHOTS["falls"]["shakes"][0]["at"]
    torn = at["splits"] + parts("splits")
    crashes = at["crashes"] + SHOTS["crashes"]["shakes"][0]["at"]
    *_, fails, dies = (at["crashes"] + when for when, _ in dips("crashes"))
    shuts, title = at["gone"] + SHUTS, at["empty"] + SHOTS["empty"]["says"][0]["at"]
    mix = Mix(title + 7, 60, loop=False, tail=5.0, seed=seed)
    mix.rides = [
        *((0, 12), (first - 1, 13), (first, 17), (at["band"], 15), (at["falls"], 12)),
        *((strikes + 0.3, 7), (torn + 0.3, 5), (dies, 4), (dies + 0.3, 11)),
        *((at["rears"] - 0.9, 4), (at["rears"], 3), (at["stern"], 3.5), (at["stern"] + 0.5, 5)),
        *((at["her"] - 0.1, 4), (at["her"] + 0.5, -3)),
        *((at["gone"] - 0.2, 1), (at["gone"] + 0.5, 11), (at["gone"] + 5, 15)),
        *((SHUTS + at["gone"], 17), (title - 0.5, 12), (title + 2, 16)),
    ]
    # The rocket: an open fifth, and what its light finds in it.
    for seat, players, name in (
        ("basses", o.basses, "D2"),
        ("cellos", o.cellos, "A2"),
        ("violas", o.violas, "D3"),
    ):
        mix.hold(seat, players, midi(name), 0, first + 0.8, (0.14, 0.36, 0.08), level=-1)
    for seat, name in (("violins", "A5"), ("violins", "F#5"), ("seconds", "D5"), ("seconds", "A4")):
        lit = first + 0.4 - aloft
        mix.hold(seat, o.violins, midi(name), aloft, lit, (0.10, 0.42, 0.06), level=-3)
    for when, hard in zip(bursts, (0.46, 0.34), strict=True):
        for step, name in enumerate("D3 A3 D4 F#4 A4 D5 F#5 A5".split()):
            mix.strike("harp", o.harp, midi(name), when + step * 0.06, hard, desks=1)
    # The hymn: one violin, then what strings are left, then all there ever were from the funnel on.
    goes = lambda b: float(  # noqa: E731
        np.interp(b, [0, 16, 20, 28, 32], [first, strikes, torn, crashes, at["rears"] - 0.15])
    )
    written = tune(f"{HYMN} | {HYMN_HOME}", up=1)
    hymn = [(goes(b), n, goes(b + d) - goes(b)) for b, n, d in written]
    bars = [goes(BAR * i) for i in range(9)]
    chords = ["D", "Bm", "D", "A", "D", "Bm", "A", "D"]
    loud = lambda t: float(  # noqa: E731
        np.interp(t, [bars[2], bars[3], strikes, torn, crashes], [0.24, 0.40, 0.74, 0.88, 1.0])
    )

    def held(seat, players, target, low, high, begins, level=0.0, desks=2):
        last = midi(target)
        for chord, when, ends in zip(chords, bars, bars[1:], strict=False):
            last = near(chord, last, midi(low), midi(high))
            if when >= begins - 0.01:
                a, c = loud(when), loud(ends)
                tied = when > begins + 0.01
                swell = (a, min(1, max(a, c) + 0.04), c)
                mix.hold(
                    seat,
                    players,
                    last,
                    when,
                    ends - when,
                    swell,
                    tied=tied,
                    desks=desks,
                    level=level,
                )

    home = [n for n in hymn if strikes - 0.01 <= n[0] < dies - 0.01]
    full = [(strikes, 0.78), (torn, 0.92), (dies, 1.0)]
    late = [n for n in home if n[0] >= torn - 0.01]
    sing(mix, "trumpets", o.trumpets, [(b, n - 12, d) for b, n, d in late], full, level=-7)
    held("horns", o.horns, "F#3", "D3", "A3", strikes, level=0, desks=3)
    held("trombones", o.trombones, "D3", "A2", "D3", torn, level=-4)
    for when, hard in ((strikes, 0.7), (torn, 0.95)):
        roll = (0.1, 0.4, hard)
        mix.hold("timpani", o.timpani_roll, midi("A2"), when - 1.5, 1.5, roll, desks=1)
        mix.hit("metal", o.long_swell, when, hard - 0.15, ends_at=True)
        mix.hit("metal", o.crash, when, hard - 0.4)
    for when, note, hard in ((strikes, "D2", 0.8), (torn, "B1", 0.95), (bars[6], "A1", 0.9)):
        mix.hit("drums", o.bass_drum, when, hard)
        mix.strike("timpani", o.timpani, midi(note), when, hard, desks=1)
    mix.hit("drums", o.great, strikes, 0.9, pitch=0.42)
    mix.hit("metal", o.gong, strikes, 0.6, pitch=0.8)
    # At the tear, what has no place in a hymn: a tritone under it, that swells and is torn off.
    rips = at["splits"]
    for seat, players, name in (("tuba", o.tuba, "Eb2"), ("trombones", o.trombones, "A2")):
        mix.hold(seat, players, midi(name), rips, torn - rips + 0.5, (0.35, 0.9, 0.3), level=-3)
    mix.hit("drums", o.great, torn, 0.95, pitch=0.5)
    mix.hit("metal", o.swell, torn, 0.8, ends_at=True)
    # Her stern strikes the sea: the most of it all, and it is over with her lamps.
    mix.hit("metal", o.swell, crashes, 1.0, ends_at=True)
    for metal, hard, pitch in ((o.gong, 0.95, 0.72), (o.crash, 0.9, 1.0)):
        mix.hit("metal", metal, crashes, hard, pitch=pitch)
    for after, hard in ((0.0, 1.0), (0.55, 0.9)):
        mix.hit("drums", o.great, crashes + after, hard, pitch=0.38)
        mix.hit("drums", o.bass_drum, crashes + after, hard, pitch=0.7)
    mix.hold("timpani", o.timpani_roll, midi("A2"), torn, dies - torn, (0.4, 0.7, 1.0), desks=1)
    mix.silence(fails, 0.25, 1.4)
    sing(mix, "violins", o.violins, home, full, level=3)
    sing(mix, "seconds", o.violins, [(b, n - 12, d) for b, n, d in home], full, level=1)
    held("violas", o.violas, "F#3", "D3", "A3", bars[2])
    held("cellos", o.cellos, "A2", "F#2", "D3", bars[2])
    held("seconds", o.violins, "D4", "A3", "F#4", bars[2], level=-2)
    for chord, when, ends in list(zip(chords, bars, bars[1:], strict=False))[2:]:
        low = root(chord, midi("E1"))
        mix.hold("basses", o.basses, low, when, ends - when, (loud(when),) * 3)
    mix.silence(dies, 0.12, 1.6)
    # The last note of it is the violin's, in the dark.
    rears, builds = at["rears"], dies + 0.5
    arc = [(first, 0.48), (bars[3], 0.60), (strikes, 0.74), (dies, 0.60), (rears, 0.24)]
    sing(mix, "solo", o.violin, hymn, arc, desks=1, level=1)
    # She rears: her theme, by all of them, and as she goes under by fewer and fewer.
    for seat, players, name, level in (
        ("tuba", o.tuba, "Bb1", 0),
        ("basses", o.basses, "Bb1", 0),
        ("trombones", o.trombones, "F2", 0),
        ("trombones", o.trombones, "Bb2", 0),
        ("horns", o.horns, "D3", 1),
        ("horns", o.horns, "F3", 1),
        ("cellos", o.cellos, "Bb2", 0),
        ("violas", o.violas_trem, "F3", -2),
        ("seconds", o.violins_trem, "D4", -2),
    ):
        mix.hold(seat, players, midi(name), builds, rears - builds, (0.06, 0.28, 0.95), level=level)
    mix.hold(
        "timpani", o.timpani_roll, midi("A2"), builds, rears - builds, (0.05, 0.3, 1.0), desks=1
    )
    mix.hit("metal", o.swell, rears, 1.0, ends_at=True)
    under = ("Dm", "Dm", "Bb", "C", "F", "C", "Bb", "Dm")
    # Two bars as she rises, two with those aboard, one on the face that watches, three as she goes.
    lengths = [SHOTS[name]["seconds"] / 2 for name in ("rears", "rears", "stern", "stern")]
    lengths += [SHOTS["her"]["seconds"]]
    lengths += [SHUTS * share for share in (0.26, 0.32, 0.42)]
    begins = np.concatenate([[rears], rears + np.cumsum(lengths)])
    written = tune(f"{CALL} | {HOME}")
    slows = lambda b: float(np.interp(b, np.arange(9) * BAR, begins))  # noqa: E731
    goes = [(slows(b), n, slows(b + d) - slows(b)) for b, n, d in written]
    fades = [
        *((rears, 0.95), (at["stern"] - 0.2, 1.0), (at["stern"] + 0.3, 0.80)),
        *((at["her"] - 0.2, 0.94), (at["her"] + 0.3, 0.46)),
        *((at["gone"], 0.80), (begins[6], 0.50), (begins[7], 0.30), (shuts, 0.04)),
    ]
    till = lambda when: [n for n in goes if n[0] < when - 0.01]  # noqa: E731
    sing(mix, "horns", o.horns, till(begins[6]), fades, desks=3, level=3)
    sing(mix, "trombones", o.trombones, [(b, n - 12, d) for b, n, d in till(begins[4])], fades)
    sing(mix, "trumpets", o.trumpets, till(begins[2]), fades, level=-3)
    sing(mix, "violins", o.violins, [(b, n + 12, d) for b, n, d in till(begins[6])], fades, level=3)
    sing(mix, "seconds", o.violins, till(begins[7]), fades, level=1)
    sing(mix, "cellos", o.cellos, [(b, n - 12, d) for b, n, d in goes], fades, level=1)
    dim = lambda t: float(np.interp(t, *zip(*fades, strict=True)))  # noqa: E731
    for i, (chord, when, long) in enumerate(zip(under, begins, lengths, strict=False)):
        a, c = dim(when), dim(when + long)
        swell = (0.9 * a, 0.9 * max(a, c), 0.9 * c)
        mix.hold("basses", o.basses, root(chord, midi("E1")), when, long, swell)
        mix.hold(
            "violas", o.violas, near(chord, midi("F3"), midi("C3"), midi("A3")), when, long, swell
        )
        if i < 6:
            mix.hold("tuba", o.tuba, root(chord, midi("A1")), when, long, swell)
            mix.strike("timpani", o.timpani, midi("D2"), when, a, desks=1)
            mix.hit("drums", o.great, when, a, pitch=0.6)
        if i < 5:
            for n in tones(chord, midi("A4"), midi("F5"))[:2]:
                mix.hold("seconds", o.violins_trem, n, when, long, swell, level=-3)
    mix.hit("metal", o.crash, rears, 0.9)
    mix.hit("drums", o.bass_drum, rears, 1.0, pitch=0.8)
    mix.hit("metal", o.gong, at["gone"], 0.5, pitch=0.9, level=-3)
    mix.silence(shuts, 0.25, 0.8)
    # The title: the call, once, by the violin that is left.
    mix.hit("drums", o.bass_drum, title, 0.62, pitch=0.6)
    mix.hit("drums", o.great, title, 0.45, pitch=0.42)
    mix.hit("metal", o.gong, title, 0.45, pitch=1.03, level=-2)
    mix.strike("piano", o.piano, midi("D1"), title, 0.7, desks=1)
    for step, name in enumerate("D2 A2 D3 F3 A3".split()):
        mix.strike("harp", o.harp, midi(name), title + step * 0.09, 0.5, desks=1)
    mix.hold("basses", o.basses, midi("D2"), title, 6.5, (0.45, 0.32, 0.02))
    mix.hold("cellos", o.cellos, midi("A2"), title, 6.5, (0.25, 0.26, 0.02), level=-3)
    call = paced(tune("D5 1.5 E5 .5 F5 2 | A5 4"), 0.62)
    sing(mix, "solo", o.violin, call, [(0, 0.44), (2.5, 0.58), (5, 0.16)], title + 0.35, desks=1)
    mix.hold("violins", o.violins, midi("D5"), title + 2.4, 3.6, (0.02, 0.2, 0.02), level=-7)
    return mix


FILM = {
    "film_card": film_card,
    "film_a": film_a,
    "film_b": film_b,
    "film_c": film_c,
    "film_d": film_d,
}
CUES = {
    "menu": menu,
    "struck": struck,
    "two_left": two_left,
    "out": out,
    "won": won,
    "lost": lost,
    **FILM,
}


def write(name, samples, loop):
    """16-bit in, Vorbis out; a loop's length is kept to the sample."""
    import soundfile

    MUSIC.mkdir(parents=True, exist_ok=True)
    path = MUSIC / f"{name}.ogg"
    # libsndfile's encoder falls over on one long write.
    with soundfile.SoundFile(
        path, "w", RATE, 2, format="OGG", subtype="VORBIS", compression_level=0.45
    ) as out:
        for first in range(0, len(samples), RATE):
            out.write(samples[first : first + RATE])
    if loop:
        assert soundfile.info(path).frames == len(samples), path
    return path


# DB each layer sits at over what its players give, so that one more is a step up, not a leap.
SITS = {"dread": 2.0, "last": -5.0}


def made(name, o, hall):
    """A piece at its level in the balance, before it is brought up to full scale."""
    mix = LAYERS[name](o) if name in LAYERS else CUES[name](o)
    wet = {"voyage": 1.5, "dread": 1.0, "pulse": -1.5, "drive": -2.5, "last": 0.0}.get(name, 0.5)
    out = finished(mix.rendered(hall, wet), warmth=1.5, air=2.5) * decibels(SITS.get(name, 0.0))
    if not mix.loop:
        quiet = envelope(out) > 10 ** (-62 / 20)
        ends = (len(quiet) - int(np.argmax(quiet[::-1]))) * int(0.02 * RATE)
        out = out[:ends]
        fade = min(len(out), int(0.4 * RATE))
        out[-fade:] *= np.linspace(1, 0, fade)[:, None]
    return out, mix.loop


def main():
    where, *names = sys.argv[1:]
    o, hall = Orchestra(where), Hall()
    for name in names or [*LAYERS, *CUES]:
        out, loop = made(name, o, hall)
        peak = np.abs(out).max()
        path = write(name, (out / peak * decibels(-1.0)).astype("float32"), loop)
        rms = 20 * np.log10(np.sqrt(np.mean(out**2)))
        print(
            f"music/{name}: {len(out) / RATE:.2f} s, {20 * np.log10(peak) + 1:+.1f} dB in the balance,"
            f" {rms:.1f} dB RMS there, {path.stat().st_size / 1e6:.1f} MB",
            flush=True,
        )


if __name__ == "__main__":
    main()
