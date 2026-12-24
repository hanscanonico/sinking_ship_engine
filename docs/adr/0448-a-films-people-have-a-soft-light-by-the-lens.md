# 0448 — A film's people have a soft light by the lens

Status: accepted (2026-12-24); revised by 0481

Summary: a look's `soft` (`Lighting::soft`): a wide screen's light beside the camera that falls on bodies alone, so no face is black where the lamps miss it; contact shadows on skin spread as light in it does; the lens takes an edge's anti-aliased texel for the near thing's, so no head wears a halo; a mouth is dark by its depth (`film_teeth.py`)

Changes: extends 0368 (the lens and its light), extends 0400 (faces close to)

## Context

Four rounds of reviewers called the film's people its weakest part, and named the same marks: a line
of ink down each nose, sockets of soot, a pale rim round every head, a mouth full of white. None was
in the models. A face lit by one lamp had next to no light from anywhere else, where a real set has
walls, cloth and a crew's white card.

## Decision

1. **`soft` is that card.** It stands by the camera (`from` in the eye's own axes: right, up, back)
   and moves with it, is as wide as half the sky (`round`), casts no shadow, and is dimmed in folds
   by the ambient occlusion. It falls on bodies alone: a room lit so would lose its night. Its lux is
   told as a share of what a mid grey needs at the shot's exposure, 0.2 for a face to stay in the
   dark, 0.7 for one to read.
2. **A contact shadow on skin is spread** as the sun's was already, by what light does in flesh: a
   lash's or a nostril's was a pen's stroke.
3. **An edge belongs to what is near.** The picture is anti-aliased before the lens and its depth is
   not, so a texel at a head's outline holds the head's light at the sky's depth, and was blurred
   into the sky as a halo. Such a texel now takes the nearer disc of its neighbours'.
4. **A mouth is dark because it is deep**: teeth and tongue are painted by how far behind the lips
   they stand, and the tongue lies behind the lower teeth with the throat over it.

## Consequences

- A close shot without `soft` looks unfinished: give each shot with people one, and least to those
  meant to be shapes.
- A match has no `soft` and no lens, and pays for neither.
