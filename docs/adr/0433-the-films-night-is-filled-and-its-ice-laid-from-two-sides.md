# 0433 — The film's night is filled, and its ice laid from two sides

Status: accepted (2026-12-24); revised by 0554

Summary: intro film's looks have a `fill` (`Lighting.fill`), a soft light from everywhere so no shadow is a hole; a modelled berg's corner tells two sides of its picture and their shares (`Ice::ACROSS`, `Ice::SIDES`, `sinking/broken_ice.rs`), mixed in `ice.wgsl`, so no straight seam is left where the ice turns; its creases are painted by less than half

Changes: extends 0368 (the film's light), revises 0407 (how the berg's picture is laid), revises 0049 (what an ice's `uv1` and tangent carry)

## Context

Seen close, `grinds` and `looms` showed three faults of light and paint. A night lit by one key left
every shadow at the sky's own dark, a black cut-out on the ice and on her decks. The picture of
broken ice was laid on each face from the one side it looks to most, and where the next face looked
to another the picture was cut off along a straight line. And the berg's gullies, painted deep blue
and shut off from the sky, read as spots of ink wherever the key did not reach.

## Decision

- **`fill {lux, kelvin, tint}` in a look.** It is added to the sky's light on every face, a little
  more from above (`sh_irradiance`), in the place of an array the frame's uniforms no longer used.
  It casts no shadow, and a match has none of it (`Lighting::default`). A film's night wants 0.01 to
  0.02 lux: over 0.03 the black of her hull goes grey.
- **Two sides.** `Skin` finds the way each place of the berg looks, smoothed over its neighbours. A
  corner is laid from the side its face shows most of, and carries how far along that side's own way
  it lies (`uv1` x), the other side's share (`uv1` y) and which of four ways round the other picture
  lies (8 to a way, over the crease in tangent w). `other_side` builds the second uv from those, its
  derivatives and its frame from the screen, and `pbr.wgsl` mixes colour, openness, roughness and
  normal. Two faces beside a seam name the same two pictures in the same shares, so they meet alike.
  The noise of the paint itself, which has no second side, is let go at the seam.
- **A carved berg of the match has neither**: its tangent w stays under 8 and its share is 0.
- **A crease is painted by 0.42 of itself at most** on the film's berg, and less light runs through
  it (`through` 0.22): a whole berg is thicker than the shadow map can tell.

## Consequences

- A lit pixel of ice reads three textures twice. Only the film's ice does it.
- Three sides at one corner are cut to the two that show most: where all three show alike, a faint
  seam may be left.
- A new prop of ice is laid by `ice::creased`, which returns its corners and a new order of them.
