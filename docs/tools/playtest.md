# Playtesting

Playtesting (GPU; beside the owner's game or another run it goes unseen, ADR 0290): the game
played by a script or by a bot in your seat, with screenshots and a JSON-lines log of state and
events (body changes, feed, banners, slow frames, the shots written, the results). Script
commands are listed at the top of `game/client/src/playtest/mod.rs`; examples in
`scripts/playtests/`.

```sh
last_one_dry --drive scripts/playtests/walkabout.txt           # a script plays seat 0
last_one_dry --drive "move 0 -1; wait 3; shot a.png; quit"     # or commands inline
last_one_dry --autopilot --drive scripts/playtests/autopilot.txt --speed 3   # a bot plays it, 3x pace
#   --log FILE (default playtest-out/log.jsonl, `-` stdout), --quit-after S, --ship, --seed, --seats,
#   --time afternoon|dusk|night (over the settings'); `last_one_dry --help` lists every switch
last_one_dry --menu --drive scripts/playtests/flow.txt --autopilot --speed 4   # from the menu, by its buttons
```

- Press the UI by its words, not by place: `press Settings`, `press Watch replay`; `labels` logs
  every word on screen and where it would press; `until Menu 900` holds the script until the words
  show. Words match from a word's start, any case ("play" never presses "Replays").
- `fight` chases and shoves the nearest dry seat; `chaos` mashes random inputs; `outside` and
  `camera X Y Z TX TY TZ` put the free eye somewhere for shots.
- Once a script holds a key (`hold_key`), the keys drive the seat through the player's bindings;
  the real mouse's movement is then left out, so the owner's hand on it does not turn the look.
- A playtest keeps fresh settings of its own, in English (`playtest-out/settings`, wiped at each
  start; or `--settings DIR`): it never touches the player's. Matches started from its menu are
  recorded into that folder's `replays/`.
- A playtest sounds on the owner's speakers: unless the sound is what is tested, run it with
  `SHOAL_AUDIO=silent` (no sound card opened; the cues are still taken and counted in the log).
- A playtest draws on High whatever the GPU (ADR 0560): for another preset, `--settings DIR` with a
  `settings.json` holding `{"quality": 0}` (0 Low, 1 Medium, 2 High). `SHOAL_LOW_POWER=1` runs it on
  the laptop's integrated GPU, to see the game on a weak one.
- Each `shot` written is a `shot` record (and a `playtest … shot: PATH` line); one never written
  is a `shot failed` record, and the run ends on `shots: N of M written` (ADR 0303). Read a
  picture only once its `shot` line says it is there.
- A graphics glitch: see which buffer holds it (ADR 0136). `--view grid` (or a script's `view
  grid`, or F3 in the window) tiles them all, each named: scene, stops (light in stops from
  middle grey), depth, normals, roughness, occlusion, bent, reflections, bounce, contact,
  motion, reactive, sea_mask, local, bloom; `--view NAME` / `view NAME` one alone, `view off`
  the frame. `last_one_dry --shot a.png --view grid --outside` needs no match.
- Exit 1 at once, `a shader is broken`: the file, line and word at fault follow (ADR 0444).
- No place left, or no memory for another run (exit 3; a Titanic takes 6.5 GB, any other ship
  3.5, and 3 more are kept for all else, ADR 0346)? `--wait 300` looks again for up to 300 s, `--alone` or not
  (ADR 0313): no loop around the game is needed. A wait and the run after it must both fit in
  what the shell command may last (600 s in the foreground), or the run is killed partway and leaves
  a short log that reads as a result: wait for that less the run's length, or start it in the
  background with no `timeout`. Trust only a run that ended with exit 0.
- `PROFILE=1` adds the cause of any frame over 40 ms (and the sinking view's parts over 20 ms).
- A change to a shader, tried and judged: no build and no second film (ADR 0648). `--shaders
  old=DIR,new=DIR` beside `--drive` takes each `shot PATH.png` by each folder's `.wgsl` files too,
  as `PATH.old.png` and `PATH.new.png`, all of the one moment: what differs is the shaders. A
  branch's own folder is `shoal/shoal_render/src/shaders`; main's, as files: `git archive
  origin/main shoal/shoal_render/src/shaders | tar -x --strip-components=4 -C playtest-out/old`
  (the folder made first). Give as many as there are tries. A run has as many shots of a moment
  as are written one after another: `at 77; camera …; shot a.png; camera …; shot b.png`.
  - The build must be one whose Rust gives those shaders what they read: a change to both is built.
  - What steps the water or comes after the scene (the sea's waves and wakes, the ripples, TAA,
    the tonemap) is the build's: a folder that changes those says `NOT SHOWN, build it to see: …`.
  - A `shot` is a still: how a change moves or blinks is seen in a draft film, below, once it is
    chosen.
- Filming (ADR 0121): `--record DIR` gives every frame the same length of the run's own clock
  and steps the match to it, so the frames play back smooth; the script's `rec NAME` / `rec
  off` save them (`DIR/NAME/`), `glide S X Y Z TX TY TZ`, `track SEAT`, `pace X`, `hud off`
  and `fov DEG` shoot them; `put SEAT X Y Z` stages a seat. To see a change move, add `--draft`:
  each frame drawn once, as the window shows it, not 17 times, so a clip takes about a fifth of
  the time (ADR 0318; compare a draft with a draft); and fast-forward at `pace 50`, after `hud
  off`: from `pace 4` a draft's frames not saved are then not drawn (ADR 0371), so leave a second
  or two at `pace 1` before `rec` for foam and wakes to gather. One script
  filmed twice gives the same film, its water too (ADR 0319), so what differs between main's and
  a branch's is the change: keep the script and its paces the same. A replay films too
  (`--replay F --at T --record DIR`; time its script by `wait`, slow motion by `--fps 75`).
  What the run sounds like goes beside the frames, as `DIR/NAME/sound.wav`.
  `python tools/trailer.py scripts/trailers/NAME.json` cuts a trailer from the shots (Pillow,
  ffmpeg from imageio-ffmpeg); the shots' scripts are beside it (`epic/shoot.sh` films the
  trailer's, `social/shoot.sh` the short tall videos, `teasers/shoot.sh` the jokes, two a day round the launch; what is drawn over them, error windows to a satnav, is
  `tools/trailer_cards.py`). To find what to film, `film_scout` (an
  example of `bots`) plays hard bots' matches into replays, each with its hits, throws and breaks
  listed by the second; film one through any seat's eyes with `--replay F --at T --seat N`, two
  runs at a time (three at 1080x1920 fill 8 GB of video memory and slow each other).
- Look at pictures with `python tools/sheet.py PICTURE... [--out FILE]` (ADR 0603), then read the
  sheet it names (`playtest-out/sheet.jpg` if not told): files, globs or folders of frames, each
  named, as large as one read shows them.
  - Two films in step, one under the other: `playtest-out/{old,new}/rec/eyes#39,41,60`. `#60-90/10`
    takes every tenth frame, `#60-/10` to the end; a folder alone gives 12 spread over it.
  - A part, enlarged up to 4 times: `a.png@500,450,1300,900` (left, top, right, bottom; or shares,
    `@0.2,0.25,0.65,0.65`); `--crop` for the same part of every picture.
  - `--bare` leaves the names off: for blind reviewers, who must not read which build is which.
- The intro film, whole or a shot at a time: `docs/tools/film.md`.
- Read the log with `python tools/log.py [--log FILE]`: a summary (kinds, banners, body, results,
  slow frames, shots, problems); `--kind feed,banner --seat N --from 1:30 --to 2:00 --grep TEXT`
  list records, `--fields a,b`, `--json`, `--limit N` (50; `--last` the latest).
- A state record holds `ev`, the exposure its frame was metered to (EV100; `--kind state
  --fields ev,feet`): about 15 on a sunlit deck, 6 to 8 in her rooms by day, 0 at night. Its
  `buttons` are what the seat is given: shove 1, brace 2, jump 4, grab 8. Its `camera`
  is where the frame was drawn from, in world metres (`every 0.01` writes one each tick).
