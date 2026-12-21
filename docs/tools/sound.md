# Her sound

Her sound (CPU, no sound card; ADR 0176): a match of bots as one seat hears it, written to a
WAV, its levels and rooms printed each 5 s, its captions (ADR 0187) tallied at the end:

```sh
cargo run --profile play -p last_one_dry --example listen -- listen-out/a.wav --ship=titanic --seed=5 seat=2 from=0 to=120 [night] [mono]
```

Her engine, pours, fires, steam, glass, gulls, thump, breaths and the score's layers are files
made by `python tools/make_sounds.py` (numpy; ADR 0178, 0180, 0182, 0188): change them there.
Levels are in `assets/audio/soundkit.json`, read at run time.
