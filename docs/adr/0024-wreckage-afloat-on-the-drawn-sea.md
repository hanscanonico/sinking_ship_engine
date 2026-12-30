# 0024 — Wreckage afloat on the drawn sea, on the sea's clock

Status: accepted (2026-12-06); revised by 0033, 0612

Summary: Wreckage afloat on the drawn sea, on the sea's clock

## Context

The planks, crates, deck chairs and lifebelts thrown from her (`drawing::flotsam`) sat at one
point of a sea that was flat in practice: the scene built `Flotsam::new(None)`, so they lay on
the mean plane while the ocean drew Gerstner waves up to about half a metre round it. They
rocked on a fixed sinusoid unrelated to the waves and drifted at a set speed, and nothing
splashed where they came down.

The ocean is drawn at `Renderer::time`, which the client sets to `ctx.time`, the seconds since
the app started, not the match's clock. A shot (`--shot`) never sets it, so the sea there is
drawn at time 0.

## Decision

- `drawing::swell` sums the ocean's own waves on the CPU (`swell_of` copies
  `OceanSettings::waves()` in the client; `drawing` stays engine-free). The face over a point
  takes the Gerstner sideways shift back off (two rounds), and `Swell::shares` drops the waves
  the shader drops round the eye (its grid's level of detail and the distance fade).
- Each piece afloat is a small rigid body. It feels the face at the four corners of its
  footprint: mean height, slope along, slope across. Heave and tilt are springs to those,
  damped against the face's own motion; out of the water it only falls. The water's orbital
  velocity, a wind drift and a drift away from her carry it, through a drag time; the slope
  turns a long piece beam-on to the waves. Every piece has its own `Hull` (a lifebelt quick and
  light, a crate slow and deep).
- A piece flies by the match's clock (`advance`) and floats by the sea's (`ride`, the time the
  ocean is drawn at), both in fixed steps of 1/120 s, so it moves the same at any frame rate.
  A piece landing starts afloat at the sea's step the match has reached since the last ride.
  `main.rs` sets `Renderer::time` before her sinking is shown, so the pieces ride the very
  frame's sea.
- Coming down, a piece keeps some of its speed and plunges under its float line, then pops back
  with a damped overshoot, and leaves an `Entry`. The scene turns each into
  `GashFx::splash`: a burst of the sinking's own water grains, sized by the piece and its fall,
  and a round patch of foam on the ocean (`FoamPatch`). A body's `Splash` cue (`EnteredWater`,
  `KnockedBackIn`, already scaled by its fall speed in `SeaPlanner`) now leaves such a patch
  too. Splash patches have their own cap (`SPLASHES_LYING`) and never churn.
- Loose debris on her decks (`deck_debris`) slides as a block on her drawn heel: gravity along
  its way less kinetic friction, held by static friction, knocked back off what stands in its
  way, turning as it goes. Splinters that come down on a deck too steep for them slip off down
  it, and lie down flat from their tumble over a moment rather than at once.

## Consequences

- In play the pieces afloat move with the app's clock, as the ocean does: they bob on while the
  match is paused, and they are not reproduced by a replay frame for frame. Everything about
  them is a function of the throws, the match's seconds and the sea's times given; nothing
  reads a wall clock itself. If the ocean is ever put on the match's clock, set
  `Renderer::time` to the match's seconds and the pieces follow with no change here.
- A shot draws the sea at time 0 and never moves it, so a piece that came down before the shot
  lies where it landed, at its float line; shots are as reproducible as before, but any shot
  with wreckage in it changes.
- The cost is four samples of up to twelve waves (three passes each) per piece per step: at most
  18 pieces, two steps a frame at 60 Hz. Waves the shader drops far off are skipped.
- A piece did not know her hull: one drifting back toward her passed through it (till ADR 0612).
