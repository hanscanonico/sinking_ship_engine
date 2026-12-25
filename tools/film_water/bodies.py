"""The film's own people and her own pieces as its waters meet them, each where the game has it."""

import json
import os

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
REEL = os.path.join(ROOT, "assets/film/intro.json")
SHIP = os.path.join(ROOT, "data/ships/titanic.json")
PATHS = os.path.join(HERE, "paths.json")
# Metres of a wader's girth and height, and how far it sways from side to side a stride (s) long.
ROUND, HIGH, SWAYS, STRIDE = 0.16, 1.55, 0.05, 1.5
# `cast.rs`'s GETS_GOING.
GETS_GOING = 0.35
# Where she breaks, x in her space, and her houses over her hull: from and to in x, their half-breadth
# and their roof.
BREAKS_AT = -7.5
STEM, STEM_FROM, STEM_STEP = "stem", 70.0, 0.14
# Where her main deck's middle is in the sea's metres while she floats as she was built to.
AFLOAT = (0.0, 10.0, 0.0)
HOUSES = (
    (-87.2, 75.2, 13.6, 2.75),
    (-81.3, 75.2, 13.6, 5.5),
    (-79.5, 67.4, 13.8, 8.375),
    (45.0, 66.0, 5.5, 11.0),
)


def shows(told):
    """Every shot its water is seen in: its name, that shot's second the water begins at, and the
    water's own seconds it is seen from and to."""
    each = [(told["shot"], told["starts"]), *told.get("then", ())]
    begins = [0.0] + [-starts for _, starts in each[1:]]
    return [
        (name, starts, begin, end)
        for (name, starts), begin, end in zip(each, begins, [*begins[1:], np.inf])
    ]


def shot_of(told, second=0.0):
    """The shot it is seen in at a second of its own, and that shot's second it begins at."""
    name, starts = next(
        (name, starts) for name, starts, _, end in shows(told) if second < end - 1e-6
    )
    with open(REEL, encoding="utf8") as file:
        return next(shot for shot in json.load(file)["shots"] if shot["name"] == name), starts


class Wader:
    def __init__(self, extra, index, starts, begins, ends):
        self.extra, self.index, self.starts = extra, index, starts
        self.begins, self.ends = begins, ends
        self.round, self.high = ROUND, HIGH

    def feet(self, seconds):
        at = np.array(self.extra["at"], float)
        for walk in self.extra.get("walks", ()):
            if walk["from"] > seconds:
                continue
            points = np.array([at, *walk.get("through", ()), walk["to"]], float)
            gone, all_ = seconds - walk["from"], max(walk["seconds"], 0.1)
            if walk.get("slides"):
                share = min(gone / all_, 1.0) ** 2
            else:
                ends = min(GETS_GOING, all_ * 0.5)
                even = 1.0 / (all_ - ends)
                if gone >= all_:
                    share = 1.0
                elif gone < ends:
                    share = even * gone * gone / (2.0 * ends)
                elif gone > all_ - ends:
                    share = 1.0 - even * (all_ - gone) ** 2 / (2.0 * ends)
                else:
                    share = even * (gone - ends * 0.5)
            stretches = np.linalg.norm(np.diff(points, axis=0), axis=1)
            left = stretches.sum() * share
            at = points[-1]
            for start, end, long in zip(points, points[1:], stretches):
                if left < long:
                    at = start + (end - start) * left / long
                    break
                left -= long
        return at

    def at(self, second):
        """In her space, `second` into the water's own time."""
        seconds = second + self.starts
        now, soon = self.feet(seconds), self.feet(seconds + 0.05)
        way = soon - now
        long = np.linalg.norm(way)
        if long < 1e-4:
            return now
        aside = np.array([-way[2], 0.0, way[0]]) / long
        return now + aside * SWAYS * np.sin(2.0 * np.pi * (seconds / STRIDE + 0.37 * self.index))


def wading(told):
    """The extras of its shots, if its water tells them to wade, each while its shot is on."""
    if not told.get("waded"):
        return []
    waders = [
        Wader(extra, index, *when)
        for name, *when in shows(told)
        for index, extra in enumerate(shot_of(dict(shot=name, starts=0.0))[0].get("extras", ()))
    ]
    for wader in waders:
        wader.round = told.get("girth", ROUND)
    return waders


class Volume:
    """A solid in its own space: metres off its face, below nought inside it, from `low` each `step`."""

    def __init__(self, inside, low, step):
        from scipy.ndimage import distance_transform_edt as far

        self.low, self.step = np.array(low, float), step
        self.off = (np.where(inside, 0.5 - far(inside), far(~inside) - 0.5) * step).astype("f4")


def middles(low, high, step):
    """The middles of the cells between, by axis."""
    return [np.arange(a, b, step) + 0.5 * step for a, b in zip(low, high)]


