# 0023 — Figures carried over their clips

Status: accepted (2026-12-06)

Summary: Figures carried over their clips

## Context

The other seats' figures were Unity's `SeatFigure` ported as it was: each clip's weight moved in
a straight line toward the move told, the root stood square to the piece of her it is on, and
the pose was the clips' blend and nothing else. So a figure on her deck heeled 25° stood 25° off
the world's up while the first-person eye (`view::eye`) stood up in it; nobody leaned into a
start or a turn; a shove's victim played the one Stagger clip whichever way it was knocked; a
swimmer in the open sat on the sea's mean level while the drawn swell rose and fell half a metre
round it; and a stride's pace was worked out from the walk/run mix wanted, while the mix drawn
lagged it by up to a blend.

## Decision

All drawn only (D5): `game/sim` and the bots are untouched, and everything goes by the frame's
seconds, the snapshots and the seat's index.

1. **Crossfades are springs** (`figure_spring`, `seat_figure`). Each clip's weight is drawn after
   the weight wanted by a critically damped spring (`omega = 5 / blend`), stepped by its exact
   solution: eased in and out, a move told mid-way taken up from where the mix stands, the
   weights still summing to one. A weight under 1% of the mix is not drawn or sampled. The feet
   go by the walk and run as drawn, so a stride covers its ground at every mix; stopping, the
   stride is held.
2. **Sway** (`figure_sway`, stepped in `SeatFigures::show`): the root is turned about the feet
   (a swimmer's about its collar) back toward the world's up, up to 32° and 10% past it (up her
   slope), but for a crawler or climber; and leaned into its velocity's change (the snapshots'
   velocity through a spring; a hit-stop's held velocity while it holds), up to 14°. A shove
   landing (`last_hit_at` changing) throws the back and then the head the way the knock goes,
   gone in a second. A body falling over 0.4 s windmills its arms and kicks. The head turns,
   within 70° and 30°, toward who shoved it for 2.5 s after, else the nearest shove coming within
   7 m in front of it, else ahead of a turn the body is still making; standing about, it looks
   round by its seat's seed.
3. **The pose is bent after the blend** (`people::bend_into`): each `Bend` turn, in the model's
   own space, put through at its bones (spine_01–03, neck_01 and head, the upper arms and
   thighs) by name; a figure lacking them is left be. Only figures posed that frame are bent
   (ADR 0012); the root's turn is every frame's.
4. **A swimmer in the open rides the swell** (`people::swell`): the drawn sea's waves summed at
   its place and the sea's clock, the wave list made once a frame.

## Consequences

- `SeatFigures::show` takes an `Around` (the world's up in the piece's space, the shove to look
  at, the shover); `Crowd::pose` takes every seat's `Head`, the one looked out of included, so
  figures look at the player winding up.
- 128 seats, `crowd_posing_bench`, one machine: posing 0.28 → 0.31–0.33 ms (eye at the crowd's
  end) and 0.19 → 0.22 ms (amid it). The sway is stepped for every seat every frame (its lean
  in steps of at most 1/120 s); the bend only for the figures posed.
- The looks baseline changes wherever a figure stands on a heeled deck, swims in the open, or
  was caught mid-blend: accept it after looking.
