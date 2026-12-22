# 0290 — Scripted runs beside the owner's game and each other, unseen

Status: accepted (2026-12-19); revised by 0313, 0346, 0349

Summary: Scripted runs beside the owner's game and each other, unseen: the lock in two sides, a seat for the game played by hand and three places for scripted runs; a run that finds the seat held or takes a later place shows no window, takes no focus, cursor or pad, opens no sound card, gives way on the processor and says `beside …` in its logs; `--alone` for what is timed, `--unseen` for any run

Changes: revises 0070 (one process at a time; the lock's one side)

## Context

ADR 0070 let one GPU process run at a time: a second game ended with exit 3. That kept frame
times and playtest logs meaningful, and it stopped work twice over. While the owner played,
no session could take a shot, run a playtest or film a replay: `looks.py` waited its 15
minutes and failed, the rest failed at once. And sessions waited on each other, one run at a
time, though most runs prove what happens and what is drawn, not how long a frame took.

Lifting the lock alone would not do. A scripted run opens a window on the owner's screen and
takes the focus from their game; it sounds on their speakers; it reads their pad and shakes
it (the app shell starts as focused, and a window that never had the focus is never told it
lost it); it asks for the cursor; and its frames are neither synced nor capped, at the same
priority as the game played.

## Decision

1. **Two sides to the lock** (`game/client/src/gpu_lock.rs`). A game played by hand takes the
   seat (`last_one_dry.seat.lock`): one at a time, whatever scripted run is on. A scripted run
   (`--drive`, `--autopilot`, `--shot`, `--frames`, `--grab`, `--record`) takes a place on the
   bench: three places, the first ADR 0070's own file (`last_one_dry.gpu.lock`, then
   `.gpu.1.lock`, `.gpu.2.lock`), so a build from before this still takes turns with the
   first. Each holder writes who it is beside its lock, as before. `SHOAL_GPU_LOCK=seat|bench`
   names the side over the arguments (a bot watched by the owner is theirs: `seat`); `0` still
   skips the lock.
2. **A scripted run that is not alone goes unseen.** One that finds the seat held, or takes
   a place after the first, is told whom it runs beside and:
   - shows no window and takes no focus (`AppConfig::unseen`: the window made invisible and
     inactive, never the whole screen), nor the cursor, nor the pads (the shell starts
     unfocused, so pads are skipped and never shaken);
   - opens no sound card (`AudioEngine::silent`; the cues are still taken and counted);
   - gives way on the processor (the process below normal priority);
   - says so: `beside …` on its first line, in the game's log, and as a `beside` record in
     the playtest's log, which `tools/log.py`'s summary repeats.
   `--unseen` asks for the same of any run.
   Windows asks a window not shown for no redraw, so the shell steps an unseen run from its
   own loop (`about_to_wait`).
3. **What is timed runs alone.** `--alone` takes the first place only if every other place
   and the seat are free, and while it runs no other scripted run starts (exit 3 either way,
   naming the holder). Frame times, `PROFILE=1`, slow frames and benches are meaningful only
   so.
4. **A fourth scripted run ends with exit 3**, as a second did: `looks.py` and the tools that
   wait on that code wait as before. Three, because each holds 2 to 3 GB of memory.
5. **A replay takes no place** (ADR 0244, revised here): it shares the GPU, unseen only with
   `--unseen`; with `--alone` it takes the first place as any timed run.

## Consequences

- The owner's game always starts, and a session's shots, playtests and films go on while it
  is played, without a window, a sound or a shake of the pad on the owner's side.
- Sessions' runs go side by side. A run beside another is slower, and its slow frames are not
  its own; its log says which runs those were.
- The first scripted run is told nothing of a run that joins it later, nor of a game the
  owner starts after it: it stays on screen (behind the game) and at its priority. A run that
  must not be joined says `--alone`.
- Looks shots are compared pixel by pixel and do not depend on time, but a shot taken beside
  a heavy load has flipped before (`freighter-flooding`): a shot changed while beside another
  is taken again alone before it is believed.
- The shipped build takes no lock (ADR 0070): played from a package, the owner's game is not
  seen by a run.

## Tried

On the owner's machine (RTX 5070 Laptop, Dx12), a playtest beside a bot's game standing in
for the owner's (`SHOAL_GPU_LOCK=seat`): the playtest said whom it ran beside, showed
nothing, took its shot of the boat deck whole and ended by itself (328 frames in 8 s, median
24 ms). The game beside it had a median of 8.7 ms a frame and a worst of 36 ms over its 40 s,
some 10 of them shared: what the run costs the game played is not measured apart yet, nor is
it tried with a person's hand on that game. An earlier try ran beside another session's film
(a build from before this), in the second place, as meant.
