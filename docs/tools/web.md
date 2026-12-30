# The game in a browser

ADR 0604. Built, packed and served on this machine, at <http://localhost:8390/>:

```sh
python tools/web.py                  # build, then serve; with --open, as ./play web, its window opens too
python tools/web.py build --no-pack  # the program and the page only, 1 to 2 minutes: the files packed before are kept
python tools/web.py serve            # what is built
python tools/web.py zip              # dist/LastOneDry-web.zip, held to itch.io's limits (needs cargo-about)
python tools/web.py check            # clippy on what a browser runs, as CI does
```

Once: `rustup component add rust-src`, and the `wasm-bindgen` that the tool
names when it is missing (on Windows its `ring` needs a C compiler: `CC_x86_64_pc_windows_gnullvm`).

The command line goes in the address: `?play&ship=tug&seats=8` is `--play --ship tug --seats 8`. The log is in the
browser's console. Settings and replays are in its IndexedDB (`last-one-dry`); a private window forgets them.

## Trying a change

- **Which GPU**: on a laptop with two, Chrome takes the small one, on which the game picks Low. Windows' Settings, System,
  Display, Graphics gives Chrome the other, and so does `--force_high_performance_gpu` as Chrome starts: `./play web`
  opens a window so, its settings and replays kept in `target/web/browser`, apart from the owner's Chrome.
- **It takes no place among the scripted runs** (ADR 0290): see first that the owner is not playing. It asks 4 GB.
- **By a script**: Chrome headless draws and plays it (`puppeteer-core`, with `--mute-audio`). Click `#play`, wait until
  `#cover` is hidden, then send keys and clicks. `--disable-frame-rate-limit --disable-gpu-vsync` to time frames.
- **A GPU that hangs** resets the driver for the whole screen: find the pass with few runs, not many.
- **The sim** is held to the desktop's: a replay saved in the browser goes through `replay_check` (`docs/tools/replays.md`).

## What breaks it

- `std::{fs, thread, time}` in a crate the game runs: they compile and fail there. Use `shoal_os`. So do
  `recv_timeout` and `wait_timeout_while`, which ask std for the time (`shoal_os::received_within`), and `image::open`.
  The check refuses each by name (`game/web/lint/clippy.toml`): add there what it let through.
- A GPU object sent to another thread, or a result of the GPU's waited for (`device.poll`): neither can be there.
- WGSL that naga takes and Chrome does not: `*` mixed with `^` without parentheses, for one. Only a run in Chrome tells.
- A picture or a file the game opens and the packer does not know: `SHIPPED` in `game/web/src/bin/pack.rs`.
