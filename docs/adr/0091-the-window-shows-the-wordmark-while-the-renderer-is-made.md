# 0091 — The window shows the wordmark while the renderer is made

Status: accepted (2026-12-11); revised by 0092, 0147

Summary: The window shows the wordmark while the renderer is made: an engine's splash (`shoal_render::Splash`, a colour and a picture presented as the GPU is opened), the game's the menu's wordmark where the menu draws it, and the window opened as the settings have it, so no blank window and no jump to the whole screen four seconds in

## Context

A renderer's pipelines are some three and a half seconds of shader compiling on the laptop
(DXC, one pipeline at a time: ADR 0090 left it). The window is opened before them and shows
nothing until the game's first frame: a blank window of 1600 by 900 for four seconds, then,
as `Play::init` applies the settings, the jump to the whole screen with the menu.

Since ADR 0090 the flow is made before the window, so the settings and the language are
known when the window is opened.

## Decision

1. **The engine shows a splash** (`shoal_render::Splash`, `AppConfig::splash`): as soon as
   the GPU is opened and before the renderer is made, `Splash::show` configures the surface
   as the renderer will, clears it to a colour and draws one picture over it, with one small
   pipeline (`shaders/splash.wgsl`: the fullscreen triangle through a viewport of the
   picture's place). The picture is the caller's, asked for the window's size once the
   window is (`SplashDraw`): RGBA bytes and where its corner stands, or the window's middle,
   shrunk to fit. None by default: an app without one opens as before.
2. **The game's is the menu's wordmark where the menu draws it** (`game/client/src/splash.rs`):
   `menus::wordmark` laid out by the UI at the window's scale and drawn on the CPU
   (`shoal_ui::soft`, as `hud_shots` does) over the splash's colour, cut to its corner of the
   window. The menu's first frame puts the sea and the ship behind a wordmark that does not
   move. In the settings' language.
3. **The window is opened as the settings have it** (`AppConfig::fullscreen`): the whole
   screen from the start unless they say a window, so there is no jump four seconds in. A
   scripted run's stays a window, as `ApplySettings` leaves it; an exclusive screen is still
   taken in `Play::init`, from borderless.

## Consequences

- Seen on the laptop: the wordmark on the whole screen in the first screen grab, 1.2 s
  after the game is started; the menu behind it at about 5 s, the wordmark's words on the
  same pixels in both (their box 56..476 across at 1600 by 900).
- Cost: 61 to 66 ms on the window's thread before the renderer (the typefaces read, the
  wordmark drawn, DXC loaded for one small shader, one frame presented). The renderer is
  ready no later by more than the runs differ: 4.30–4.88 s against 4.26–5.11 s over six
  starts each in turn.
- The window's thread still makes the renderer in one go and takes no message for those
  seconds: the splash stands, but the window does not answer (a click, a move). Making the
  pipelines over several frames, or off the thread, is not done. (Done since: ADR 0092.)
- A shot (`--shot`) opens no window and shows none. A playtest's window shows it too.
- Tested on the CPU: where a picture stands (its place, the middle, shrunk to fit, never
  past the window), a picture's bytes against its size, the sRGB curve; the game's wordmark
  drawn at four window sizes, its edges the splash's colour, the same each time; naga
  validates `splash.wgsl` with the rest.
