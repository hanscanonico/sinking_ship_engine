# 0030 — Swimmers' wakes, their strokes' spray, and breath in the cold

Status: accepted (2026-12-06); revised by 0167, 0431

Summary: Swimmers' wakes, their strokes' spray, and breath in the cold

## Context

People in the sea rode the drawn swell (ADR 0023) but left nothing on it: a swimmer crossing
open water drew no wake, its strokes threw no water, a body chilled through swam as calmly as a
fresh one. On deck in the North Atlantic night nobody's breath showed. The sinking's own
particles (`GashFx`, ADR 0011) and its foam lying on the sea (`FoamPatch`, the splashes' share
capped at `SPLASHES_LYING`, ADR 0024) were there to draw both with.

## Decision

All drawn only (D5): `game/sim` and the bots are untouched; everything is read off the
snapshots' entries and the figures as posed, varied by the seat's index, with streams of its
own (`particles::Draws`) and no wall clock. `drawing::people_fx` holds the logic and its tests;
`people.rs` feeds it.

1. **What a figure gives.** When the crowd poses a figure it keeps, in the figure's own space,
   its neck (the collar, at the sea's face for a swimmer), its head bone and the head's turn
   from its rest, and its hands (`Marks`); each frame the figure's transform carries them into
   the world, so a figure posed only every few frames (ADR 0012) still breathes from its mouth.
   For each figure drawn within 35 m: a `Body` — those points, its move, how far through its
   Swim or Tread clip it is (`SeatFigure::phase`), and `State::of` its entry (speed, warmth as
   the share of the cold meter, how hard it is going, the last shove's tick).
2. **Strokes on the clip's beat.** At load each figure's Swim and Tread clips are sampled (48
   shares) for each hand's height over the collar; a hand's beat is where it passes down through
   the waterline, or where it sinks fastest (`people_fx::beat`). The kit's Swim is a
   breaststroke: both hands come down together near 0.78 of the clip; Tread near 0.19. As the
   clip passes a hand's beat that hand throws the sinking's own water drops (`SpriteLook::Water`)
   from the sea's face: 6 at full speed (fewer slower), 0.15–0.35 m up; a treader's 1.
3. **Struggle.** A swimmer under 35% of its warmth (all out at none), in its first 2.5 s in the
   water, or 1.5 s after a shove lands on it afloat throws up to 10 drops more a hand, 0.45 m
   higher and 25° wider, its foam up to 0.25 stronger and its ring wider; it breathes as hard.
4. **Wakes and rings on the sea.** A swimmer lays a patch of foam every 1.5 m it swims (0.9 m
   across, 2.2 m along its way, centred 0.6 m behind its collar, 0.25–0.55 strong, lying
   1.6–2.8 s, by its speed's share of 2.2 m/s); a treader a round patch 1.5 m across every
   1.6 s of the match. They go to `GashFx::wake`: a splash patch (never churning) within
   `SPLASHES_LYING`, at most `WAKES_LYING` (5) of it; full, a wake takes the furthest wake's
   place if it lies nearer, and a splash coming down takes the furthest wake's. A wake is laid by
   ground covered and a ring by the match's clock, so a pause churns nothing.
5. **Breath.** Every figure breathes on its own clock: a breath every 3.6 s standing about to
   1.4 s going all out (running is up to 0.7 of that, fighting or staggered 0.85, climbing 0.8,
   swimming 0.45–0.9, spent 1), ±12% by its seat, 20% quicker chilled through, always within
   1.1–4.2 s; the exertion followed over 1.2 s. Each breath out blows 3 puffs over 0.4 s from the
   mouth (11 cm before the head bone, 4 cm up, as the head turns): 0.16 m swelling to 2.2 times
   that, out at 0.4 m/s (more breathing hard), carried with 0.8 of the body's going and slowed by
   the air to 0.25 m/s, drifting downwind (the smoke's wind) and rising a little, gone in 1.5 s.
   Grey at 0.2 alpha in the open air, 0.1 inside her; a new look, `SpriteLook::Breath` (the smoke
   sheet, lit, glowing 0.02). A swimmer with its mouth in the sea blows none.
6. **The eye's own breath.** Standing still (under the walk's 0.4 m/s) where it is cold (the
   open air, or chilled under 20% warmth inside her), a puff 9 cm across, 0.45 m before the eye
   and 0.2 m under it — low in the view, never over it — at 0.07 alpha, gone in 1.1 s.
7. **Clocks.** Strokes and breath go by the figures' clock (the seconds their clips go on by), so
   the spray keeps time with the arms; rings by the match's; wakes by ground swum. A frame is
   taken as at most 0.25 s.
8. **Caps, nearest first.** Only the 8 swimmers nearest the eye within 35 m throw water and lay
   foam; only the 12 figures nearest within 15 m breathe where it shows. Grains at most: 240
   spray, 72 breath in the open, 36 inside, 12 the eye's own.
9. **Drawn.** `main.rs` shows the sprites after the people are posed, the people's grains with
   the sinking's; the wakes are laid in the sinking's `GashFx` and show from the next frame.
   Open sea only: flooded rooms' water is drawn elsewhere and gets none.

## Consequences

- Cost: the fx step for a worst case of 128 figures in reach (half struggling in the sea, all
  breathing hard) is 0.008 ms a frame on one machine; the crowd's posing bench is unchanged
  (0.33 ms eye at the crowd's end, 0.24 ms amid it). At most 360 more sprites to sort.
- A shot (`--shot`) draws none of it, so the looks baseline does not change; a playtest's
  `shot` (the live loop) does.
- Wakes compete with splashes for 8 patches: in a crowd in the water only the nearest few
  swimmers' wakes lie; a splash always wins its place.
- A figure's clips go on while the match is paused, and so do its breath and strokes' spray; no
  foam is laid while it stands still.
- The hands' and mouth's places are as last posed: a thinned figure's lag its pose by up to
  three frames (ADR 0012), unseen at that distance.
