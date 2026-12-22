# 0013 — The settings do what they say

Status: accepted (2026-12-06); revised by 0060, 0063

Summary: The settings do what they say

## Context

The flow (`game/client/src/flow.rs`) keeps the shell's `GameSettings` and the settings screen,
and asks the window to `ApplySettings`, but the window applied only the field of view and the
window's mode: the volumes, the look, the time of day, vsync, the frame cap and the keys' rows
were saved and did nothing. The mix also summed past full scale now and then (ADR 0008), and
the menu drew whatever ship the command line named, from a fixed camera.

## Decision

- **Where the mappings live.** Pure, CPU-tested functions: `applied.rs` (the look's turn and
  invert-Y, the sun of the time of day, vsync and the cap), `audio::bus_volumes`,
  `bindings.rs` (the keys), `menu_view.rs` (the menu's camera). `main.rs` only calls them.
- **Volumes**: master → Shoal's `Master` bus, music → `Music`, effects → `Sfx`, `Ambience` and
  `Ui`, linear as Unity's, ramped over 50 ms. Set as a match's audio is made and on every
  `ApplySettings`.
- **A master limiter in `shoal_audio`**: every mix leaves `Mixer::render_to` through a stereo
  peak limiter (no look-ahead: instant attack to exactly the ceiling, 200 ms release; −0.3
  dBFS ceiling). Nothing the voices sum to clips; a mix under the ceiling passes bit for bit.
- **The sun**: the settings' time of day is `drawing::dusk::sky` at the tick shown — the
  afternoon's sun (38°, high astern to port) or the dusk's, low off her port bow, going down
  as her sinking comes on (`Seen::end_tick`, read on the match thread). `--sun` still sets the
  height; `[`/`]` still nudge it. Only the sun's height and bearing are applied: the dusk's
  haze and exposure limits are not yet Shoal's to take.
- **Vsync and the frame cap in `shoal_app`**: `AppConfig::{vsync, max_fps}` and
  `Ctx::{set_vsync, set_max_fps}`. Vsync is the surface's present mode (`AutoVsync` /
  `AutoNoVsync`, `Renderer::set_vsync`); the cap sleeps before a frame that would come early,
  its deadlines on a grid (`FramePacer`).
- **The keys** are the Unity game's KeyBindings: one choice per action over the game's keys,
  swapped with the action shown with it, kept as `key_bindings.json` beside the settings.
  The flow owns them; a key row waiting takes the next bindable key or button the overlay
  hears (`Press::Bind`), Escape stops the wait. The local seat's wish and the pause read them.
  The refusal of a view switch on a replay's key is left out until replays play here.
- **The ship behind the menu** is the menu's: the flow asks for `Effect::ShowShip(config)`
  at the start, when the menu's ship changes, and when the menu comes back over a match of
  another ship; the window dresses her and draws her from the menu's drifting camera
  (`shell::main_menu::eye_over`) while no match is shown.

## Consequences

- Picking another ship on the menu dresses her on the window thread (seconds on the
  Titanic): the menu stands still meanwhile. Dressing on a task is left for later.
- The window's mode is applied only when changed on the settings screen, not at the start.
- Her panes' daylight is set for the sun as she is dressed; a time of day changed later
  relights the sky and the sun, not her panes, until she is dressed again.
