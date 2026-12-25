# 0486 — Her stowed goods are solid

Status: accepted (2026-12-24)

Summary: What `hold_dressing` stows in her holds and stores (crates, sacks, bales, coal, chests, sails, hung meat) stands in her data as solids of its own list, `ShipLayout::stows`, laid by `drawing`'s `stows` example and held by a test to where they are drawn; goods are stowed only where the floor stays in one part for a body walking by, so nothing they hold up shuts a hold

Changes: 0046 (her goods were drawn only)

## Context

Goods along her holds' walls were drawn and nothing else (ADR 0046). A seat walked into a stack of
crates and saw black from inside it. Her loose wares were made props by ADR 0280, but a hold's
stow is no prop: it is lashed, and there are 710 stacks of it over seven ships.

## Decision

- **A list of its own**: `stows`, boxes told by area, bottom and top (`ShipStow` in her data).
  `ShipLayout::standing` is her blockers and then her stows, as `Surfaces` numbers their tops; the
  sim reads that where it read `blockers`. The drawing goes on reading `blockers` alone, so what
  it works out from her layout, the stow itself included, does not change by her holding it.
- **A box a stack** (`drawing::stowed`): pieces that overlap are one stack, stacks in line and
  level one box; what is under 0.25 m (chains, a low coil) is left out. Meat hung from its rail is
  solid to the floor: nobody crawls under it.
- **A way past** (`drawing::way_left`): before goods are set down, the floor a body stands on is
  flooded over the room and a metre past its doorways; goods that would part it, or leave a room
  under half a square metre, are not stowed. Asking only for 0.9 m of deck before each stack was
  tried: it left a hold shut where the way turns a corner, and took more goods away.

## Consequences

- The Titanic loses a tenth of her stacks (548 to 492), the steamer one; the others none.
- After a change to `hold_dressing`, to her rooms or to her doors, lay them again:
  `cargo run --profile play -p drawing --example stows -- --write`.
- 3,840 matches on five ships, before and after: stuck 168 and 170 (two by a stack), shaken 437
  and 432, thrown 24 and 25, an eye in a solid 41 and 43, outs as before. The contact probe
  has 359 findings (364), two snags more on the Titanic, both in her double bottom, where nothing is stowed.
- A stack is stood on, hidden behind and shoved against, as any solid of hers.
- The netted shelves over the holds' stows are still drawn only: a head goes into one from the
  top of a low stack.
