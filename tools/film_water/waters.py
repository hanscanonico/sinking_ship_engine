"""The film's great waters as flip.py runs them, in metres and seconds from each one's start.

`shot` is the one it is seen in and `starts` that shot's second its own first frame is, `then`
those cut to after it, told the same, and `also` others it is seen in at the same seconds; `level`
its still water's; `whitens` the least foam where it runs, `laced` the seconds from which and by
which all of it has so much, `rests` the m/s at which its foam has sunk and from which it is whole.
One is told in her own space, or if it is a `sea` in the sea's:
open on every side but its top to a still one, with what of hers `moves` through it as paths.json
has them. A sea that `streams` goes by what stands in it, and is run some seconds before its first
frame that it `warms`; what `came` moves before its shot's first second as it does from then on.
"""

D_DECK, C_DECK, TANK_TOP = -3.1875, 0.0, -18.1875
CORRIDOR = (5.4675, 6.9075)
# The way out of it on its starboard side: from and to along her, and how far in it is told.
PASSAGE, PASSED = (54.78, 55.91), 9.9
# A mouth that is shut while its water warms.
FROM_THE_FIRST = [(-9, False), (0.0, True)]


def across(x, low, high, deep, side):
    """A door's frame standing out of the corridor's wall."""
    wall = CORRIDOR[side]
    z = (wall, wall + deep) if side == 0 else (wall - deep, wall)
    return ((x, low, z[0]), (x + 0.12, high, z[1]))


def grand_stair(foot, deck):
    """A storey of her grand staircase (drawing::grand_stair): water breaks on its steps' noses."""
    going, rise = 2.8125 / 8, 1.375 / 8
    half = [
        1.375 + 1.375 * max(1.0 - max(going * k - 0.6875, 0.0) / 2.125, 0.0) ** 1.8
        for k in range(8)
    ]
    steps = [
        (
            (foot + going * k, deck - 0.6, -half[k]),
            (foot + going * (k + 1), deck + rise * (k + 1), half[k]),
        )
        for k in range(8)
    ]
    landing = foot + 2.8125
    sides = []
    for k in range(8):
        near, far = 1.375 + 1.8125 / 8 * k, 1.375 + 1.8125 / 8 * (k + 1)
        low, high = deck + 1.05 + rise * k, deck + 1.375 + rise * (k + 1)
        for z in ((near, far), (-far, -near)):
            sides.append(((landing, low, z[0]), (landing + 1.8125, high, z[1])))
    # Its middle pier, the newels at the fan's foot and a pedestal with its column at each corner.
    posts = [((foot + 0.08, deck, -0.14), (foot + 0.36, deck + 1.7, 0.14))]
    for z in (-3.19, -2.75, 2.75, 3.19):
        posts.append(((foot + 0.56, deck, z - 0.13), (foot + 0.82, deck + 1.06, z + 0.13)))
    for z in (-3.19, 3.19):
        posts.append(((foot + 0.62, deck, z - 0.08), (foot + 0.78, deck + 2.6, z + 0.08)))
        posts.append(((foot + 0.69, deck + 0.9, z - 0.05), (landing, deck + 1.03, z + 0.05)))
        posts.append(((foot + 0.69, deck - 0.1, z - 0.05), (landing, deck + 0.18, z + 0.05)))
    return (
        steps
        + [((landing, deck + 1.05, -1.375), (landing + 1.8125, deck + 1.375, 1.375))]
        + sides
        + posts
    )


def surge(x, z, goes, begins, ends, high):
    """Water let in over a deck by layers, the lowest first: whole at once it is a slab."""
    layers = (
        (0.0, 0.3, 0.0, 0.8),
        (0.3, 0.55, 0.10, 1.05),
        (0.55, 0.8, 0.22, 0.95),
        (0.8, 1.0, 0.36, 1.1),
    )
    return [
        dict(
            box=((x[0], C_DECK + high * low, z[0]), (x[1], C_DECK + high * top, z[1])),
            goes=tuple(way * quick for way in goes),
            open=[(-9, False), (begins + late, True), (ends, False)],
        )
        for low, top, late, quick in layers
    ]


