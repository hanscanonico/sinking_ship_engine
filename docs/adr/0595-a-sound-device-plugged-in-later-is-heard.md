# 0595 — A sound device plugged in later is heard

Status: accepted (2026-12-28)

Summary: A game started with no sound output plays silently and opens the first device that appears, and one whose device is lost mixes on silently until there is another, so no sound waits to be heard late; only `SHOAL_AUDIO=silent` and a run told to be silent stay so

## Context

The mix moves to another device as the default one changes or fails (ADR 0060). A game started
with none at all took the silent backend of tests and CI for good: headphones connected a minute
later were heard only after a restart. And while a device was lost with no other to go to,
nothing rendered the mix: voices stood still and commands gathered until one was opened.

## Decision

1. With no device, at the start or later, the mix is rendered at a device's pace and thrown away
   (`AudioEngine::play_silently`), as the silent backend does.
2. The watcher of the default device also watches for the first one (`watch(None)`), on its own
   thread, so the window's never asks the system for one that is not there.
3. A device that is there but does not open is tried again every two seconds.
4. An engine silent by choice has no watcher and opens nothing.

## Consequences

- A long sound under way as a device appears is heard from where it has got to.
