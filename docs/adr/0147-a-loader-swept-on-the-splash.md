# 0147 — A loader swept on the splash

Status: accepted (2026-12-14); extended by 0607

Summary: A loader swept on the splash: `Splash::show` keeps the window's surface (`Showing`) and the window's thread presents it again every 16 ms while the renderer is made for that surface (`Renderer::for_surface`, given it by `set_surface`); a picture's `SplashBar` is drawn by a shader of its own, a lit stretch crossing it every 1.4 s; the game's is "Loading" and a gold bar as wide as the wordmark's rules, under the tagline

Changes: revises 0091 (the splash moves), 0092 (the surface held by the window's thread while the renderer is made)

## Context

ADR 0091 put the menu's wordmark on the window while the renderer is made, and ADR 0092 made
the renderer on a thread of its own so the window answers meanwhile. What the window showed
was still one picture, presented once: the wordmark in its corner over a dark field, still
for the three to four seconds of shader compiling. The owner read it as a black screen that
had hung, and asked for a loader.

## Decision

The splash shows a loader, moving, until the renderer is made.

- `shoal_render::Splash::show` keeps the window's surface (`Showing`), configured as the
  renderer will have it, instead of presenting once and leaving it in the context. The
  window's thread presents it again every 16 ms or so while it waits for the renderer
  (`App::sweep_splash`), on the device and queue it shares with the renderer's thread.
- A splash picture may carry a bar (`SplashBar`: a box in the window's pixels, a track
  colour and a sweep colour). A shader of its own (`splash_bar.wgsl`) draws it each frame: a
  lit stretch a third of its length crossing from off its left end to off its right, eased,
  every 1.4 s (`SWEEP_SECONDS`). A bar that does not stand whole in the window is left out.
- The renderer is made for the surface held elsewhere (`Renderer::for_surface`, its size and
  format from the surface's configuration), never touching the surface while the splash
  presents to it; once made, `App::take_renderer` gives it the surface (`set_surface`) before
  sizing it to the window. Without a splash, or where the splash gave no first frame, the
  renderer configures the surface itself as before (`with_config`).
- The game's loader is the menu's look: "Loading" (translated) in the menus' serif under the
  tagline, and under it a 3 px bar as wide as the wordmark's gold rules, its track a fifth
  gold over the splash's colour, its sweep the gold.

## Consequences

- The window moves from its first frame to the menu's; nothing reads as hung.
- No time lost making the renderer: eight starts in a row on the laptop had it made in
  3.4–4.3 s (`shoal: renderer made in`, printed now), as ADR 0092 found; side by side with the
  sweep switched off, 4.5–8.3 s against 3.9–6.4 s, five each, under other sessions' load. No
  present took over 40 ms.
- The renderer's thread compiles beside the presenting: the splash's own pipelines are made
  before that thread starts, so DX12's one DXC compiler is never called by both (ADR 0093).
- A resize in the making still stretches the last frame (ADR 0092): the surface's frames
  fail while it is outdated, and the renderer takes the window's size when it comes.
- Not done: the game's first frame (`init`, half a second on the window's thread) still
  holds the last frame of the sweep still.
