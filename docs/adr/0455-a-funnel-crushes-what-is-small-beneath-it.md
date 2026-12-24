# 0455 — A funnel crushes what is small beneath it

Status: accepted (2026-12-24)

Summary: A felled funnel no longer comes to rest on what is not half as wide as it either way (`FunnelRest`, `gives_way`): a fan's hood or a vent is crushed under it, and it lies down on her deck or on the house beyond; a deckhouse's wall, thin but long, holds it still

Changes: revises 0434 (its fan hoods propped her first two funnels half way down)

## Context

A funnel comes to rest at the first angle at which any blocker stands in its way, whatever that blocker is. ADR 0434
put eight hoods, 0.8 m of sheet metal, over the fans round the Titanic's first two funnels. Since then her first
funnel stopped at 47° over the bow, and her second at 48°, each propped on a ventilator: 60 tonnes held up by a tin
hat, in the intro film and in a match alike.

## Decision

- What a funnel comes down on gives way when its longer side (a cylinder's diameter) is under the funnel's radius.
- The longer side, not the shorter: a deckhouse's wall is as thin as a hood is wide, and must go on holding a funnel up
  off those inside it (`a_funnel_propped_on_a_deckhouse_holds_nobody_inside_it`).
- Platforms hold as before.

Only the Titanic's rests change: her first funnel lies flat over the bow (47° to 90°) and nearly so aft (52° to 85°),
her second comes to 81° and 75°, her third to 88°, and the two that leaned to port at 82° lie flat. Every other ship's
are as they were, and the reference's goldens hold.

## Consequences

- The hood is still drawn, and still a blocker, under the funnel that crushed it: it stands inside the funnel, where
  nobody sees it.
- A body beside a flat funnel has less room under it than beside a propped one, as on the other ships.
