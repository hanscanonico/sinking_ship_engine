# Her sound

Her sound (CPU, no sound card; ADR 0176): a match of bots as one seat hears it, written to a
WAV, its levels and rooms printed each 5 s with the score's layers, the moments the score marks as
they come, and its captions (ADR 0187) tallied at the end:

```sh
cargo run --profile play -p last_one_dry --example listen -- listen-out/a.wav --ship=titanic --seed=5 seat=2 from=0 to=120 [at=X,Y,Z] [night] [mono] [only=NAME,NAME]
```

`at` stands the ears at a place of hers (her space, metres), whatever the seat does. `only` plays
one part of the mix alone, to weigh it: cues and kept sounds by their names in `soundkit.json`,
`music` the score, `beds` the beds. A match must keep its limiter for its great moments (ADR 0352): a tenth of
a second at −0.3 dB is one at the limiter, and 1 to 2 % of them is right.

The same match gives the same bytes: a change that means to change nothing is held to it, with the WAV
before and after through `cmp` (ADR 0574).

`listen -- OUT.wav film` writes the intro's sound instead, from its card to its end.

Levels, distances and which files a cue draws from are in `assets/audio/soundkit.json`, read at run
time. The files are made by four tools, each the same sound on every run; change them there:

| Tool | Makes | Needs |
| --- | --- | --- |
| `tools/make_score.py` (ADR 0351) | `music/`: the theme, the match's layers, the menu, the cues, the film's acts | [VSCO 2 CE](https://github.com/sgossner/VSCO-2-CE) cloned (2.3 GB), `soundfile` |
| `tools/make_foley.py` (ADR 0352) | steps, blows, water, her engine, groans, the ice, two beds | the same, and a folder it fetches FSD50K's clips into, `soundfile` |
| `tools/make_film_sound.py` (ADR 0370) | `film/`: the intro's effects, a track a shot, laid to its reel | what `make_foley.py` needs |
| `tools/make_sounds.py` (ADR 0178) | the heart, glass, gulls, dynamos, straining plates, her lifts | numpy |

```sh
uv run --with numpy --with soundfile tools/make_score.py ORCHESTRA [NAME...]
uv run --with numpy --with soundfile tools/make_foley.py RECORDINGS ORCHESTRA [NAME...]
uv run --with numpy --with soundfile tools/make_film_sound.py RECORDINGS ORCHESTRA [SHOT...]
```

When a shot of the intro is made longer, or something in it moves, make its track again, and the act
of the score over it (`film_a` to `film_d`): both read their moments out of the reel
(`tools/film_reel.py`).

A new recording's author goes in `assets/audio/SOURCES.md`, and only CC0 ones are taken.
