# The looks and the people close up

The look held to a baseline (GPU): 25 fixed shots across the fleet (`--list`) compared pixel
by pixel with the accepted ones in `looks/baseline` (tracked, in LFS). They are deterministic,
so a single pixel off by more than the tolerance marks a shot. Run it before and after any
change to what is drawn; look at `looks-out/sheet.png` and `looks-out/diff/`, and commit the
accepted shots with the change they show. A changed shot gets a line (pixels off, their box,
max delta, regions) and a close-up, `looks-out/close/NAME.png`: baseline | new | diff, at most
1200 px wide; look at that first, not the full frames. It builds the game first (`play`: the
pictures are `release`'s to the pixel, ADR 0360) and runs a copy, so you may build on meanwhile, and start it beside a film or a
playtest of the same `target/play` game, whose file it moves out of cargo's way;
`--exe PATH` takes the shots with a game already built, such as `main`'s. A ship's shots come from
one launch (`--shots`, ADR 0365), some three minutes for all 20; one that changed is taken again
alone, and that is the picture compared and accepted. `changed only after its ship's other shots`
says something new is kept from frame to frame: have `Renderer::forget_frames`,
`Dressing::forget` or `People::forget` forget it.
A new one goes in `SHOTS` (`tools/looks.py`): `--eye X,Y,Z,X,Y,Z` aims it from one place aboard
her to another, in her data's metres, where `--room` looks to her bow from a room's middle.

```sh
python tools/looks.py              # take, compare: ends on "looks: SAME" or "looks: CHANGED n of m" (a shot waits while the GPU has no place left)
python tools/looks.py --go-on      # a run cut off at a time limit: the shots it took of this very game kept, the others taken
python tools/looks.py --compare-only   # the shots kept in looks-out/now compared again (CPU, no game)
python tools/looks.py --accept     # the changed shots just taken become the baseline (looks/baseline); the same ones are left as they were
```

Every run of the game keeps its compiled shaders in `%APPDATA%\LastOneDry\shaders` (ADR 0334):
only the first after a change to a shader compiles, and its log says how many.

The people close up (GPU; ADR 0163): every seat's face, body, back, hands and wet clothes, and
since ADR 0570 its sashes (`sash_front`) and its worst poses (`sash_reel_side`, `jaw_reel`: reel,
shove, brace, fall, hang, swim, run; `_front`, `_side`, `_left`, `_back`), to compare before and after a change to them:

```sh
cargo run --profile play -p last_one_dry --example portraits -- OUT_DIR [only=close_day,hands] [seats=0,1]
```

With `clips=Stagger@0.3,Walk@0.5` it takes those moves at those seconds instead, from each of `turns=0.4,2.8`
(radians), the camera at `body=1.25,0.4` (metres up, metres high), `thrown=10,25` bending back and head (degrees).
