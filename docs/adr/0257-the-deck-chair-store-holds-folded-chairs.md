# 0257 — The deck chair store holds folded chairs

Status: accepted (2026-12-19)

Summary: The deck chair store holds folded chairs: the stowage reads a slab that roofs a house on her top deck as its deckhead, keeps her door openings clear on every side (a side with the open deck beyond was never searched for doorways), and stows a hold named for deck chairs with stacks of folded ones; six stacks in the Titanic's store, its door free; drawn only

Changes: extends 0046, 0254

## Context

The Titanic's deck chair store, a house of 3.7 by 1.9 m on her boat deck with four windows and
a door onto the deck, was an empty planked room. It is a hold by its name, and holds are
stowed (ADR 0046), but every slot was refused, for two reasons the house showed:

- The stowage read a room's deckhead from her decks alone. A house on her top deck has no deck
  over it: a slab roofs it, and with no deckhead nothing is stowed (under the sky a stack would
  stand in the rain).
- A doorway is found as a stretch of a side with no wall behind it (ADR 0254), and a side with
  her shell or the open deck beyond is never searched: her shell has no doors. A house on deck
  has. Once the roof was read, two stacks stood in the store's door.

## Decision

1. The stowage's deckhead is the lowest deck over a point or the underside of a slab that
   roofs it: a box of hers, no wall, at least 1.5 m over the floor (`ROOF_LEAST`).
2. Her door openings at a room's floor, within 0.4 m of its edge (`DOOR_NEAR`), are doorways
   kept clear as the others are, whatever the side: 1.3 m before them, 0.4 m to either side.
3. A hold whose name says deck chairs (`Says::DeckChairs`) is stowed with stacks of folded
   deck chairs (`Stowage::Chairs`, the deck life's `folded_chairs`) stood against its walls,
   each askew by a little.

## Consequences

- The deck chair store holds six stacks along three walls; its door and the 1.3 m before it
  are free. A still shows them under the windows. A test holds the stacks in the room and out
  of its door.
- No other room of the fleet changes: no other stowed room was roofed by a slab alone, and no
  goods stood before a door opening that the wall search had missed. The Titanic's drawn
  snapshot is rewritten for the six stacks.
- Drawn only: no match plays otherwise. Room check 229 as before; looks the same, 19 of 19.
