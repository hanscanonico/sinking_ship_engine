# 0060 — The client in parts, and its slow work off the window

Status: accepted (2026-12-09); revised by 0063, 0067, 0084, 0090, 0127, 0133, 0157, 0181

Summary: The client in parts, and its slow work off the window: her drawing prepared on a task, her shapes warmed, the game heard from its start

Changes: revises 0008 (the output and kit the process's), 0013 (view kick, exclusive fullscreen, the preset's bloom and clouds), 0020 (the game warms her shapes)

## Context

A technical review of the client found:

- `main.rs` held the whole window: a `Play` of some 45 fields and a 310-line frame, the shot
  mode beside it, and the examples reaching into it by `#[path]`.
- Dressing a ship held the window about 1.1 s (her body 0.4 s, her fittings 0.5 s, the model
  kit read anew each time): the menu stood still whenever another ship was picked.
- `ShapeWarmer` (ported for the game, ADR 0020) ran only in the tests and the load bench.
- Each match opened the sound card and decoded the kit anew; the menu was silent; an output
  device unplugged left the game silent for good (the stream's error was only printed).
- The view kick was a setting that did nothing; "Exclusive fullscreen" was borderless; the
  graphics preset turned off the indirect light's parts but not its bloom nor its clouds.

## Decision

1. **The client is a library** (`last_one_dry::run`) behind a two-line `main.rs`; its
   examples use it. `Play` is in parts: her drawing (`dressing.rs`: `Dressing`, what one ship
   draws; `Her`, what lives as long as a ship is shown), the match as the window sees it
   (`match_view.rs`), the window's own frame (`play.rs`), the developer's glue (`dev.rs`) and
   `--shot` (`shot.rs`, behind the dev feature).
2. **Her drawing is prepared off the window.** Its CPU half (`Prepared`) is made on a
   `shoal_jobs::Task`; its GPU half is sewn on the window once it is ready. The model kit is
   read once for the process. The ship shown stays until then; a match made waits for her
   drawing before it is shown.
3. **Her shapes are warmed as the game makes her match** (ADR 0020's `ShapeWarmer`, as C#'s
   MatchLoop did): `ahead` on the making thread before her bots' floors are made, the rest on
   a thread of its own from her first step, taken in between two steps by `Rest::by` at the
   latest. What is warmed is what her first reader would build: the match plays the same.
4. **The game is heard from its start** (revises 0008): one `audio::Audio` for the process
   owns the output, the kit (decoded on a thread as the game starts), the tune across menu and
   match, the menu's sea and wind, and the menus' sounds (Unity's UiSounds: a tick for a
   control pointed at or reached with the keys, a click for one pressed). `MatchAudio` is the
   match's mix only. `shoal_audio`'s engine opens its output anew from `update()` when the
   stream fails or the default device changes, the mix carrying on.
5. **The settings left over do what they say** (0013): the view kick kicks the eyes looked
   through (pitch and yaw: Shoal's camera has no roll); exclusive fullscreen takes the
   monitor's own mode at its size (`shoal_app::fullscreen`); the Low preset turns the bloom and
   the cloud layer off. The volumetric fog, its reprojection and transparent SSR have no switch
   in the renderer: `applied.rs` says so, and a test holds every governed part to one or the other.

## Consequences

- On the Titanic (8 seats, fast, CPU, `cargo run --release -p last_one_dry --example
  parting`), the tick she parts at (7696) took 65–93 ms cold and no longer stands out warmed;
  the tick after (7704) still takes 0.19–0.27 s warmed (0.24–0.48 s cold): what is left there
  is not her shapes. Warming her first minutes adds about 1.1 s to making her match, on the
  making thread, behind the menu.
- Bloom at 0 still runs its passes, and the fog is drawn at every preset: skipping them is the
  renderer's to offer.
- A playtest or the looks see her drawing a few frames after the ship is asked for; `--shot`
  dresses her at once.
