# 0536 — A film's lens comes before its frames are averaged

Status: accepted (2026-12-25)

Summary: the lens's pass runs on each jittered frame, before TAA (`tail.rs`), a pixel wholly sharp or wholly blurred by its own depth (`past_focus` in `lens.wgsl`), so that the averaging smooths the finished edge; TAA's history filter is held within the four texels round it (`history_at`), in a match too, as its overshoot grew to a zipper along whatever moves; a film is not sharpened (`Looks::glass`); a soaked strand's hairs end together (`hair_of`)

Changes: revises 0368 (the lens stood between TAA and the meter), revises 0037 (the history's filter), extends 0527 (soaked strands)

## Context

At the picture's own size every face before a blurred room had a stepped outline, two pixels a step, and the steps were
others in the next frame: the lens cut a picture averaged over many frames by the depth of a single jittered one. Along
a face that moved ran a second fault, a row of light and dark dots. Half of it was the sharpening. The rest was
Catmull-Rom's overshoot, taken into the history again each frame.

## Decision

- **Lens, then averaging, then shutter.** A sample is a sharp thing's or a blurred one's, never both, and the averaging
  finds the share of each, single hairs included. No neighbours are asked about an edge any more.
- **The history does not overshoot.** It keeps to the least and the most of the four texels about it, as FSR 2 does. A
  picture that stands still reads one texel, and is the same to the bit.
- **No sharpening in a film.** What a lens draws soft stays so.
- **A strand ends as one.** Each hair of it had an end of its own, and where a strip narrows fewer are drawn, others
  than before: on a bare brow the strand broke in two there.

## Consequences

- Blurred lights flicker no more than they did: two frames of the dining saloon and of the boat deck differ as before.
- Judge edges on frames of the film's own size, enlarged by whole numbers.
