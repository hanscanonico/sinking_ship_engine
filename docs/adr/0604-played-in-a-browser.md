# 0604 — Played in a browser

Status: accepted (2026-12-29)

Summary: the whole game runs on a web page, in Chrome or Edge, by WebGPU (`python tools/web.py`, `./play web`): threads, clock and files come from a new crate `shoal_os`, std's natively and a page's in a browser; the game lives in a worker with the canvas, the page (`game/web/page`) keeps the keys, the pointer, the speaker, the sockets and what is saved; `game/web`'s `pack` makes the files it fetches (326 MB); nothing is hosted anywhere yet

Changes: revises 0118 (item 8: there is a browser build), extends 0560 (the GPU timed without waiting), 0559 (no indirect draws in a browser)

## Context

The game ran on Windows, Linux and a Mac, each time after a download and an install. A page needs neither. The engine used
std's threads, files and clock, winit, cpal, gilrs and tungstenite, and a browser has none of them: a page's own thread
may not wait, a GPU's objects belong to the worker that made them, and no pixel can be waited for.

## Decision

- **`wasm32-unknown-unknown` with threads, and wgpu's WebGPU.** Not Emscripten, which wgpu's WebGPU does not run on, nor
  WebGL, which has no compute shaders. Threads need std built again with atomics, which the pinned stable toolchain does
  when told `RUSTC_BOOTSTRAP=1`, for this build alone.
- **`shoal_os`** gives threads, a clock and files under std's own names: natively it *is* std. In a browser a thread is a
  worker, reused after; a file is fetched as it is read and unpacked; what is written under `/home` (settings, the
  logbook, replays) is kept by the page in IndexedDB. Crates that run in a match use it instead of `std::{fs, thread, time}`.
- **The game is a worker's.** It may wait there, as its pools and locks do, and it draws on the canvas given to it. The
  page passes on what is pressed and asks for frames. `shoal_app` is in two halves (`desktop.rs`, `web.rs`) over the same
  `running.rs`.
- **The heap is ours** (`shoal_os::heap`). std's in a browser is behind one lock that spins, held while memory grows and
  while a block is copied, and every thread's every allocation waits there. Each thread keeps pieces up to 32 KB of its
  own and passes them on by the handful; larger ones are std's, aligned to 16, or a baked file is copied whole to be read.
  2 GB is asked for at once: growing stops every worker.
- **Pipelines are compiled side by side by the page's script** (`pipelines.js`). A browser compiles one asked for plainly
  on its GPU's only thread, and every texture waits behind it. wgpu has no other way to ask, so the script asks for it, and
  each stands in for itself until it is made.
- **Each batch is a draw of its own.** A browser has no multi-draw: wgpu makes each an indirect draw, checked apart, and an
  Intel UHD hung on them in its first frame. So nothing is culled by last frame's depth (ADR 0559) in a browser.
- **The files are packed** by LZMA, two thirds of what deflate makes of them, textures at 1024 texels a side at most, the
  small ones in one file. The film's water is 230 MB, so a page has no intro.
- **A photo is a download**, taken from the canvas; a report (F8) has its words and no picture.
- **CI holds it** (`tools/web.py check`): nothing else builds the browser's half of a crate. Its clippy also refuses by
  name what std offers and a browser has not (`game/web/lint/clippy.toml`): such a call compiles, and fails only as it is
  played. The day this was merged, main had gained five files of them.
- **No path of the maker's machine is in it**: it is built as what ships is (`SHOAL_SHIPPED`), and its zip carries the
  crates' notices.

## Measured

Chrome 159, Windows, 1600x900, one laptop (RTX 5070, Intel UHD) with a screen of 165 Hz, files from the same machine:

| | RTX 5070, High | Intel UHD, Low |
|---|---|---|
| from Play to the menu | 18 to 28 s | 21 s |
| steamer, a match | 123 to 165 frames a second | 12 to 32 |
| Titanic, a match | 110 to 115 | 13 |

With the pipelines compiled one after another the menu took 65 and 82 s. The heap, on the Titanic:

| | std's | ours |
|---|---|---|
| she is ready, after the menu | 18 and 28 s | 6 to 9 s |
| from 5 to 10 s into a match, one frame in twenty over | 94 and 104 ms | 14 ms |
| walking on her | 66 to 94 frames a second | 108 to 156 |

The game's memory was 2.4 to 2.8 GB at the menu, 3.0 after two Titanic matches, and 3.3 to 3.4 from the tug on (other seats:
the people are read anew), level there over a third Titanic match, and over nine ships chosen in turn. 4 GB is all a page can
have.

A match played in Chrome (88 s on the tug) was played again by the desktop's `replay_check`: every digest the same. Two
browsers played an online match together on a local server. A match on the tug was played to its results.

## Left

- **It is hosted nowhere**: the owner decides that. itch.io takes the zip (`tools/web.py zip`), with its "SharedArrayBuffer
  support" ticked; whoever else hosts it sends the two headers `tools/web.py serve` does. A page online plays only on a
  server of its own build and data (ADR 0118).
- **A laptop with two GPUs gives its browser the small one**, and a page cannot ask for the other on Windows
  ([crbug.com/369219127](https://crbug.com/369219127)). The page says so, and how to change it. On an Intel UHD the game can
  be played, not well: Low already draws at 800x450 there, and the desktop's game is as slow on it (ADR 0560).
- Firefox and Safari, a pad, and a real speaker were not tried; nor was a slow connection, on which 326 MB is a wait.
- `atomics` as a target feature is a warning in rustc, said to become an error: see to it when Rust's pin moves.
- A page closed in the middle of a match keeps no replay of it.
