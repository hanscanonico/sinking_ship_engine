# 0375 — A swimmer is drawn easing onto what it swims over

Status: accepted (2026-12-23)

Summary: What is drawn of a swimmer eases after a tick that moves it up or down beyond its speed, as after a throw across (`view::throw`, 0.1 to 1.5 m, 0.15 s): the sim sets it on a rail's top or a deck's edge at once, up to a metre higher; presentation only; the soak counts such moves over a step as `lifted`, about one a match, all in the water

Changes: extends 0279

## Context

Nothing counted how far a tick moves a seat up or down: `thrown` is measured across the floor
(ADR 0278, 0366). Counted now over 320 matches on five ships: on their feet and in the air no
seat is moved by more than a step beyond its speed, once a stair is allowed for. In the water
308 were, by 0.4 to 1.3 m.

They swim over a bulwark, a hatch or a deck's edge. `Movement::come_to_rest` sets a swimmer
whose feet are under that floor on it in the one tick, as the reference does. The drawing eased a
step only between two ticks on its feet (`view::step_rise`), and a throw only across the floor,
so the eye and the figure jumped.

## Decision

- **`view::throw` holds the move up and down too, where the seat swims before the tick or after
  it.** The eye and the figure keep their place and ease after it, as after any throw. Bounds and
  time are unchanged.
- **The sim is left as it is.** Raised over some ticks, a swimmer's feet would lie under a floor
  for as long, where the water read is the cell's below.
- **The soak counts them, `lifted`**, by the same sorts as the thrown.

## Consequences

- Over a whole match on the tug, the steamer and the trawler, a swimmer set 0.5 m up is drawn
  moving 0.034 m in a frame at 60 a second, 0.25 m before.
- A body in water as deep as it swims in goes between swimming and standing every few ticks,
  0.3 m up and down each time. That is eased too, but its going between them is not changed.
- No digest, golden or replay changes.