def seam(low, high, goes, opens):
    """So much of the stokehold's torn seam, from x to x, open from that second."""
    box = ((low, -16.3, 8.75), (high, -16.05, 9.08))
    return [
        dict(box=box, goes=goes, white=0.7, rough=0.24, open=[(0, opens == 0.0), (opens, True)])
    ]


WATERS = {
    # The flood that comes down D deck's corridor after them: a bore into waist-deep water.
    "corridor": dict(
        shot="corridor",
        starts=0.4,
        level=D_DECK + 0.9,
        waded=True,
        # Two abreast, as wide as they are, they push the water before them like a piston.
        girth=0.10,
        warms=1.0,
        within=((45.0, D_DECK, CORRIDOR[0]), (73.6, -0.2, PASSED)),
        seconds=3.5,
        cell=0.035,
        most=20e6,
        froths=320,
        whitens=0.8,
        clots=(40, 30),
        # As the reel's torrent `bears` them.
        floats=[
            dict(at=(68.6, -2.3, 6.45), size=(0.66, 0.42, 0.22), faces=30, weighs=0.45),
            dict(at=(66.6, -2.32, 5.85), size=(0.68, 0.10, 0.68), faces=0, weighs=0.18),
            dict(at=(69.4, -2.2, 5.95), size=(0.42, 0.9, 0.44), faces=70, weighs=0.55),
            dict(at=(70.4, -2.0, 6.3), size=(0.8, 0.78, 0.8), faces=200, weighs=0.35),
            dict(at=(64.2, -2.3, 6.6), size=(0.66, 0.42, 0.22), faces=110, weighs=0.5),
        ],
        # The cabins either side of the way out; her deck beams and the door frames break it.
        solids=[
            ((45.0, D_DECK, CORRIDOR[1]), (PASSAGE[0], -0.2, PASSED)),
            ((PASSAGE[1], D_DECK, CORRIDOR[1]), (73.6, -0.2, PASSED)),
        ]
        + [((x, -0.34, CORRIDOR[0]), (x + 0.12, -0.2, CORRIDOR[1])) for x in range(45, 73)]
        + [across(x, D_DECK, -0.2, 0.06, 0) for x in (48.5, 50.1, 53.2, 56.4, 59.4, 68.1)]
        + [across(x, D_DECK, -0.2, 0.06, 1) for x in (46.4, 47.5, 54.7, 55.9, 63.1, 64.3)],
        pools=[dict(box=((45.0, D_DECK, CORRIDOR[0]), (73.6, D_DECK + 0.9, PASSED)))],
        mouths=[
            dict(
                open=FROM_THE_FIRST,
                box=((71.6, D_DECK, CORRIDOR[0]), (73.6, D_DECK + 1.0, CORRIDOR[1])),
                goes=(-2.0, 0.0, 0.0),
            ),
            # Harder over its foot than under it, and down one wall than the other: its crest breaks.
            dict(
                open=FROM_THE_FIRST,
                box=((71.6, D_DECK + 1.0, CORRIDOR[0]), (73.6, D_DECK + 1.9, 6.12)),
                goes=(-5.0, 0.0, 0.3),
            ),
            dict(
                open=FROM_THE_FIRST,
                box=((71.6, D_DECK + 1.0, 6.12), (73.6, D_DECK + 1.65, CORRIDOR[1])),
                goes=(-3.8, 0.0, 0.0),
            ),
        ],
    ),
    # The sea coming aft round the lifts to the grand staircase's foot, from either side of them:
    # the shot from the hall and the one down from the half landing.
    "staircase": dict(
        shot="staircase",
        starts=0.0,
        then=(("climbs", -3.1),),
        level=0.65,
        waded=True,
        # They come wading: their wakes are there before the shot is.
        warms=1.0,
        within=((23.24, -0.6, -8.4), (39.4, 3.5, 9.6)),
        whitens=0.42,
        laced=(1.75, 2.35, 0.52),
        # In a lifebelt each.
        girth=0.20,
        seconds=6.0,
        cell=0.05,
        most=30e6,
        faces=26000,
        # Each by the slab of it that lies in the water's face: the chairs' seats, the table's top.
        floats=[
            dict(at=(28.6, 0.72, 1.5), size=(0.42, 0.24, 0.44), faces=40, weighs=0.45),
            dict(at=(27.4, 0.74, 2.6), size=(0.8, 0.24, 0.8), faces=150, weighs=0.45),
            dict(at=(29.4, 0.74, 3.9), size=(0.8, 0.24, 0.8), faces=250, weighs=0.45),
            dict(at=(28.9, 0.71, -4.4), size=(0.42, 0.9, 0.16), faces=200, leans=82, weighs=0.45),
            dict(at=(29.7, 0.725, 0.7), size=(0.9, 0.2, 0.9), faces=110, weighs=0.45),
            dict(at=(33.0, 0.72, 4.6), size=(0.42, 0.24, 0.44), faces=300, weighs=0.45),
        ],
        solids=[
            # C deck and B deck, but for the wells the staircase comes up through: the lower is full.
            ((23.1, -0.7, -8.5), (31.5, C_DECK, 9.7)),
            ((31.4, -0.7, -8.5), (39.5, C_DECK, -3.19)),
            ((31.4, -0.7, 3.19), (39.5, C_DECK, 9.7)),
            ((23.1, 2.55, -8.5), (31.5, 2.75, 9.7)),
            ((31.4, 2.55, -8.5), (39.5, 2.75, -3.19)),
            ((31.4, 2.55, 3.19), (39.5, 2.75, 9.7)),
            # The staterooms aft of the hall, one corridor of two let in between them; her bathrooms.
            ((23.1, -0.7, -6.94), (25.34, 3.6, 9.7)),
            ((34.62, -0.7, -8.5), (39.5, 3.6, -6.94)),
            ((34.62, -0.7, 6.94), (39.5, 3.6, 9.7)),
            # The wall behind the half landing, and the lifts behind that.
            ((35.44, -0.7, -3.0), (37.84, 3.6, 3.03)),
        ]
        + grand_stair(30.8125, C_DECK),
        pools=[
            dict(box=((23.24, -0.6, -8.4), (38.2, 0.65, 9.6))),
        ],
        # A surge from either side, the starboard one first, and what comes after it.
        mouths=[
            *surge((38.2, 39.4), (3.1, 6.9), (-4.8, 0.0, -0.9), -0.45, 1.0, 1.3),
            dict(
                box=((38.2, 0.0, 3.1), (39.4, 0.5, 6.9)),
                goes=(-0.8, 0.0, 0.0),
                open=[(-9, False), (1.0, True)],
            ),
            *surge((38.2, 39.4), (-6.9, -3.1), (-4.4, 0.0, 0.55), -0.1, 1.4, 1.15),
            dict(
                box=((38.2, 0.0, -6.9), (39.4, 0.45, -3.1)),
                goes=(-0.8, 0.0, 0.0),
                open=[(-9, False), (1.4, True)],
            ),
        ],
    ),
    # The sea her stem throws aside at her full way, as it streams by her: it is seen in two shots.
    "stem": dict(
        shot="bow",
        starts=0.0,
        also=("looms",),
        sea=True,
        moves=("stem",),
        streams=(-11.4, 0.0, 0.0),
        warms=5.0,
        within=((72.0, -8.0, -14.0), (136.0, 5.0, 5.0)),
        open=("x-", "x+", "y-", "z-", "z+"),
        calms=("x+", "z-"),
        seconds=6.4,
        cell=0.13,
        most=30e6,
        pools=[dict(box=((72.0, -8.0, -14.0), (136.0, 0.0, 5.0)))],
        fastest=30.0,
        torn=(1.2, 6.0),
        quick=(1.2, 4.0),
        beats=5.0,
        halves=4.0,
        deep=4,
        rises=1.4,
        hollows=0.5,
        grows=2.4,
        told_to=24.0,
        faces=9000,
        frays=0.6,
        stands=(0.35, 0.9),
        lies=(0.08, 0.35),
        drops_most=220,
        froths=1100,
        froths_dense=40000,
        froths_wide=0.10,
        sprays=(260.0, 2600),
        clots=(0.0, 0),
    ),
    # Her foremost funnel into the sea, its deck under it already awash.
    "funnel": dict(
        shot="falls",
        starts=2.7,
        sea=True,
        moves=("fore", "funnel_1"),
        ends=((82.5, 0.0, 0.0),),
        hits=1.7,
        within=((50.0, -6.0, -23.0), (100.0, 18.0, 23.0)),
        seconds=3.7,
        cell=0.2,
        most=16e6,
        pools=[dict(box=((50.0, -6.0, -23.0), (100.0, 0.0, 23.0)))],
        fastest=45.0,
        torn=(0.8, 4.0),
        quick=(0.8, 3.0),
        beats=10.0,
        halves=6.0,
        deep=5,
        rises=2.5,
        hollows=0.8,
        # As pack.py has it: times a room's water its drops are large, m/s its bytes hold, a frame's
        # drops and those its crests throw (a second and a square metre, and at most).
        grows=6.0,
        told_to=30.0,
        drops_most=350,
        froths=900,
        froths_dense=64000,
        froths_wide=0.2,
        sprays=(200.0, 3500),
        clots=(0.0, 0),
    ),
    # The same from thirty metres off as she opens: the sea falls into her, and her own air comes out.
    "tear": dict(
        shot="tears",
        starts=-1.5,
        came=True,
        sea=True,
        moves=("fore", "after"),
        within=((-28.0, -8.0, -42.0), (17.0, 9.0, 4.0)),
        seconds=4.1,
        cell=0.17,
        most=30e6,
        pools=[dict(box=((-28.0, -8.0, -42.0), (17.0, 0.0, 4.0)))],
        fastest=25.0,
        torn=(1.0, 5.0),
        quick=(0.9, 3.2),
        beats=6.0,
        halves=5.0,
        deep=4,
        rises=1.6,
        hollows=0.5,
        sheds=dict(near=1.0, low=-5.0, high=0.4, rate=0.6, lifts=14.0, steady=0.05, since=0.4),
        # Out of the foot of it in ragged bursts, one after another; then all along as it widens.
        wells=[
            dict(at=at, round=wide, goes=goes, hard=hard, open=when, ragged=(0.75, 2.0, 0.7))
            for at, wide, goes, hard, when in (
                ((-3.4, -0.8, -15.2), 1.9, 13.0, 16.0, (0.7, 0.8, 1.2, 1.7)),
                ((-4.4, -0.8, -15.0), 2.6, 11.0, 13.0, (1.3, 1.5, 2.1, 2.9)),
                ((-4.4, -1.0, -12.5), 2.8, 9.0, 10.0, (1.6, 2.0, 4.0, 5.5)),
                ((-7.2, -0.8, -15.6), 2.2, 10.0, 12.0, (2.0, 2.2, 2.7, 3.6)),
                ((-0.8, -0.8, -15.6), 2.4, 10.5, 12.0, (2.5, 2.7, 3.4, 4.4)),
            )
        ],
        airs=(-0.15, 0.55, 160.0, 7000),
        grows=1.4,
        told_to=26.0,
        faces=20000,
        drops_most=700,
        froths=10000,
        froths_dense=400000,
        froths_wide=0.021,
        froths_least=0.006,
        sprays=(500.0, 5000),
        clots=(0.0, 0),
    ),
    # Her side as she parts: the stern half settles in the sea, that comes in at the wedge between.
    "hinge": dict(
        shot="hinges",
        starts=-1.5,
        came=True,
        sea=True,
        moves=("fore", "after"),
        within=((-150.0, -12.0, -42.0), (14.0, 14.0, 20.0)),
        seconds=6.1,
        cell=0.40,
        most=18e6,
        pools=[dict(box=((-150.0, -12.0, -42.0), (14.0, 0.0, 20.0)))],
        fastest=25.0,
        torn=(0.6, 3.0),
        quick=(0.8, 3.2),
        rests=(0.35, 1.5),
        highest=1.5,
        beats=5.0,
        halves=5.0,
        deep=4,
        rises=2.0,
        hollows=0.8,
        sheds=dict(near=1.8, low=-7.0, high=0.4, rate=1.6, lifts=80.0, steady=0.05),
        grows=5.0,
        told_to=30.0,
        faces=20000,
        drops_most=260,
        froths=2600,
        froths_dense=150000,
        froths_wide=0.09,
        froths_least=0.014,
        sprays=(200.0, 3000),
        clots=(0.0, 0),
    ),
    # Her stern half, let go as she parts, back into the sea it hung over.
    "crash": dict(
        shot="crashes",
        starts=-1.6,
        sea=True,
        moves=("after",),
        within=((-158.0, -12.0, -44.0), (-66.0, 26.0, 26.0)),
        seconds=6.5,
        cell=0.28,
        most=34e6,
        pools=[dict(box=((-158.0, -12.0, -44.0), (-66.0, 0.0, 26.0)))],
        fastest=30.0,
        torn=(0.7, 3.5),
        quick=(0.8, 3.2),
        beats=6.0,
        halves=5.0,
        deep=5,
        rises=2.0,
        hollows=0.8,
        sheds=dict(near=2.0, low=-8.0, high=0.4, rate=2.0, lifts=80.0, steady=0.05),
        slams=dict(near=1.7, low=-1.6, high=3.0, least=2.5, most=6.0, times=2.75, aside=0.28),
        # From these metres its skin is rags, over those spray: so many drops a square metre, and at most.
        airs=(1.6, 6.0, 14.0, 4500),
        grows=5.0,
        told_to=30.0,
        faces=32000,
        drops_most=3000,
        froths=3600,
        froths_dense=200000,
        froths_wide=0.06,
        froths_least=0.010,
        froths_far=0.0009,
        froths_from=(14.0, 34.0),
        sprays=(400.0, 5000),
        clots=(0.0, 0),
    ),
    # The sea at her foot as her stern rears out of it.
    "rears": dict(
        shot="rears",
        starts=-1.4,
        sea=True,
        moves=("after",),
        within=((-124.0, -9.0, -32.0), (-38.0, 15.0, 32.0)),
        seconds=6.7,
        cell=0.32,
        most=15e6,
        pools=[dict(box=((-124.0, -9.0, -32.0), (-38.0, 0.0, 32.0)))],
        fastest=25.0,
        torn=(0.6, 3.0),
        quick=(0.9, 3.4),
        rests=(1.0, 3.0),
        beats=4.0,
        halves=4.0,
        deep=4,
        rises=1.4,
        hollows=0.8,
        sheds=dict(near=1.8, low=-7.0, high=0.4, rate=1.6, lifts=80.0, steady=0.05),
        grows=4.0,
        told_to=24.0,
        faces=16000,
        frays=0.6,
        highest=0.5,
        drops_most=260,
        froths=420,
        froths_dense=64000,
        froths_wide=0.095,
        sprays=(200.0, 2600),
        clots=(0.0, 0),
    ),
    # Her stern's last plunge, the air it sheds and what comes up where it went: two shots' water.
    "stern": dict(
        shot="gone",
        starts=0.0,
        sea=True,
        moves=("after",),
        goes_on=11.2,
        within=((-114.0, -10.0, -38.0), (-26.0, 28.0, 38.0)),
        seconds=13.8,
        every=2,
        cell=0.35,
        most=15e6,
        pools=[dict(box=((-114.0, -10.0, -38.0), (-26.0, 0.0, 38.0)))],
        fastest=30.0,
        torn=(0.5, 2.6),
        quick=(1.0, 3.6),
        rests=(1.0, 3.0),
        beats=3.0,
        halves=5.0,
        deep=4,
        rises=1.6,
        hollows=1.0,
        sheds=dict(near=2.0, low=-8.0, high=0.4, rate=2.4, lifts=90.0, steady=0.05),
        # The sea closes over the place and heaves, and what air she still held comes up in it.
        wells=[
            dict(at=(-49.5, -2.0, -2.5), round=13.0, goes=6.0, open=(10.5, 11.0, 11.5, 13.4)),
            dict(
                at=(-53.5, -2.0, 1.5),
                round=3.5,
                goes=10.0,
                hard=9.0,
                open=(11.3, 11.4, 11.6, 12.2),
            ),
            dict(
                at=(-45.0, -2.0, -5.5),
                round=3.0,
                goes=9.0,
                hard=9.0,
                open=(12.3, 12.4, 12.6, 13.1),
            ),
        ],
        grows=4.0,
        told_to=24.0,
        faces=12000,
        frays=1.0,
        airs=(0.9, 2.8, 10.0, 2500),
        stands=(0.5, 1.3),
        lies=(0.04, 0.3),
        drops_most=260,
        froths=420,
        froths_dense=64000,
        froths_wide=0.12,
        sprays=(200.0, 2600),
        clots=(0.0, 0),
    ),
    # The sea through her side into the stokehold: thin through the seam, then the plate gives.
    "boilers": dict(
        shot="boilers",
        starts=1.54,
        waded=True,
        within=((56.62, TANK_TOP, -5.0), (59.06, -14.2, 9.1)),
        seconds=2.45,
        cell=0.03,
        most=18e6,
        faces=20000,
        # Till its jets have met they are plugs as wide as the holes they leave.
        spits=(0.44, dict(sprays=(12000, 2600), clots=(0, 0))),
        open=("z-",),
        solids=[
            # The guard of the well in the plates, and the fire buckets' shelf.
            ((56.74, TANK_TOP + 0.95, 0.97), (57.68, TANK_TOP + 1.03, 1.05)),
            ((57.62, TANK_TOP, 0.96), (57.7, TANK_TOP + 1.03, 1.04)),
            ((56.62, -17.25, 3.9), (56.9, -17.2, 4.7)),
        ],
        pools=[dict(box=((56.62, TANK_TOP, -5.0), (59.06, TANK_TOP + 0.05, 9.1)))],
        mouths=[
            # It spits aside first, at the wall and the boiler's front, and then all along.
            *seam(57.0, 57.06, (0.0, 0.3, -8.6), 0.5),
            *seam(57.06, 57.3, (-0.9, 0.9, -9.5), 0.0),
            *seam(57.3, 57.6, (0.0, 0.2, -9.0), 0.38),
            *seam(57.6, 57.84, (0.2, 0.8, -10.4), 0.2),
            *seam(57.84, 58.2, (0.0, -0.3, -9.2), 0.46),
            *seam(58.2, 58.38, (-0.3, 0.5, -10.2), 0.13),
            *seam(58.38, 58.62, (0.0, 0.1, -9.4), 0.33),
            *seam(58.62, 58.86, (0.6, -0.4, -9.4), 0.06),
            *seam(58.86, 58.95, (0.0, 0.3, -9.0), 0.42),
            dict(
                box=((57.3, -17.3, 8.8), (57.55, -16.3, 9.08)),
                goes=(0.9, 0.2, -8.6),
                white=0.6,
                rough=0.16,
                open=[(0, False), (0.3, True), (1.35, False)],
            ),
            dict(
                box=((57.25, -17.8, 8.75), (58.85, -16.3, 9.08)),
                goes=(0.0, 0.2, -7.4),
                white=0.5,
                rough=0.1,
                open=[(0, False), (1.35, True)],
            ),
        ],
    ),
}
