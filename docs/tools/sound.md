# Her sound

Her sound (CPU, no sound card; ADR 0176): a match of bots as one seat hears it, written to a
WAV, its levels and rooms printed each 5 s, its captions (ADR 0187) tallied at the end:

```sh
cargo run --profile play -p last_one_dry --example listen -- listen-out/a.wav --ship=titanic --seed=5 seat=2 from=0 to=120 [at=X,Y,Z] [night] [mono]
```

`at` stands the ears at a place of hers (her space, metres), whatever the seat does.

Her engine, pours, fires, steam, glass, gulls, thump, breaths and the score's layers are files
made by `python tools/make_sounds.py` (numpy; ADR 0178, 0180, 0182, 0188, 0322): change them there.
Levels are in `assets/audio/soundkit.json`, read at run time.