def funnel(name, step=0.2):
    with open(SHIP, encoding="utf8") as file:
        fittings = json.load(file)["structure"]["fittings"]
    told = next(fitting for fitting in fittings if fitting["name"] == name)
    (x, foot, z), high, round_ = told["base"], told["height"], told["radius"]
    low = (x - round_ - 1.0, foot - 1.0, z - round_ - 1.0)
    along = middles(low, (x + round_ + 1.0, foot + high + 1.0, z + round_ + 1.0), step)
    at = np.stack(np.meshgrid(*along, indexing="ij"), -1)
    inside = np.hypot(at[..., 0] - x, at[..., 2] - z) < round_
    inside &= (at[..., 1] > foot) & (at[..., 1] < foot + high)
    return Volume(inside, [a[0] for a in along], step)


def piece(name, step=0.5):
    """Her hull by its sections and her houses on it, on one side of where she breaks; or her stem."""
    with open(SHIP, encoding="utf8") as file:
        sections = json.load(file)["structure"]["sections"]
    ends = (BREAKS_AT, 131.0) if name == "fore" else (-139.0, BREAKS_AT)
    x, y, z = middles((ends[0] - 1.0, -21.0, -16.0), (ends[1] + 1.0, 12.5, 16.0), step)
    if name == STEM:
        step, ends = STEM_STEP, (STEM_FROM, 131.0)
        x, y, z = middles((STEM_FROM - 1.0, -21.0, -14.5), (132.0, -3.0, 14.5), step)
    own = np.array([section["x"] for section in sections])
    half = np.zeros((len(own), len(y)))
    for k, section in enumerate(sections):
        side = np.array([point for point in section["outline"] if point[0] >= 0.0])
        half[k] = np.interp(y, side[:, 1], side[:, 0], left=-1.0, right=-1.0)
    wide = np.stack([np.interp(x, own, half[:, j]) for j in range(len(y))], 1)
    held = (x > max(ends[0], own[0])) & (x < min(ends[1], own[-1]))
    inside = np.abs(z)[None, None] < np.where(held[:, None], wide, -1.0)[..., None]
    for low, high, breadth, roof in HOUSES:
        over = held & (x > low) & (x < high)
        within = over[:, None] & (y > -1.0) & (y < roof)
        inside |= within[..., None] & (np.abs(z) < breadth)
    return Volume(inside, (x[0], y[0], z[0]), step)


class Going:
    """One of paths.json's: how a thing of hers lies by the shot's second, and the solid it is.

    Her stem stands: it is the sea that streams by it."""

    def __init__(self, told, name):
        if name == STEM:
            way = np.array([[second, *AFLOAT, 0.0, 0.0, 0.0, 1.0] for second in (-60.0, 60.0)])
        else:
            with open(PATHS, encoding="utf8") as file:
                way = np.array(json.load(file)[told["shot"]][name])
        self.starts, self.seconds, self.places, self.turns = (
            told["starts"],
            way[:, 0],
            way[:, 1:4],
            way[:, 4:],
        )
        self.volume = funnel(name) if name.startswith("funnel") else piece(name)
        if told.get("came") and name != STEM:
            half = self.seconds[0] + 0.5
            for lies in ("places", "turns"):
                now = getattr(self, lies)
                then = [np.interp(half, self.seconds, column) for column in now.T]
                setattr(self, lies, np.vstack([now[0] - 6.0 * (np.array(then) - now[0]), now]))
            self.seconds = np.concatenate([[self.seconds[0] - 3.0], self.seconds])
        # From so many seconds on it goes as it went then: the game's own hangs under the sea.
        on = told.get("goes_on")
        if on is not None:
            keep = self.seconds <= on
            last, past = self.places[keep][-1], np.arange(on + 0.25, on + 30.0, 0.25)
            before = np.array(
                [np.interp(on - 0.5, self.seconds, column) for column in self.places.T]
            )
            goes = (last - before) / 0.5
            self.places = np.concatenate([self.places[keep], last + (past - on)[:, None] * goes])
            turns = np.repeat(self.turns[keep][-1:], len(past), 0)
            self.turns = np.concatenate([self.turns[keep], turns])
            self.seconds = np.concatenate([self.seconds[keep], past])

    def at(self, second):
        """Its place and its turn (x y z w), `second` into the water's own time."""
        now = np.clip(second + self.starts, self.seconds[0], self.seconds[-1])
        k = int(np.clip(np.searchsorted(self.seconds, now) - 1, 0, len(self.seconds) - 2))
        share = (now - self.seconds[k]) / (self.seconds[k + 1] - self.seconds[k])
        a, b = self.turns[k], self.turns[k + 1]
        b = -b if np.dot(a, b) < 0.0 else b
        turn = a + (b - a) * share
        place = self.places[k] + (self.places[k + 1] - self.places[k]) * share
        return place, turn / np.linalg.norm(turn)
