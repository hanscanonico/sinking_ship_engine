# The owner's replays, reports and blinks

A bug the owner saw in a match: their replays are in `%APPDATA%/LastOneDry/replays` (newest
last by name). Check it on the CPU first, then open it at the moment on the GPU, paused:

```sh
cargo run --profile play -p bots --example replay_check -- FILE.replay --seat 0   # every tick checked, the seat traced
cargo run --profile play -p bots --example replay_check -- FILE.replay --dump-at 01:01.5 [--seat 0]   # the match then as JSON on stdout: pose, her pieces, seats, bots' intents, with --seat the props near it (A..B --every K, tick:N)
last_one_dry --replay FILE.replay --at 01:01.5 --seat 0 --drive "wait 2; key space; wait 0.5; key space; shot a.png; quit"
```

A bug the owner filed from inside the game (F8, ADR 0205): each is a folder in
`%APPDATA%/LastOneDry/reports` (newest last by name), with `report.md` (their words, where the
game stood, and the `replay_check` and `--replay --at` lines for its moment), `shot.png` (the
frame they saw), `match.replay` (the match up to then) and `log.txt`. Read the report and look
at the shot first, then start from its replay as above.

A `--replay` script runs by the wall clock from the moment the replay is shown. In Git Bash,
write paths inside `--drive "…"` as `C:/…`: they are not converted there.

The owner sees things blink (GPU, ADR 0145): `tools/flicker.py` films the replay in 30 s
chunks and lists every blink, meaning a block that leaves what the frames on either side agree
on for 1 to 3 frames. Each comes with its time, kind, share, box, the seat's state, a
close-up (`flicker-out/close/`) and a repro line. Each blink is said to be a patch, edges
shimmering, or the eye: a bot's facing zigzagging flips a replay's whole picture. It ends on
"flicker: NONE" or "flicker: N episodes". Copy `flicker-out/report.json` aside before a fix and
hold the run after it to that copy with `--against`. A replay made on older data needs `--exe`
from a worktree built at its commit.

```sh
python tools/flicker.py [FILE.replay] [--seat 0 --from 0:30 --to 1:30 --time night]   # the newest replay by default
python tools/flicker.py --buffers          # each light blink filmed again under `view grid`: the buffers blinking at its frames
python tools/flicker.py --against before.json   # each kind's seconds blinking before and now, gone, new
python tools/flicker.py --frames DIR --start 0:14   # frames already filmed (CPU)
```
