# 0092 — The renderer made off the window's thread

Status: accepted (2026-12-11); revised by 0147

Summary: The renderer made off the window's thread: `shoal_app` makes it on a thread of its own and the window's loop takes it when made, so the window answers through the seconds of shader compiling (silent 0.25–4.8 s before, answering from 0.7 s); what is pressed meanwhile presses nothing

Changes: revises 0091 (the window answers while the renderer is made)

## Context

ADR 0091 put the wordmark on the window while the renderer is made, and left what it said
it left: `Renderer::with_config` ran in `resumed`, on the window's thread, so for the three
and a half seconds of its pipelines the window took no message. Asked for an answer every
quarter of a second (`SendMessageTimeout`, 200 ms), it gave none from 0.25 s to 4.8 s after
the start: a click, a move or Alt-Tab waited, and a slower machine past five seconds would
have the system mark the window as not answering and grey it.

## Decision

`shoal_app` makes the renderer on a thread of its own (`renderer`), started in `resumed`
with the GPU just opened and the splash shown. The window's thread goes back to its loop:
on each redraw it looks whether the thread has ended (`App::take_renderer`), sleeps 4 ms and
asks again if not, and once it has, takes the renderer, sets its pacing, sizes it to the
window as it is by then, starts the run's clock and plays the first frame (`Game::init`
with it) as before.

- What was pressed while it was made presses nothing: the input's edges are let go on each
  look, so a click on the splash is not a click on the menu's first frame. Keys held stay
  held.
- A panic making it is carried to the window's thread (`resume_unwind`): the run ends as it
  did.
- The window closed meanwhile ends the run at once; the thread is left to end with the
  process.

## Consequences

- Seen on the laptop, the same asking: the window answers from 0.7 s on, through the
  renderer's making; silent only for the half second of the game's first frame (`init`: the
  ship sewn in, the figures dressed), at about 4 s.
- No time gained or lost: the renderer ready at 4.16–4.55 s against 3.96–4.53 s, the steamer
  dressed at 4.46–4.88 s against 4.26–4.87 s, six starts each in turn.
- Closed at 1.8 s, in the making: exit 0 within 0.2 s. `scripts/playtests/flow.txt` from the
  menu and an argued Titanic start: as before, no slow frame.
- A resize in the making is not followed as it happens (the splash is stretched by the
  system); the renderer takes the window's size when it comes.
- The renderer is `Send` (wgpu's DX12 and Vulkan devices are): the compiler holds it, a
  backend whose surface must stay on the window's thread would not build here.
- Not done: the game's first frame is still one piece on the window's thread.
