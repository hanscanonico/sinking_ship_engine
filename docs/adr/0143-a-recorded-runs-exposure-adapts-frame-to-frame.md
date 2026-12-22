# 0143 — A recorded run's exposure adapts from frame to frame

Status: accepted (2026-12-13); revises 0121

Summary: A recorded run's exposure adapts from frame to frame: `Renderer::fixed_frame` (from `AppConfig::fixed_frame`) is the meter's frame length, and a still taken in a recorded run adapts the exposure by it instead of snapping it, so a run's frames no longer pump with the jitter

Changes: revises 0121 (each frame's exposure)

## Context

A recorded run (`--record`, ADR 0121) saves each frame as a still (`capture_with`): one metered
frame, then `SHOT_SAMPLES` jittered frames averaged with the exposure held (ADR 0037). The
metered frame snapped the exposure to what that one frame asked, as a lone still should. In a
run that meant every frame was exposed afresh from one jittered, unresolved frame, by the
jitter's phase of the moment: standing still on the Titanic's B deck against her deckhouse, the
bright wall filling half the frame, the picture's mean went 101, 95, 106, 99, 95, 114, 102, 102
and round again, every eight frames, the TAA's eight jitters. In play the exposure adapts at
3 stops a second towards brighter and 1.2 towards darker, and none of it shows. A trailer
pumped with it; and a recorded replay, read for what blinks in play (ADR 0138), blinked where
play does not.

The meter's frame took its length from the wall clock, too: a recorded frame takes far longer
than its own, so even unsnapped it would have adapted at once.

## Decision

1. **`Renderer::fixed_frame`**: a recorded run's seconds a frame, set by `shoal_app` from
   `AppConfig::fixed_frame`. With it, the exposure adapts by that length a frame, not by the
   wall clock's.
2. **A still taken in a recorded run does not snap the exposure**: its metered frame adapts it
   by the frame's length, as play would, and the samples hold it. A still in any other run is
   exposed for itself, as before.

## Consequences

- At that spot on B deck, the frames' mean stays within 98.4 and 99.7 as the exposure eases.
- A recorded run starts from the exposure its run had reached when `rec` began, and a cut in it
  (`camera`, a seat changed) adapts over a second or two, as play does, where it was exposed at
  once.
- The looks' shots are taken outside a recorded run (`--shot`): unchanged.
