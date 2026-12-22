# 0172 — Her water meets her walls, and a pour hangs only where the water steps

Status: accepted (2026-12-17); revised by 0179, 0185

Summary: Her water meets her walls, and a pour hangs only where the water steps: pours held to the drawn face on both sides (`cut_to_drawn`), water drawn to walls and legs within 5 cm (`water_touch`), looks off the frame's side kept, walls wet a little over the mark

Changes: revises 0055 (where a pour hangs), 0159 (its pours, the wet line) and 0171 (its edge at walls, looks off the frame)

## Context

ADR 0171's reviewer named, as the most widespread fault left, that water met walls, legs and
posts as a plain cut. Filming a swim through the player's own eyes, which no earlier round had
done, showed another: streaks over the whole wall, and over the hands, at one spot of a corridor.

## Decision

1. **A pour hangs only where the drawn water steps** (`inner_pours::cut_to_drawn`). A pour's sheet
   is hung from her cells' levels, and some openings are no door: they part two lengths of a deck,
   up to 28 m wide, through walls and corridor alike. Since ADR 0159 the decks' water near the eye
   is drawn as it runs, level across such a line, while the sheet hung up to 0.5 m over it. The
   drawn face is now read on both sides, a metre apart along its width: a step under `SLIVER`
   takes the pour and its froth away, a greater one cuts the pour to it. Where either side is not
   drawn, it hangs as before.
2. **Water is drawn to what it meets** (`water_touch`): within about 5 cm of a wall, leg or post,
   measured to the solid itself and not along the view, its face leans off it, darkens what lies
   under and takes a thin light. ADR 0171's edge went by the depth behind the water, which at a
   glance along a wall is metres.
3. **A look that leaves the frame's side keeps the colour it left by**, fading over its way out; it
   was cut off square, and filled from the room's probe in another colour.
4. **A wall is wet 6 cm over the mark**, with a softer line: water laps.

5. **What a look passes behind does not colour it** (`beside_it`): a look gone behind a lamp took
   the lamp's own light, a pale tube as long as the lamp is far. It takes the nearest place beside
   that is as far as it had come. Nine taps in place of five, none brighter than 12 times white,
   its hue kept: a lamp's edge speckled.
6. **Seen from under, the face folds the view back at the frame's edge** (`folded`), where it held
   the last row and drew it out in streaks.
7. **A fall breaks up in its last 8 cm**, whitening over the 30 above: by its share of the height,
   as before, a tall one's strands ended in the air. Froth lies under each.
8. **A landing's crown is thrown a third higher**, in more sheets; drops fade within 1.7 m of the
   eye, where one is a disc as wide as a hand. Foam stands 9 mm, its dips darker.

## Consequences

- The swimmer's own view is part of what is filmed for a change to the water: a free eye put at
  the waterline shows other faults than a player meets.
- A look off the frame's side shows a smear of the frame's edge, not what is there.
- Water meets hands, which are drawn apart from the scene, as it did.
