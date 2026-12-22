# 0274 — A funnel under a roof is its casing

Status: accepted (2026-12-20)

Summary: A funnel under a roof is its casing: the steamer's funnel blocker runs 2.5 m under her boat deck through two deckhouse cabins, where it stood bare in funnel red; what of a funnel stands under a roof is drawn in white-painted plate (`ship_drawing::FUNNEL_CASING`), in her standing drawing and the sinking view's

## Context

A funnel's blocker may start under the deck its funnel stands on: the steamer's runs from her
main deck, 2.5 m under her boat deck, through her deckhouse cabins 2 and 3. That part was
drawn in her funnel's paint (`ShipPaint::Funnel`), so a red, riveted funnel stood bare in two
passenger cabins, beside a wardrobe. Aboard, a funnel's uptake comes up through her houses
inside a casing painted as the rest of the room is.

No other funnel of the fleet starts under a roof.

## Decision

What of a funnel stands under a roof (`ship_drawing::funnel_roof`) is its casing, in
white-painted plate (`ship_drawing::FUNNEL_CASING`, `ShipPaint::Ceiling`), both in her
standing drawing (`ship_drawing::blocker`) and in the sinking view's
(`bodies::funnel_meshes`). Over the roof it is her funnel as before.

## Consequences

- The steamer's two cabins show a white trunk (`a_funnel_under_a_roof_is_drawn_with_its_room`
  holds that no funnel paint is drawn in a room).
- Looks: SAME, no shot stands in those cabins.
- Drawn only: the blocker is where it was, as solid as before.
