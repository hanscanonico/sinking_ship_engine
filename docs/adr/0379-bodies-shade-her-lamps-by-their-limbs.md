# 0379 — Bodies shade her lamps by their limbs

Status: accepted (2026-12-23); revised by 0499

Summary: A body shades the lamps that keep a shadow, worked out in the lit pass from six round limbs a body (`shoal_render::BodyShape`: head, trunk, arms, legs, off its posed bones), the 16 nearest the eye within 25 m; inside, people stood on her carpets with no shadow while her chairs had one; the seat looked out of sees its own

Changes: extends 0377

## Context

A lamp's cube shadow is kept from frame to frame (`shoal_render::lights`) and holds what is
drawn still: no skinned figure is drawn into it. In the open the sun's cascades hold the
figures. Under her lamps nobody had a shadow, and a body in a room looked laid over the picture.

Drawing the figures into the cubes would have up to 32 lamps drawn again, six faces each, in
every frame in which anyone moves.

## Decision

- **Each body is six limbs, a line with a radius**: head, trunk (neck to hips), two arms
  (shoulder to hand), two legs (hip to foot, wider in a skirt). `Crowd` makes them from the
  bones it has just posed, so what is drawn and what shades move together.
- **The lit pass asks, for each lamp with a kept shadow, how near its way to the lamp passes
  each limb.** The edge blurs by how far the limb is from what it shades and by the lamp's
  width, 0.1 m at least. A limb narrower than the blur hides its share only.
- **Only where it is seen**: a body shades what is within 3.6 m of its middle, fading from 2.2,
  by lamps within 7.5 m, fading from 5: past that other lamps outshine it. One whose hull (a
  line and a radius that hold all its limbs) the way misses is passed by, and where a body hides
  a lamp whole its cube shadow is not asked.
- **A body's own faces are not shaded so**, by its own limbs or another's: the limbs lie just
  under its skin and would black it out. The screen's contact shadows still do what they did.
- The rows go after the lamps' slots in the same buffer, so nothing new is bound.

## Consequences

- It costs about 1.1 ms of the lit pass (5.95 to 7.05 ms, RTX 5070 Laptop, four seats in the
  Titanic's lounge, the GPU its own); a build that never finds a body near already costs some 0.6
  over the one before. A ball in place of the hull made it 1.7.
- A leg ends no lower than its sole: a skirt's round end came through a deck and shaded the
  ceiling below.
- The seat looked out of shades her floors, though in the sun its figure still does not.
- A shadow is of round limbs: no hat, no bag, no hem. Knees and elbows are straight.
- One body throws no shadow on another under a lamp.
- The sea, water inside and sprites are shaded by it too, as they take the lamps' light alike.
